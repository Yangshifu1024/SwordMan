use super::*;

#[test]
fn map_labels_follow_the_authored_stops_without_spilling_into_another_map() {
    for region in Region::ALL {
        let stops = crate::terrain::stops(region);
        if !stops.is_empty() {
            let labels: Vec<_> = (0..label_count()).filter_map(|i| stop(region, i)).collect();
            assert_eq!(labels, stops);
        }
    }
    assert_eq!(stop(Region::Chama, CHAMA.len()), None);
    assert_eq!(stop(Region::Pine, 1), Some(("松烟窑场", vec2(-6., 38.))));
    assert!(crate::terrain::stops(Region::Pine).contains(&("云松栈道", vec2(56., 113.))));
}

#[test]
fn elite_and_boss_markers_match_their_actual_encounters() {
    use crate::wild::Kind::{AxeChief, Boss, Claw, Warden};
    for region in [Region::Pine, Region::Reed, Region::Gorge] {
        let stops = crate::terrain::stops(region);
        assert!(!stops.is_empty(), "no map labels for {region:?}");
        let arena = crate::enemy::Arena::wild(region);
        let mut elites = 0;
        let mut boss_found = false;
        // These are the authored story pins. New deputies have no static pin,
        // and a leader territory appears only as the dynamic label above.
        for enemy in arena
            .mobs
            .iter()
            .filter(|m| matches!(m.kind, AxeChief | Claw | Warden | Boss))
        {
            assert!(enemy.elite());
            elites += 1;
            let point = (enemy.pos - region.origin()).xz();
            assert!(
                stops
                    .iter()
                    .any(|&(name, p)| name == enemy.kind.name() && p.distance(point) < 0.1)
            );
            if enemy.kind == crate::wild::Kind::Boss {
                boss_found = true;
                assert!(point.distance(crate::wild::BOSS_HOME) < 0.1);
            }
        }
        assert_eq!(elites, if region == Region::Gorge { 4 } else { 1 });
        assert_eq!(boss_found, region == Region::Gorge);
    }
}

#[test]
fn field_names_avoid_long_player_tags_and_the_map_controls() {
    for screen in [vec2(960., 540.), vec2(1152., 648.), vec2(1920., 1080.)] {
        let mut labels = FieldLabels::default();
        let center = screen * 0.5;
        let tag = player_tag(center, screen, "青墨听澜破晓长风");
        labels.begin(screen, tag);
        for anchor in [center, center + vec2(12., 7.), screen * vec2(0.5, 0.86)] {
            let size = vec2(64., 22.);
            let at = labels.pin(screen, anchor, size);
            let rect = Rect::from_corners(at, at + size);
            assert!(
                labels.0[..labels.0.len() - 1]
                    .iter()
                    .all(|r| r.intersect(rect).is_empty())
            );
            assert!(rect.min.cmpge(Vec2::ZERO).all() && rect.max.cmple(screen).all());
        }
    }
}

#[test]
fn a_crowded_court_keeps_the_boss_marker_above_the_action_bar() {
    for screen in [vec2(960., 540.), vec2(1152., 648.), vec2(1920., 1080.)] {
        let mut layout = FieldLabels::default();
        let gate = screen * vec2(0.5, 0.83);
        layout.begin(screen, player_tag(gate, screen, "临渊"));
        for size in [
            vec2(183., 22.),
            vec2(38., 22.),
            vec2(64., 22.),
            vec2(64., 22.),
        ] {
            let pos = layout.pin(screen, gate, size);
            let rect = Rect::from_corners(pos, pos + size);
            assert!(
                layout.0[..layout.0.len() - 1]
                    .iter()
                    .all(|r| r.intersect(rect).is_empty())
            );
        }
    }
}

