use super::*;
use crate::{
    enemy::Arena,
    quests::Npc,
    scene::{Region, Scene},
    wild,
};

#[test]
fn names_match_the_live_enemy_including_elites_and_hide_on_death() {
    let court = Arena::battle();
    assert_eq!(Label::enemy(&court.mobs[0]).unwrap().name, "演武守卫");
    assert_eq!(Label::enemy(&court.mobs[1]).unwrap().name, "精英守卫");
    for region in Region::ALL {
        for mut mob in Arena::wild(region).mobs {
            let label = Label::enemy(&mob).unwrap();
            assert_eq!((label.name, label.level), (mob.kind.name(), mob.level));
            assert_eq!(
                matches!(label.rank, Rank::Boss),
                mob.kind.is_boss() || mob.kind.is_leader()
            );
            assert_eq!(matches!(label.rank, Rank::Boss | Rank::Elite), mob.elite());
            mob.hp = 0;
            assert!(Label::enemy(&mob).is_none());
        }
    }
    for npc in Npc::ALL.into_iter().chain([Npc::Driver]) {
        assert!(!npc.name().is_empty());
        assert!((1..=50).contains(&npc.display_level()));
    }
}

fn camera(scale: f32) -> Camera {
    use bevy::camera::RenderTargetInfo;
    let mut cam = Camera::default();
    cam.computed.clip_from_view = Mat4::from_scale(vec3(0.1, 0.1, 1.));
    cam.computed.target_info = Some(RenderTargetInfo {
        physical_size: (vec2(1152., 648.) * scale).as_uvec2(),
        scale_factor: scale,
    });
    cam
}

fn label_app() -> App {
    let mut app = App::new();
    app.init_resource::<Arenas>()
        .init_resource::<Menu>()
        .init_resource::<Panels>()
        .add_systems(Startup, |mut cmd: Commands| setup(&mut cmd, default()))
        .add_systems(Update, project);
    app
}

#[test]
fn enemy_levels_change_color_at_the_reward_and_danger_boundaries() {
    let grey = Color::srgb_u8(177, 185, 193);
    let green = Color::srgb_u8(130, 235, 148);
    let orange = Color::srgb_u8(255, 173, 77);
    let red = Color::srgb_u8(255, 103, 103);
    for (level, color) in [
        (1, grey),
        (5, grey),
        (6, green),
        (10, green),
        (11, orange),
        (15, orange),
        (16, red),
        (200, red),
    ] {
        for rank in [Rank::Enemy, Rank::Elite, Rank::Boss] {
            let (name, tint) = rank.colors(10, level);
            assert_eq!(tint, color);
            assert_eq!(name, rank.colors(1, level).0);
        }
        for rank in [Rank::Service, Rank::Citizen] {
            assert_eq!(rank.colors(10, level), rank.colors(1, level));
        }
    }
}

