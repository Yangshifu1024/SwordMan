use super::*;

#[test]
fn model_and_label_slots_cover_the_last_home_in_every_field() {
    for r in crate::scene::Region::ALL {
        let arena = crate::enemy::Arena::wild(r);
        assert!(
            arena.mobs.len() <= pool_size(),
            "{r:?}: {}",
            arena.mobs.len()
        );
    }
}

#[test]
fn shared_meshes_preserve_every_face_colour_normal_and_bounds() {
    use bevy::camera::primitives::MeshAabb;

    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Startup, spawn);
    app.update();
    let models = &app.world().resource::<ModelsByKind>().parts;
    let meshes = app.world().resource::<Assets<Mesh>>();
    assert_eq!(models.len(), Kind::FIELD.len() + 2);
    for (i, handles) in models.iter().enumerate() {
        let mut before = 0;
        let mut after = 0;
        for (part, handle) in PARTS.into_iter().zip(handles) {
            let source = if i < 2 {
                mesh(part, i == 1)
            } else {
                field::make(Kind::FIELD[i - 2], part)
            };
            let actual = meshes.get(handle).unwrap();
            assert_eq!(actual.primitive_topology(), source.primitive_topology());
            assert_eq!(actual.get_aabb(), source.get_aabb());
            let size = actual.get_vertex_buffer_size()
                + actual.get_index_buffer_bytes().map_or(0, |data| data.len());
            assert!(size <= source.get_vertex_buffer_size());
            before += source.count_vertices();
            after += actual.count_vertices();
            let expanded = actual.clone().with_duplicated_vertices();
            assert!(
                expanded.create_packed_vertex_buffer_data()
                    == source.create_packed_vertex_buffer_data(),
                "altered vertex data in model {i}"
            );
        }
        if i == Bandit as usize + 1 {
            assert!(after < before);
            eprintln!("bandit shared mesh vertices {before} -> {after}");
        }
    }
}

#[test]
fn shared_mesh_respects_existing_indices_and_the_u16_limit() {
    use bevy::mesh::{Indices, PrimitiveTopology};

    let triangle = Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![Vec3::ZERO, Vec3::X, Vec3::Z]);
    assert!(shared_mesh(triangle.clone()).indices().is_none());
    let indices = Indices::U32(vec![2, 1, 0]);
    let indexed = triangle.with_inserted_indices(indices.clone());
    assert_eq!(shared_mesh(indexed).indices(), Some(&indices));

    let limit = u16::MAX as usize;
    for distinct in [limit, limit + 1] {
        let points: Vec<_> = (0..2 * limit)
            .map(|i| [(i % distinct) as f32, 0., 0.])
            .collect();
        let source = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points);
        let model = shared_mesh(source);
        assert_eq!(model.count_vertices(), distinct);
        let indices = model.indices().unwrap();
        assert_eq!(matches!(indices, Indices::U16(_)), distinct == limit);
        assert!(indices.iter().eq((0..2 * limit).map(|i| i % distinct)));
    }
}

#[test]
fn capacity_counts_complete_living_models_from_the_current_camera_once() {
    use crate::{
        enemy::{Arena, Target},
        scene::Region,
        wild::{STATION, capacity},
    };
    use bevy::ecs::system::SystemState;

    let hero = Region::Chama.origin() + vec3(STATION.x, 0., STATION.y);
    let mut arena = capacity(1);
    let mut world = World::new();
    let guard = world
        .spawn((Guard(0), Transform::default(), Visibility::Visible))
        .id();
    let mut visible = VisibleEntities::default();
    let mut camera = Camera::default();
    camera.computed.clip_from_view = Mat4::IDENTITY;
    let mesh = TypeId::of::<Mesh3d>();
    let ids = PARTS.map(|part| {
        world
            .spawn((
                ChildOf(guard),
                part,
                Mesh3d::default(),
                Aabb::from_min_max(vec3(-0.2, -0.2, 0.2), vec3(0.2, 0.2, 0.6)),
                GlobalTransform::IDENTITY,
            ))
            .id()
    });
    let mut state = SystemState::<VisibleGuards>::new(&mut world);
    let mut measure = |w: &World, camera: &Camera, list: &VisibleEntities, arena: &Arena| {
        state
            .get(w)
            .unwrap()
            .count(camera, &GlobalTransform::IDENTITY, list, arena, hero)
    };
    for &part in &ids[..4] {
        visible.push(part, mesh);
    }
    visible.push(ids[0], mesh); // A duplicate body cannot replace a missing boot.
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
    visible.push(ids[4], mesh);
    assert_eq!(measure(&world, &camera, &visible, &arena), (1, 0));
    arena.wild.as_mut().unwrap().prepare(
        &mut arena.mobs,
        &[Target {
            id: crate::character::CharacterId(1),
            pos: hero,
            combat: &mut default(),
        }],
    );
    assert_eq!(measure(&world, &camera, &visible, &arena), (1, 1));
    // A sliver of the arm crosses the edge even though its pivot is inside.
    world
        .entity_mut(ids[1])
        .insert(GlobalTransform::from_translation(vec3(0.9, 0., 0.)));
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
    world.entity_mut(ids[1]).insert(GlobalTransform::IDENTITY);
    camera.is_active = false;
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
    camera.is_active = true;
    arena.mobs[0].hp = 0;
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
}

#[test]
fn stationary_parts_stay_clean_and_reuse_tracks_motion_hit_and_species() {
    use crate::{
        scene::{Region::Chama, Scene},
        wild,
    };
    #[derive(Default, Resource)]
    struct Writes([usize; 4]);
    fn count(
        roots: Query<(), (With<Guard>, Changed<Transform>)>,
        parts: Query<(), (With<Part>, Changed<Transform>)>,
        meshes: Query<(), (With<Part>, Changed<Mesh3d>)>,
        paints: Query<(), (With<Part>, Changed<MeshMaterial3d<StandardMaterial>>)>,
        mut writes: ResMut<Writes>,
    ) {
        writes.0 = [
            roots.iter().count(),
            parts.iter().count(),
            meshes.iter().count(),
            paints.iter().count(),
        ];
    }
    let scene = Scene::Field(Chama);
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<Arenas>()
        .init_resource::<Writes>()
        .add_plugins(Models)
        .add_systems(Last, count);
    app.world_mut().spawn((
        LocalPlayer,
        Visit { scene, ..default() },
        Hero::field(Chama, wild::STATION),
    ));
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = wild::capacity(1);
    app.update();
    let check = |app: &mut App, expected: [usize; 4]| {
        app.update();
        assert_eq!(app.world().resource::<Writes>().0, expected);
    };
    check(&mut app, [0; 4]);
    {
        let mut scenes = app.world_mut().resource_mut::<Arenas>();
        let m = &mut scenes.get_mut(scene).mobs[0];
        m.pos.x += 0.1;
        m.previous = m.pos;
    }
    check(&mut app, [1, 0, 0, 0]);
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].flash = 10;
    check(&mut app, [0, 1, 0, 5]);
    check(&mut app, [0; 4]);
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].kind = Wolf;
    check(&mut app, [0, 5, 5, 0]);
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].flash = 0;
    check(&mut app, [0, 1, 0, 5]);
}