#[test]
fn map_camera_and_sun_ignore_the_character_preview() {
    use bevy::camera::ScalingMode;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_systems(Update, (crate::view::follow, lens));
    let world = app.world_mut();
    world.spawn((
        LocalPlayer,
        Visit {
            map: true,
            ..Visit::start()
        },
        Hero::in_town(SPAWN),
    ));
    let ortho = || Projection::Orthographic(OrthographicProjection::default_3d());
    let studio = Transform::from_xyz(3., 1., 4.);
    let preview = world.spawn((Camera3d::default(), ortho(), studio)).id();
    let light = world.spawn(DirectionalLight::default()).id();
    let camera = world
        .spawn((WorldCamera, Camera3d::default(), ortho()))
        .id();
    let sun = world.spawn((WorldSun, DirectionalLight::default())).id();

    app.update();
    let world = app.world();
    assert_eq!(*world.get::<Transform>(preview).unwrap(), studio);
    assert_ne!(
        world.get::<Transform>(camera).unwrap().translation,
        Vec3::ZERO
    );
    let map_view = |entity| {
        let Projection::Orthographic(p) = world.get::<Projection>(entity).unwrap() else {
            panic!("orthographic camera required")
        };
        matches!(p.scaling_mode, ScalingMode::AutoMin { .. })
    };
    assert!(map_view(camera));
    assert!(!map_view(preview));
    let near = |entity| {
        world
            .get::<CascadeShadowConfig>(entity)
            .unwrap()
            .minimum_distance
    };
    assert_eq!(near(sun), 80.);
    assert_eq!(near(light), CascadeShadowConfig::default().minimum_distance);
}

#[test]
fn fields_keep_town_framing_across_travel_and_map_toggles() {
    use crate::view::follow;
    use bevy::{camera::ScalingMode, light::CascadeShadowConfigBuilder};
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_systems(Update, (follow, lens));
    let world = app.world_mut();
    let actor = world
        .spawn((LocalPlayer, Visit::start(), Hero::in_town(SPAWN)))
        .id();
    let camera = world
        .spawn((
            WorldCamera,
            Camera3d::default(),
            Projection::Orthographic(OrthographicProjection::default_3d()),
        ))
        .id();
    world.spawn((WorldSun, CascadeShadowConfigBuilder::default().build()));

    // Exercise the actual follow and cached lens systems in the same frame.
    let mut check = |scene: Scene, map: bool, size: (f32, f32), degrees: f32| {
        let mut player = app.world_mut().entity_mut(actor);
        player.insert(Visit {
            scene,
            map,
            ..default()
        });
        player.get_mut::<Hero>().unwrap().reset_to(match scene {
            Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
                Hero::in_city(scene, SPAWN)
            }
            Scene::Field(r) => Hero::field(r, r.entry()),
            Scene::Court(_) | Scene::Trial(..) => Hero::default(),
        });
        app.update();
        let world = app.world();
        let projection = world.get::<Projection>(camera).unwrap();
        let Projection::Orthographic(ortho) = projection else {
            panic!("orthographic camera required")
        };
        let ScalingMode::AutoMin {
            min_width,
            min_height,
        } = ortho.scaling_mode
        else {
            panic!("minimum viewport required")
        };
        assert_eq!((min_width, min_height), size);
        let pose = world.get::<Transform>(camera).unwrap();
        assert!(
            pose.rotation
                .abs_diff_eq(Quat::from_rotation_x(-degrees.to_radians()), 1e-5)
        );
        if !map {
            let feet = world.get::<Hero>(actor).unwrap().feet(1.);
            let focus = pose.translation + *pose.forward() * 25.;
            assert!(
                focus.abs_diff_eq(feet.with_y(1.34 + feet.y * 0.2), 1e-4),
                "{scene:?} feet={feet:?} focus={focus:?}"
            );
        }
    };
    check(Scene::Town, false, (15., 16.2), 47.);
    for r in Region::ALL {
        check(Scene::Field(r), false, (15., 16.2), 47.);
        check(Scene::Field(r), true, (245., 254.), 64.);
        check(Scene::Field(r), false, (15., 16.2), 47.);
        check(Scene::Town, false, (15., 16.2), 47.);
    }
    for city in crate::scene::City::ALL {
        check(city.scene(), false, (15., 16.2), 47.);
        check(city.scene(), true, (188., 144.), 64.);
    }
    check(Scene::Town, false, (15., 16.2), 47.);
    check(Scene::Court(1), false, (10., 10.3), 39.);
    check(Scene::Field(Region::Chama), false, (15., 16.2), 47.);
}
