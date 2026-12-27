use super::*;
use bevy::camera::primitives::MeshAabb;

#[test]
#[ignore = "Field mesh generation only, excludes ECS insertion, rendering and presentation"]
fn field_generation_cost() {
    use std::{
        hash::{DefaultHasher, Hash, Hasher},
        hint::black_box,
        time::Instant,
    };
    for r in Region::ALL {
        // Warm immutable collision data as at startup. Fingerprint the
        // ordered mesh attributes outside the measured interval.
        let parts = generate(r);
        let mut hash = DefaultHasher::new();
        let mut vertices = 0;
        for part in &parts {
            vertices += part.mesh.count_vertices();
            part.cover.is_some().hash(&mut hash);
            for (_, values) in part.mesh.attributes() {
                values.get_bytes().hash(&mut hash);
            }
        }
        eprintln!(
            "mesh {r:?} parts={} vertices={vertices} attributes={:016x}",
            parts.len(),
            hash.finish()
        );
    }
    for round in 1..=5 {
        for r in Region::ALL {
            let start = Instant::now();
            let mut parts = black_box(generate(black_box(r)));
            let us = start.elapsed().as_micros();
            // Mirror the two Bevy extraction paths. Exclude drop, asset
            // events, scheduling, GPU upload and drawing from both times.
            let start = Instant::now();
            let extracted: Vec<_> = parts
                .iter_mut()
                .map(|part| {
                    if part.mesh.asset_usage == RenderAssetUsages::RENDER_WORLD {
                        part.mesh.take_gpu_data().unwrap()
                    } else {
                        part.mesh.clone()
                    }
                })
                .collect();
            let extract_us = start.elapsed().as_micros();
            eprintln!("generate {round} {r:?} {us} {extract_us}");
            drop(black_box(extracted));
        }
    }
}

#[test]
fn prefetch_starts_outside_the_interaction_radius_only_at_an_open_gate() {
    assert_eq!(nearby(Scene::Town, crate::town::SPAWN, true), None);
    assert_eq!(nearby(Scene::Town, Vec2::ZERO, true), None);
    for r in Region::ALL {
        let approach = r.gate() - r.gate().normalize() * 6.;
        assert_eq!(r.city().gate_at(approach), None);
        assert_eq!(nearby(r.city(), approach, true), Some(r));
        assert_eq!(
            nearby(r.city(), approach, false),
            (r != Region::Gorge).then_some(r)
        );
    }
}

#[test]
fn revisiting_regions_keeps_only_three_render_trees_and_releases_old_meshes() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Mesh>();
    let mut cache = Cache::default();
    let mut previous = None;
    let matte = Handle::default();
    for (i, r) in Region::ALL
        .into_iter()
        .chain([Region::Chama, Region::Palace].into_iter().cycle().take(20))
        .enumerate()
    {
        let old = cache.fields.get(&r).map(|field| field.root);
        let next = app
            .world_mut()
            .resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
                let mut cmd = world.commands();
                let next = cache.prepare(&mut cmd, &mut meshes, r, &matte, true);
                cache.show(&mut cmd, next);
                cache.prune(&mut cmd);
                next.unwrap()
            });
        app.world_mut().flush();
        app.update();
        app.update();
        let world = app.world_mut();
        if let Some(root) = old {
            assert_eq!(root, next);
        }
        if let Some(last) = previous {
            assert_eq!(world.get::<Visibility>(last), Some(&Visibility::Hidden));
        }
        previous = Some(next);
        assert_eq!(world.get::<Visibility>(next), Some(&Visibility::Inherited));
        assert_eq!(cache.fields.len(), 3.min(i + 1));
        let in_use = world.query::<&Mesh3d>().iter(world).count();
        assert!(in_use > 0);
        assert_eq!(
            in_use,
            world.resource::<Assets<Mesh>>().len(),
            "orphaned mesh after {r:?}"
        );
    }
}

#[test]
fn approach_stages_hidden_meshes_and_fast_entry_reuses_every_part() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    let world = app.world_mut();
    let mut cache = Cache::default();
    let mut meshes = Assets::<Mesh>::default();
    let r = Region::Chama;
    let matte = Handle::default();
    let prepare = |cache: &mut Cache, world: &mut World, meshes: &mut Assets<Mesh>, enter| {
        let visible = cache.prepare(&mut world.commands(), meshes, r, &matte, enter);
        cache.show(&mut world.commands(), visible);
        world.flush();
    };
    // Capture the generated set before polling it. Even a worker that
    // finishes immediately cannot publish a batch before this snapshot.
    let mut field = Field::new(&mut world.commands(), r, false);
    let root = field.root;
    let Stage::Generating(task) = &mut field.stage else {
        panic!("expected a pending worker")
    };
    let parts = block_on(task);
    let count = parts.len();
    let covers = parts.iter().filter(|p| p.cover.is_some()).count();
    assert!(covers > 0 && covers < count);
    let vertices: usize = parts.iter().map(|p| p.mesh.count_vertices()).sum();
    field.stage = Stage::Uploading(parts.into_iter());
    cache.fields.insert(r, field);
    prepare(&mut cache, world, &mut meshes, false);
    assert!((1..count).contains(&meshes.len()));
    assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Hidden));

    prepare(&mut cache, world, &mut meshes, true);
    assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Inherited));
    assert_eq!(
        world.get::<Transform>(root).unwrap().translation,
        r.origin()
    );
    assert_eq!(world.get::<Children>(root).unwrap().len(), count);
    assert_eq!(world.query::<&Cover>().iter(world).count(), covers);
    assert_eq!(
        meshes
            .iter()
            .map(|(_, m)| m.count_vertices())
            .sum::<usize>(),
        vertices
    );
    assert!(meshes.iter().all(|(_, m)| m.final_aabb.is_some()));
    for (_, mesh) in meshes.iter_mut() {
        assert_eq!(mesh.asset_usage, RenderAssetUsages::RENDER_WORLD);
        let extracted = mesh.take_gpu_data().unwrap();
        assert!(mesh.try_attributes().is_err());
        assert_eq!(mesh.get_aabb(), extracted.get_aabb());
    }
    cache.show(&mut world.commands(), None);
    world.flush();
    assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Hidden));
    prepare(&mut cache, world, &mut meshes, true);
    assert_eq!(cache.visible, Some(root));
    assert_eq!(meshes.len(), count);
    assert_eq!(cache.fields.len(), 1);

    // A revisit can mix already-extracted terrain and CPU-readable
    // indexed models. Keep the same camera statistics for both.
    use bevy::{camera::visibility::VisibleEntities, ecs::system::RunSystemOnce};
    let cube = world.spawn(Mesh3d(meshes.add(Cuboid::default()))).id();
    let mut visible = VisibleEntities::default();
    for child in world.get::<Children>(root).unwrap().iter().chain([cube]) {
        visible.push(child, std::any::TypeId::of::<Mesh3d>());
    }
    world.insert_resource(meshes);
    let stats = world
        .run_system_once(move |stats: crate::profile::MeshStats| stats.count(&visible))
        .unwrap();
    assert_eq!(stats, (count + 1, vertices / 3 + 12));
}