#[test]
fn crossing_death_and_scene_changes_do_not_shuffle_visible_names() {
    let mut app = label_app();
    let world = app.world_mut();
    let scene = Scene::default();
    *world.resource_mut::<Arenas>().get_mut(scene) = Arena::battle();
    let player = world
        .spawn((LocalPlayer, Visit::default(), Progress::default()))
        .id();
    world.spawn((WorldCamera, camera(2.), GlobalTransform::IDENTITY));
    let centre = GlobalTransform::from_translation(vec3(0., 0., 0.5));
    let normal = world.spawn((Guard(0), centre, Visibility::Visible)).id();
    world.spawn((Guard(1), centre, Visibility::Visible));
    for (name, visible) in [
        ("阿牛", InheritedVisibility::VISIBLE),
        ("阿策", InheritedVisibility::HIDDEN),
    ] {
        world.spawn((Townsperson { name, level: 3 }, centre, visible));
    }
    let find = |app: &mut App, name: &str| {
        let w = app.world_mut();
        w.query::<(Entity, &Plate, &Node, &UiTransform)>()
            .iter(w)
            .find(|(_, p, node, _)| {
                node.display == Display::Flex && p.shown.unwrap().0.name == name
            })
            .map(|(id, _, _, tr)| (id, tr.translation))
    };

    app.update();
    let elite = find(&mut app, "精英守卫").unwrap();
    let guard = find(&mut app, "演武守卫").unwrap();
    assert_ne!(elite.0, guard.0);
    let level_text = app.world().get::<Children>(guard.0).unwrap()[1];
    let tint = |app: &App| app.world().get::<TextColor>(level_text).unwrap().0;
    let original = tint(&app);
    app.world_mut().get_mut::<Progress>(player).unwrap().level = 6;
    app.update();
    assert_ne!(original, tint(&app));
    assert_eq!(tint(&app), crate::hud::enemy_level_color(6, 1));
    let outside = GlobalTransform::from_translation(vec3(-25., 0., 0.5));
    for pos in [outside, centre] {
        app.world_mut().entity_mut(normal).insert(pos);
        app.update();
        assert_eq!(find(&mut app, "精英守卫"), Some(elite));
    }
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[1].hp = 0;
    app.update();
    assert!(find(&mut app, "精英守卫").is_none());
    assert_eq!(find(&mut app, "演武守卫"), Some(guard));

    app.world_mut().entity_mut(player).insert(Visit::start());
    app.update();
    assert!(find(&mut app, "演武守卫").is_none());
    let citizen = find(&mut app, "阿牛").unwrap();
    assert!(find(&mut app, "阿策").is_none());
    for map in [true, false] {
        app.world_mut().get_mut::<Visit>(player).unwrap().map = map;
        app.update();
        assert_eq!(find(&mut app, "阿牛"), (!map).then_some(citizen));
    }
}

#[test]
fn moving_a_label_keeps_its_layout_and_text_clean_at_any_dpi() {
    #[derive(Resource, Default)]
    struct Writes(usize, usize);
    let mut app = label_app();
    app.init_resource::<Writes>().add_systems(
        Last,
        |nodes: Query<(), (With<Plate>, Changed<Node>)>,
         texts: Query<(), Changed<Text>>,
         mut writes: ResMut<Writes>| {
            *writes = Writes(nodes.iter().count(), texts.iter().count());
        },
    );
    let scene = Scene::Field(Region::Chama);
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = wild::capacity(1);
    app.world_mut().spawn((
        LocalPlayer,
        Visit { scene, ..default() },
        Progress::default(),
    ));
    let guard = app
        .world_mut()
        .spawn((
            Guard(0),
            GlobalTransform::from_translation(vec3(0., 0., 0.5)),
            Visibility::Visible,
        ))
        .id();
    let view = app
        .world_mut()
        .spawn((WorldCamera, camera(2.), GlobalTransform::IDENTITY))
        .id();
    app.update();
    let world = app.world_mut();
    let id = world
        .query_filtered::<(Entity, &Node), With<Plate>>()
        .iter(world)
        .find(|(_, n)| n.display == Display::Flex)
        .unwrap()
        .0;
    world
        .entity_mut(guard)
        .insert(GlobalTransform::from_translation(vec3(0.5, 0., 0.5)));
    app.update();
    let Writes(nodes, texts) = *app.world().resource::<Writes>();
    assert_eq!((nodes, texts), (0, 0));
    let shift = app.world().get::<UiTransform>(id).unwrap().translation;
    assert_ne!(shift.x, px(0.));
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].level += 1;
    app.update();
    assert_eq!(app.world().resource::<Writes>().1, 1);
    app.world_mut().entity_mut(view).insert(camera(1.25));
    app.update();
    let node = app.world().get::<Node>(id).unwrap();
    assert_eq!((node.left, node.top), (px(0.), px(0.)));
    assert_eq!(app.world().resource::<Writes>().0, 0);
    let offset = app.world().get::<UiTransform>(id).unwrap().translation;
    assert_ne!(offset.x, px(0.));
}
