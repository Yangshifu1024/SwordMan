mod auto;
mod auto_long;
mod campaign;
mod embroidery;
pub(crate) mod endgame;
mod input;
mod instances;
mod journey;
mod leader_travel;
mod north_campaign;
mod north_services;
pub(crate) mod regions;
mod sun_campaign;

use crate::{
    court, demo,
    movement::{Hero, SPEED},
    simulation::Simulation,
    town, view,
};
use KeyCode::*;
use avian3d::prelude::PhysicsPlugins;
use bevy::{prelude::*, time::TimeUpdateStrategy};
use std::time::Duration;

fn world() -> App {
    game(false)
}

pub(crate) fn explore_frustum(width: f32) -> bevy::camera::primitives::Frustum {
    use bevy::camera::CameraProjection;
    let mode = view::CameraMode::Explore;
    let mut projection = OrthographicProjection {
        scaling_mode: mode.scale(),
        ..OrthographicProjection::default_3d()
    };
    projection.update(width, 900.);
    let rotation = Quat::from_rotation_x(-mode.pitch());
    let camera = Transform::from_rotation(rotation).with_translation(rotation * Vec3::Z * 25.);
    projection.compute_frustum(&camera.into())
}

pub(crate) fn simulation() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        PhysicsPlugins::default(),
        Simulation,
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 60.,
    )))
    .add_systems(Startup, court::colliders);
    app
}

fn game(in_town: bool) -> App {
    let mut app = simulation();
    app.add_plugins(crate::input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .add_systems(Update, view::follow);
    app.world_mut()
        .spawn((view::WorldCamera, Camera3d::default(), Transform::default()));
    if in_town {
        app.add_systems(
            Startup,
            (town::simulation_colliders, crate::terrain::colliders),
        );
        crate::input::start_in_town(&mut app);
    }
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    app
}

fn restart(app: &mut App) {
    use crate::input::{Actions, InputCursor, InputQueue, PlayerCommand, Travel};
    let actor = local_entity(app);
    let id = app
        .world()
        .get::<crate::character::Character>(actor)
        .unwrap()
        .id;
    let sequence = app.world().get::<InputCursor>(actor).unwrap().0 + 1;
    app.world_mut()
        .resource_mut::<InputQueue>()
        .submit(PlayerCommand {
            actor: id,
            sequence,
            actions: Actions {
                travel: Some(Travel::Restart),
                ..default()
            },
        });
    advance(app, 1, &[]);
}

fn advance(app: &mut App, frames: usize, input: &[KeyCode]) {
    for _ in 0..frames {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
        for key in [
            KeyA, KeyS, KeyD, KeyW, Space, KeyR, KeyJ, KeyK, KeyL, KeyM, KeyE, KeyF, Tab, Escape,
        ] {
            if input.contains(&key) {
                keys.press(key);
            } else {
                keys.release(key);
            }
        }
        app.update();
    }
}

fn local_entity(app: &App) -> Entity {
    app.world()
        .resource_entity::<crate::character::LocalPlayer>()
        .unwrap()
}
fn visit(app: &App) -> &town::Visit {
    app.world().get::<town::Visit>(local_entity(app)).unwrap()
}
fn hero(app: &App) -> &Hero {
    app.world().get::<Hero>(local_entity(app)).unwrap()
}
fn feet(app: &App) -> Vec3 {
    hero(app).feet(1.)
}
fn camera(app: &mut App) -> Vec3 {
    let world = app.world_mut();
    world
        .query_filtered::<&Transform, With<view::WorldCamera>>()
        .single(world)
        .unwrap()
        .translation
}

#[test]
fn equal_speed_in_all_screen_directions() {
    let mut app = world();
    for (keys, x, z) in [
        (&[KeyW][..], 0., -1.),
        (&[KeyS], 0., 1.),
        (&[KeyA], -1., 0.),
        (&[KeyD], 1., 0.),
        (&[KeyW, KeyD], 1., -1.),
        (&[KeyW, KeyA], -1., -1.),
        (&[KeyS, KeyA], -1., 1.),
        (&[KeyS, KeyD], 1., 1.),
    ] {
        restart(&mut app);
        advance(&mut app, 12, keys);
        let a = feet(&app);
        advance(&mut app, 30, keys);
        let expected = Vec3::new(x, 0., z).normalize() * SPEED * 0.5;
        assert!(
            (feet(&app) - a).abs_diff_eq(expected, 0.005),
            "{keys:?} {:?}",
            feet(&app) - a
        );
        assert!(hero(&app).grounded);
    }
}

fn double_jump(app: &mut App) {
    for _ in 0..2 {
        advance(app, 1, &[Space]);
        advance(app, 17, &[]);
    }
    assert!(hero(app).can_flip());
}

#[test]
fn hold_does_not_repeat_and_fourth_jump_is_rejected() {
    let mut app = world();
    assert_eq!(hero(&app).jumps(), 3);
    advance(&mut app, 18, &[Space]);
    assert!((1.3..1.45).contains(&feet(&app).y));
    assert_eq!(hero(&app).jumps(), 2);
    assert!(!hero(&app).can_flip());
    advance(&mut app, 1, &[]);
    advance(&mut app, 12, &[Space]);
    assert_eq!(hero(&app).jumps(), 1);
    assert!(hero(&app).can_flip());
    assert!(feet(&app).y > 2.5);
    advance(&mut app, 1, &[]);
    advance(&mut app, 1, &[Space]);
    assert_eq!(hero(&app).jumps(), 0);
    assert!(!hero(&app).can_flip());
    assert!(hero(&app).vertical_speed() > 0.);
    advance(&mut app, 1, &[]);
    let v = hero(&app).vertical_speed();
    advance(&mut app, 1, &[Space]);
    assert!(hero(&app).vertical_speed() < v);
    assert_eq!(hero(&app).jumps(), 0);
    advance(&mut app, 54, &[Space]);
    assert!(hero(&app).grounded);
    assert_eq!(hero(&app).jumps(), 3);
}

#[test]
fn flip_uses_new_direction_or_last_facing_and_normalizes_diagonals() {
    for (keys, direction) in [
        (&[Space][..], Vec2::NEG_X),
        (&[Space, KeyD], Vec2::X),
        (&[Space, KeyD, KeyW], Vec2::new(1., -1.).normalize()),
    ] {
        let mut app = world();
        double_jump(&mut app);
        advance(&mut app, 4, &[KeyA]);
        assert!(hero(&app).velocity.x < 0.);
        let start = feet(&app);
        advance(&mut app, 1, keys);
        assert!((feet(&app) - start).xz().dot(direction) > 0.);
        advance(&mut app, 23, &[]);
        let delta = (feet(&app) - start).xz();
        assert!(
            delta.abs_diff_eq(direction * 3., 0.01),
            "{keys:?} {delta:?}"
        );
    }
}

#[test]
fn releasing_during_a_flip_carries_momentum_with_double_jump_drag() {
    let mut app = world();
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 17, &[]);
    advance(&mut app, 14, &[KeyD, Space]);
    let air_speed = hero(&app).velocity.x;
    advance(&mut app, 1, &[]);
    let drag = air_speed - hero(&app).velocity.x;
    assert!(drag > 0.);

    let start = feet(&app).x;
    advance(&mut app, 6, &[KeyD, Space]);
    advance(&mut app, 18, &[]);
    assert!((feet(&app).x - start - 3.).abs() < 0.01);
    // Compare actual travel after the last forced step, including tick 25.
    for step in 1..=6 {
        let x = feet(&app).x;
        advance(&mut app, 1, &[]);
        let speed = (feet(&app).x - x) * 60.;
        let expected = air_speed - drag * step as f32;
        assert!(
            (speed - expected).abs() < 0.001,
            "{step} {speed} {expected}"
        );
    }
}

#[test]
fn flip_grants_no_damage_or_invulnerability_and_preserves_cooldowns() {
    let mut app = world();
    guards(&mut app, &[(1., 0.)]);
    for _ in 0..2 {
        advance(&mut app, 1, &[Space]);
        advance(&mut app, 1, &[]);
    }
    let actor = local_entity(&app);
    app.world_mut()
        .get_mut::<Hero>(actor)
        .unwrap()
        .combat
        .cooldown = [30, 28, 26];
    advance(&mut app, 1, &[Space]);
    for _ in 0..23 {
        let combat = &hero(&app).combat;
        assert!(combat.swing.is_none());
        assert_eq!(combat.invulnerable, 0);
        advance(&mut app, 1, &[]);
    }
    assert_eq!(hero(&app).combat.cooldown, [6, 4, 2]);
    assert_eq!(mobs(&app)[0].hp, 96);
}

#[test]
fn airborne_attacks_can_start_during_a_flip() {
    for (key, strike) in [
        (KeyJ, Strike::Air1),
        (KeyK, Strike::Plunge),
        (KeyL, Strike::Dash),
    ] {
        let mut app = world();
        double_jump(&mut app);
        advance(&mut app, 4, &[Space]);
        assert!(hero(&app).flip_at(1.).is_some());
        advance(&mut app, 1, &[key]);
        assert_eq!(hero(&app).visible_swing().unwrap().kind, strike);
        assert!(hero(&app).flip_at(1.).is_none());
        assert_eq!(hero(&app).jumps(), 0);
    }
}

#[test]
fn buffered_flip_keeps_the_pressed_direction_and_waits_for_the_last_active_hit() {
    let mut app = world();
    double_jump(&mut app);
    let end = Strike::Air1.data().end as usize;
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, end - 3, &[]);
    advance(&mut app, 1, &[Space, KeyA]);
    advance(&mut app, 1, &[KeyD]);
    let last = hero(&app).visible_swing().unwrap();
    assert_eq!(last.frame() as usize, end - 1);
    assert!(hero(&app).can_flip());
    let start = feet(&app);
    advance(&mut app, 1, &[KeyD]);
    assert_eq!(hero(&app).flip_at(0.5), Some(0.5));
    assert!(hero(&app).visible_swing().is_none());
    assert_eq!(hero(&app).combat.air_count, 1);
    advance(&mut app, 23, &[KeyD]);
    assert!((feet(&app).x - start.x + 3.).abs() < 0.01);
    advance(&mut app, 1, &[KeyD]);
    assert!(hero(&app).flip_at(1.).is_none());
    assert!(feet(&app).x > start.x - 3.);
}

#[test]
fn third_jump_cannot_interrupt_plunge() {
    let mut app = world();
    double_jump(&mut app);
    advance(&mut app, 1, &[KeyK]);
    assert!(hero(&app).combat.diving());
    advance(&mut app, 1, &[Space]);
    assert!(hero(&app).combat.diving());
    assert_eq!(hero(&app).jumps(), 1);
    advance(&mut app, 20, &[]);
    assert!(hero(&app).grounded && hero(&app).combat.wave.is_some());
}

#[test]
fn camera_trails_the_hero_through_reversals_and_stops_without_recoil() {
    let mut app = world();
    let offset = camera(&mut app).xz() - feet(&app).xz();
    for (keys, sign) in [([KeyD, KeyS], 1.), ([KeyA, KeyW], -1.)] {
        advance(&mut app, 30, &keys);
        let focus = camera(&mut app).xz() - offset;
        let lag = (feet(&app).xz() - focus) * sign;
        assert!(lag.min_element() > 0., "{keys:?}: {lag:?}");
    }

    let mut previous = camera(&mut app).xz();
    for _ in 0..45 {
        advance(&mut app, 1, &[]);
        let current = camera(&mut app).xz();
        assert!((current - previous).max_element() < 1e-5);
        previous = current;
    }
    assert!((previous - offset).abs_diff_eq(feet(&app).xz(), 0.001));
}

#[test]
fn air_momentum_camera_and_reset() {
    let mut app = world();
    let start = camera(&mut app);
    advance(&mut app, 30, &[KeyS, KeyA]);
    let takeoff = feet(&app);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 17, &[]);
    assert!((feet(&app) - takeoff).xz().length() > 1.25);
    let travel = camera(&mut app) - start;
    assert!(travel.x < -2. && travel.z > 2.);
    // 起跳 0.3 秒时镜头只抬高约 18 厘米，保持落点可见。
    assert!((0.16..0.19).contains(&travel.y), "{travel:?}");
    restart(&mut app);
    assert!(feet(&app).length() < 0.02 && camera(&mut app).abs_diff_eq(start, 0.02));
}

#[test]
fn high_platform_requires_second_jump() {
    let mut app = world();
    advance(&mut app, 60, &[KeyD]);
    advance(&mut app, 50, &[KeyW, Space]);
    assert!(
        feet(&app).z > -2.2 && hero(&app).grounded,
        "{:?}",
        feet(&app)
    );
    advance(&mut app, 1, &[KeyW]);
    advance(&mut app, 17, &[KeyW, Space]);
    advance(&mut app, 1, &[KeyW]);
    advance(&mut app, 24, &[KeyW, Space]);
    advance(&mut app, 20, &[]);
    assert!(
        (feet(&app).y - 2.15).abs() < 0.02 && hero(&app).grounded,
        "{:?}",
        feet(&app)
    );
}

#[test]
fn demo_visits_both_platforms() {
    let mut app = world();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(demo::interval()));
    for i in 0..270 {
        app.insert_resource(demo::keys_at(i));
        app.update();
        if i == 97 {
            assert!((feet(&app).y - 2.15).abs() < 0.02 && hero(&app).grounded);
        }
        if i == 205 {
            assert!((feet(&app).y - 1.).abs() < 0.02 && hero(&app).grounded);
        }
    }
}

#[test]
fn walls_slide_without_restoring_a_spent_jump() {
    let mut app = world();
    advance(&mut app, 120, &[KeyD]);
    let corner = feet(&app);
    assert!((8.6..8.7).contains(&corner.x));
    advance(&mut app, 1, &[KeyD, KeyS, Space]);
    advance(&mut app, 16, &[KeyD, KeyS]);
    advance(&mut app, 16, &[KeyD, KeyS, Space]);
    assert_eq!(hero(&app).jumps(), 1);
    assert!((feet(&app).x - corner.x).abs() < 0.01 && feet(&app).z > 1.5);
    advance(&mut app, 1, &[KeyD, KeyS]);
    let before_flip = feet(&app);
    advance(&mut app, 12, &[KeyD, KeyS, Space]);
    assert_eq!(hero(&app).jumps(), 0);
    assert!((feet(&app).x - corner.x).abs() < 0.01 && feet(&app).z > before_flip.z);
    advance(&mut app, 12, &[]);
    assert!(hero(&app).velocity.x.abs() < 0.01);
    let end = feet(&app);
    advance(&mut app, 1, &[]);
    assert!((feet(&app).x - corner.x).abs() < 0.01 && feet(&app).z > end.z);
    for _ in 0..120 {
        advance(&mut app, 1, &[KeyD, KeyS]);
        let p = feet(&app);
        assert!(p.x < 8.7 && p.z < 7.5 && p.y > -0.005);
    }
    assert!(hero(&app).grounded);
}

#[test]
fn late_jump_off_a_ledge_keeps_the_air_jump() {
    let mut app = world();
    advance(&mut app, 60, &[KeyA]);
    advance(&mut app, 12, &[KeyW]);
    advance(&mut app, 47, &[KeyW, Space]);
    assert!(hero(&app).grounded && feet(&app).y > 0.99);
    for _ in 0..52 {
        advance(&mut app, 1, &[KeyS]);
        if !hero(&app).grounded {
            break;
        }
    }
    assert!(!hero(&app).grounded);
    advance(&mut app, 2, &[KeyS]);
    advance(&mut app, 1, &[KeyS, Space]);
    assert!(hero(&app).vertical_speed() > 8.);
    assert_eq!(hero(&app).jumps(), 2);
}

#[test]
fn press_just_before_landing_is_buffered_once() {
    let mut app = world();
    double_jump(&mut app);
    advance(&mut app, 1, &[Space]);
    for _ in 0..50 {
        advance(&mut app, 1, &[]);
        if feet(&app).y < 0.42 {
            break;
        }
    }
    assert!(!hero(&app).grounded && hero(&app).jumps() == 0);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 6, &[]);
    assert!(hero(&app).vertical_speed() > 5.);
    assert_eq!(hero(&app).jumps(), 2);
    advance(&mut app, 42, &[]);
    assert!(hero(&app).grounded);
}

use crate::{
    combat::{Strike, in_sector},
    enemy::{Arena, Demon},
    scene::Arenas,
};
fn guards(app: &mut App, points: &[(f32, f32)]) {
    arena_mut(app).mobs = points
        .iter()
        .map(|&(x, z)| Demon::new(x, z, 96, 240))
        .collect();
}
fn mobs(app: &App) -> &[Demon] {
    &arena_for(app, local_entity(app)).mobs
}
fn arena_for(app: &App, player: Entity) -> &Arena {
    let scene = app.world().get::<town::Visit>(player).unwrap().scene;
    app.world().resource::<Arenas>().get(scene)
}
fn arena_mut(app: &mut App) -> &mut Arena {
    let scene = visit(app).scene;
    app.world_mut()
        .resource_mut::<Arenas>()
        .into_inner()
        .get_mut(scene)
}

#[test]
fn battle_route() {
    let mut app = world();
    *arena_mut(&mut app) = Arena::battle();
    let actor = local_entity(&app);
    app.world_mut()
        .get_mut::<crate::progression::Progress>(actor)
        .unwrap()
        .enhancement = demo::BATTLE_ENHANCEMENT;
    app.insert_resource(TimeUpdateStrategy::ManualDuration(demo::interval()));
    let mut seen = [false; 9];
    let mut most = 0;
    for i in 0..demo::BATTLE_FRAMES {
        app.insert_resource(demo::battle_keys(i));
        app.update();
        let c = &hero(&app).combat;
        if let Some(a) = &c.swing
            && a.has_hit()
        {
            seen[a.kind as usize] = true;
        }
        most = most.max(c.chain);
    }
    assert_eq!(seen, [true; 9]);
    assert!(most >= 15);
    assert!(hero(&app).combat.life > 0 && hero(&app).combat.life < 100);
    assert_eq!(arena_for(&app, local_entity(&app)).remaining(), 0);
}

#[test]
fn sector_boundaries() {
    for i in 0..8 {
        let dir = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4);
        assert!(in_sector(dir * 2.2, dir, 2.22, 120.));
        assert!(in_sector(
            dir.rotate(Vec2::from_angle(59_f32.to_radians())),
            dir,
            2.22,
            120.
        ));
        assert!(!in_sector(
            dir.rotate(Vec2::from_angle(61_f32.to_radians())),
            dir,
            2.22,
            120.
        ));
        assert!(!in_sector(dir * 2.3, dir, 2.22, 120.));
        assert!(!in_sector(-dir, dir, 2.22, 120.));
    }
}

#[test]
fn light_attack_hits_a_crowd_once_and_can_turn_in_hit_stop() {
    let mut app = world();
    guards(
        &mut app,
        &[(1.5, 0.55), (1.38, -0.92), (-1., 0.), (0., 1.5)],
    );
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, 7, &[]);
    assert_eq!(hero(&app).combat.stop, 3);
    assert_eq!(
        mobs(&app).iter().map(|m| m.hp).collect::<Vec<_>>(),
        [86, 86, 96, 96]
    );
    advance(&mut app, 1, &[KeyA]);
    assert_eq!(hero(&app).combat.face, Vec2::NEG_X);
    advance(&mut app, 4, &[]);
    advance(&mut app, 8, &[KeyD]);
    assert_eq!(
        mobs(&app).iter().map(|m| m.hp).collect::<Vec<_>>(),
        [86, 86, 86, 96]
    );
}

#[test]
fn sweep_tracks_sparse_targets_across_93_slots_and_resets_on_the_next_cut() {
    let mut app = world();
    let mut points = [(-1.5, 0.); 93];
    for i in [0, 32, 92] {
        points[i] = (1.5, 0.);
    }
    guards(&mut app, &points);
    let check = |app: &App, damage: i32| {
        for (i, m) in mobs(app).iter().enumerate() {
            let expected = if m.pos.x > 0. { 96 - damage } else { 96 };
            assert_eq!(m.hp, expected, "target {}", i + 1);
        }
    };

    advance(&mut app, 8, &[KeyJ]);
    check(&app, 10);
    arena_mut(&mut app).mobs.rotate_right(2);
    advance(&mut app, 6, &[KeyJ]);
    check(&app, 10);
    assert_eq!(hero(&app).combat.chain, 3);
    advance(&mut app, 17, &[KeyJ]);
    check(&app, 24);
    assert_eq!(hero(&app).combat.chain, 6);
}

#[test]
fn sweep_hits_all_93_overlapping_targets_once() {
    let mut app = world();
    guards(&mut app, &[(1.5, 0.); 93]);
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, 14, &[]);
    assert_eq!(hero(&app).combat.chain, 93);
    assert!(mobs(&app).iter().all(|m| m.hp == 86));
}

#[test]
fn a_new_life_in_the_same_slot_can_be_hit_during_the_same_sweep() {
    let mut app = world();
    guards(&mut app, &[(1.5, 0.)]);
    arena_mut(&mut app).mobs[0].hp = 10;
    advance(&mut app, 8, &[KeyJ]);
    assert_eq!(mobs(&app)[0].hp, 0);
    guards(&mut app, &[(1.5, 0.)]);
    advance(&mut app, 6, &[]);
    assert_eq!(mobs(&app)[0].hp, 86);
    assert_eq!(hero(&app).combat.chain, 2);
    assert_eq!(hero(&app).combat.stop, 0);
}

#[test]
fn turning_to_a_second_target_does_not_repeat_launch_or_refresh_air_hang() {
    use crate::{combat::HANG, movement::JUMP_SPEED};
    let mut app = world();
    guards(&mut app, &[(1.5, 0.), (-1.5, 0.)]);
    for _ in 0..60 {
        advance(&mut app, 1, &[KeyJ]);
        if hero(&app).combat.lifted() {
            break;
        }
    }
    assert_eq!(hero(&app).vertical_speed(), JUMP_SPEED);
    advance(&mut app, 5, &[KeyA, KeyJ]);
    assert!(mobs(&app).iter().all(|m| m.vel.y > 0.));
    assert!(hero(&app).vertical_speed() < JUMP_SPEED);
    assert_eq!(hero(&app).combat.stop, 0);

    for _ in 0..20 {
        advance(&mut app, 1, &[KeyJ]);
        if hero(&app).combat.hang > 0 {
            break;
        }
    }
    assert_eq!(hero(&app).combat.hang, HANG);
    advance(&mut app, 3, &[KeyD]);
    assert_eq!(mobs(&app)[0].hang, HANG);
    assert_eq!(mobs(&app)[1].hang, HANG - 1);
    assert_eq!(hero(&app).combat.hang, HANG - 1);
    assert_eq!(hero(&app).combat.stop, 0);
}

#[test]
fn full_chain_then_wave() {
    let mut app = world();
    guards(&mut app, &[(1.55, 0.3), (-2.6, 0.)]);
    for _ in 0..110 {
        advance(&mut app, 1, &[KeyJ]);
        if hero(&app).combat.chain == 6 {
            break;
        }
    }
    assert_eq!(hero(&app).combat.chain, 6);
    assert_eq!(hero(&app).combat.swing.as_ref().unwrap().kind, Strike::Air3);
    assert!(hero(&app).combat.hang > 0 && mobs(&app)[0].hang > 0);
    assert!(!hero(&app).grounded && hero(&app).jumps() == 2);
    advance(&mut app, 1, &[KeyK, KeyJ]);
    for _ in 0..40 {
        advance(&mut app, 1, &[]);
        if hero(&app).combat.wave.is_some() {
            break;
        }
    }
    assert!(hero(&app).grounded && hero(&app).combat.wave.is_some());
    assert_eq!(mobs(&app)[0].hp, 0);
    assert_eq!(mobs(&app)[1].hp, 60);
    assert!(mobs(&app)[1].vel.y > 0. && mobs(&app)[1].vel.x < 0.);
    advance(&mut app, 26, &[]);
    assert_eq!(mobs(&app)[1].hp, 60);
}

#[test]
fn hold_direction_through_launch_and_three_air_cuts() {
    for d in [1.3, 2.1, 2.6] {
        let mut app = world();
        guards(&mut app, &[(d, 0.)]);
        for _ in 0..94 {
            advance(&mut app, 1, &[KeyD, KeyJ]);
            if hero(&app).combat.chain == 6 {
                break;
            }
        }
        assert_eq!(
            hero(&app).combat.chain,
            6,
            "{d}: {:?} vs {:?}",
            feet(&app),
            mobs(&app)[0].pos
        );
        assert!(feet(&app).x < mobs(&app)[0].pos.x);
    }
}

#[test]
fn delayed_keypresses_chain_and_whiff_does_not_launch() {
    let mut app = world();
    for i in 0..50 {
        let keys: &[KeyCode] = if [0, 8, 22].contains(&i) {
            &[KeyJ]
        } else {
            &[]
        };
        advance(&mut app, 1, keys);
        assert!(hero(&app).grounded);
        if i == 33 {
            assert_eq!(
                hero(&app).combat.swing.as_ref().unwrap().kind,
                Strike::Rising
            );
        }
    }
    guards(&mut app, &[(1.53, 0.)]);
    advance(&mut app, 8, &[]);
    for i in 0..90 {
        let keys: &[KeyCode] = if [0, 11, 25, 41, 53, 67].contains(&i) {
            &[KeyJ]
        } else {
            &[]
        };
        advance(&mut app, 1, keys);
    }
    assert_eq!(mobs(&app)[0].hp, 18);
}

#[test]
fn heavy_combo_and_dash_cancel_after_active_frames() {
    let mut app = world();
    guards(&mut app, &[(2., 0.)]);
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, 10, &[]);
    advance(&mut app, 1, &[KeyK]);
    advance(&mut app, 6, &[]);
    assert_eq!(
        hero(&app).combat.swing.as_ref().unwrap().kind,
        Strike::Heavy
    );
    advance(&mut app, 1, &[KeyL]);
    advance(&mut app, 34, &[]);
    assert_eq!(hero(&app).combat.swing.as_ref().unwrap().kind, Strike::Dash);
    assert_eq!(mobs(&app)[0].hp, 42);
    advance(&mut app, 5, &[]);
    assert!(feet(&app).x > 1.);
    advance(&mut app, 32, &[]);
    advance(&mut app, 1, &[KeyL, KeyJ]);
    assert_eq!(
        hero(&app).combat.swing.as_ref().unwrap().kind,
        Strike::Light
    );
    advance(&mut app, 87, &[]);
    advance(&mut app, 1, &[KeyL]);
    assert_eq!(hero(&app).combat.swing.as_ref().unwrap().kind, Strike::Dash);
}

#[test]
fn hostile_guard_commits_to_a_dodgeable_attack() {
    for dodge in [false, true] {
        let mut app = world();
        arena_mut(&mut app).mobs = vec![Demon::new(3.8, 0., 96, 0)];
        for _ in 0..100 {
            advance(&mut app, 1, &[]);
            if mobs(&app)[0].windup > 0 {
                break;
            }
        }
        assert_eq!(mobs(&app)[0].windup, 34);
        let facing = mobs(&app)[0].face;
        let input: &[KeyCode] = if dodge { &[KeyS] } else { &[] };
        advance(&mut app, 34, input);
        assert_eq!(facing, mobs(&app)[0].face);
        assert_eq!(hero(&app).combat.life, if dodge { 100 } else { 90 });
    }
}

#[test]
fn defeat_and_restart() {
    let mut app = world();
    *arena_mut(&mut app) = Arena::battle();
    let local = local_entity(&app);
    app.world_mut().get_mut::<Hero>(local).unwrap().combat.life = 1;
    advance(&mut app, 110, &[]);
    assert_eq!(hero(&app).combat.life, 0);
    advance(&mut app, 10, &[KeyJ]);
    assert!(hero(&app).combat.swing.is_none());
    restart(&mut app);
    assert_eq!(hero(&app).combat.life, 100);
    assert_eq!(mobs(&app).len(), 4);
    assert_eq!(hero(&app).combat.chain, 0);
}

#[test]
fn eight_way_wasd_attacks_use_the_last_direction() {
    let mut app = world();
    for (keys, x, z) in [
        (&[KeyW][..], 0., -1.),
        (&[KeyA], -1., 0.),
        (&[KeyS], 0., 1.),
        (&[KeyD], 1., 0.),
        (&[KeyW, KeyA], -1., -1.),
        (&[KeyW, KeyD], 1., -1.),
        (&[KeyS, KeyA], -1., 1.),
        (&[KeyS, KeyD], 1., 1.),
    ] {
        restart(&mut app);
        let dir = Vec2::new(x, z).normalize();
        let p = dir * 1.7;
        guards(&mut app, &[(p.x, p.y), (-p.x, -p.y)]);
        advance(&mut app, 2, keys);
        advance(&mut app, 1, &[KeyJ]);
        advance(&mut app, 10, &[]);
        assert!(hero(&app).combat.face.abs_diff_eq(dir, 0.001));
        assert_eq!((mobs(&app)[0].hp, mobs(&app)[1].hp), (86, 96));
    }
}

#[test]
fn jump_dodges_an_incoming_guard_and_plunge_beats_buffered_slashes() {
    let mut app = world();
    arena_mut(&mut app).mobs = vec![Demon::new(1.3, 0., 96, 0)];
    advance(&mut app, 16, &[]);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 18, &[]);
    assert!(mobs(&app)[0].slash > 0);
    assert_eq!(hero(&app).combat.life, 100);
    for keys in [&[KeyJ][..], &[], &[KeyJ], &[], &[KeyK]] {
        advance(&mut app, 1, keys);
    }
    assert!(hero(&app).combat.diving());
    advance(&mut app, 1, &[Space, KeyL]);
    assert!(hero(&app).combat.diving() && hero(&app).jumps() == 2);
    for _ in 0..30 {
        if hero(&app).grounded {
            break;
        }
        assert_eq!(mobs(&app)[0].hp, 96);
        advance(&mut app, 1, &[]);
    }
    assert_eq!(mobs(&app)[0].hp, 60);
}

#[test]
fn pursuing_guard_can_vault_onto_high_terrace() {
    let mut app = world();
    advance(&mut app, 60, &[KeyD]);
    advance(&mut app, 1, &[KeyW, Space]);
    advance(&mut app, 17, &[KeyW]);
    advance(&mut app, 1, &[KeyW, Space]);
    advance(&mut app, 32, &[KeyW]);
    advance(&mut app, 12, &[]);
    assert!(feet(&app).y > 2.1);
    arena_mut(&mut app).mobs = vec![Demon::new(5.4, 1., 96, 0)];
    for _ in 0..240 {
        advance(&mut app, 1, &[]);
        if hero(&app).combat.life < 100 {
            break;
        }
    }
    assert!(mobs(&app)[0].pos.y > 2.1, "{:?}", mobs(&app)[0].pos);
    assert_eq!(hero(&app).combat.life, 90);
}

fn town_pos(app: &App) -> Vec2 {
    town::Visit::local(hero(app))
}
fn stand(app: &mut App, p: Vec2) {
    let local = local_entity(app);
    app.world_mut()
        .get_mut::<Hero>(local)
        .unwrap()
        .reset_to(Hero::in_town(p));
    advance(app, 3, &[]);
    assert!(
        hero(app).grounded && town_pos(app).distance(p) < 0.02,
        "{p:?}"
    );
}

#[test]
fn inn_to_plaza_and_court_on_foot() {
    let mut app = game(true);
    assert!(town_pos(&app).distance(town::SPAWN) < 0.02);
    assert_eq!(hero(&app).combat.face, Vec2::NEG_Y);
    assert_eq!(arena_for(&app, local_entity(&app)).remaining(), 0);
    advance(&mut app, 560, &[KeyW]);
    assert!(
        (3.55..3.72).contains(&town_pos(&app).y),
        "{:?}",
        town_pos(&app)
    );
    advance(&mut app, 83, &[KeyA]);
    advance(&mut app, 274, &[KeyW]);
    advance(&mut app, 432, &[KeyA]);
    advance(&mut app, 55, &[KeyW]);
    advance(&mut app, 8, &[]);
    assert!(
        town::Visit::entrance(town_pos(&app)),
        "{:?}",
        town_pos(&app)
    );
    for (key, n) in [(KeyE, 4), (KeyF, 0), (KeyE, 4)] {
        advance(&mut app, 1, &[key]);
        assert!(!visit(&app).in_town());
        assert!(feet(&app).length() < 0.05);
        assert_eq!(arena_for(&app, local_entity(&app)).remaining(), n);
        advance(&mut app, 12, &[KeyJ]);
        advance(&mut app, 1, &[Tab]);
        assert!(visit(&app).in_town());
        assert!(town_pos(&app).distance(town::COURT) < 0.02);
        assert!(hero(&app).combat.swing.is_none());
        assert_eq!(arena_for(&app, local_entity(&app)).remaining(), 0);
        advance(&mut app, 4, &[]);
    }
    advance(&mut app, 1, &[KeyR]);
    advance(&mut app, 299, &[]);
    assert!(town_pos(&app).distance(town::SPAWN) < 0.02);
}

#[test]
fn three_bridges_banks_wharf_and_walls() {
    let mut app = game(true);
    for z in [-21., 0., 24.] {
        stand(&mut app, vec2(18., z));
        advance(&mut app, 246, &[KeyD]);
        assert!(
            town_pos(&app).x > 38. && hero(&app).grounded,
            "bridge {z} {:?}",
            town_pos(&app)
        );
    }
    for z in [-29., -10., 10., 30.] {
        stand(&mut app, vec2(18., z));
        advance(&mut app, 15, &[KeyD, Space]);
        advance(&mut app, 2, &[KeyD]);
        advance(&mut app, 70, &[KeyD, Space]);
        assert!((21.6..22.).contains(&town_pos(&app).x));
    }
    for (x, end) in [(48., 49.), (60., 51.), (72., 48.), (54., 43.)] {
        stand(&mut app, vec2(x, 40.));
        advance(&mut app, 160, &[KeyS]);
        assert!((town_pos(&app).y - end + 0.32).abs() < 0.025);
    }
    stand(&mut app, vec2(0., -49.));
    advance(&mut app, 120, &[KeyW]);
    assert!((-55.1..-54.7).contains(&town_pos(&app).y));
}

#[test]
fn town_map_pauses_and_restores_focus() {
    let mut app = game(true);
    let start = camera(&mut app);
    advance(&mut app, 1, &[KeyM]);
    advance(&mut app, 19, &[KeyW, KeyJ, Space]);
    assert!(visit(&app).map);
    assert!(town_pos(&app).distance(town::SPAWN) < 0.01);
    assert!(camera(&mut app).y > 130.);
    advance(&mut app, 1, &[Escape]);
    assert!(!visit(&app).map);
    assert!(camera(&mut app).abs_diff_eq(start, 0.01));
    advance(&mut app, 2, &[KeyE]);
    assert!(visit(&app).reading);
    advance(&mut app, 1, &[KeyW]);
    assert!(!visit(&app).reading);
    advance(&mut app, 10, &[Space]);
    advance(&mut app, 7, &[]);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 16, &[]);
    assert!(feet(&app).y > 2.4);
}

#[test]
fn running_animation_tracks_rendered_distance_between_ticks() {
    let mut app = game(true);
    advance(&mut app, 35, &[KeyW]);
    let start = hero(&app).stride_at(1.);
    advance(&mut app, 1, &[KeyW]);
    let h = hero(&app);
    assert!(h.running());
    for alpha in [0., 0.25, 0.5, 0.75, 1.] {
        let moved = h.feet(alpha).xz().distance(h.feet(0.).xz());
        assert!((h.stride_at(alpha) - start - moved).abs() < 0.00001);
    }
}

#[test]
fn custom_keys_drive_movement_jump_and_all_three_attacks() {
    use crate::{combat::Strike, settings::Settings};
    for (button, expected) in [
        (KeyA, Strike::Light),
        (KeyS, Strike::Heavy),
        (KeyD, Strike::Dash),
    ] {
        let mut app = world();
        app.world_mut().resource_mut::<Settings>().keys =
            [KeyJ, KeyK, KeyL, Space, KeyW, KeyA, KeyS, KeyD];
        let start = feet(&app);
        advance(&mut app, 12, &[KeyJ, Space]);
        let end = feet(&app);
        assert!(end.x > start.x + 0.3 && end.z < start.z - 0.3);
        assert!(hero(&app).grounded && hero(&app).combat.swing.is_none());
        advance(&mut app, 1, &[button]);
        assert_eq!(hero(&app).combat.swing.as_ref().unwrap().kind, expected);
    }
    let mut app = world();
    app.world_mut().resource_mut::<Settings>().keys.swap(0, 4);
    for remaining in [2, 1, 0] {
        advance(&mut app, 3, &[KeyW]);
        assert!(!hero(&app).grounded);
        assert_eq!(hero(&app).jumps(), remaining);
        advance(&mut app, 1, &[]);
    }
}

#[test]
fn town_gates_enter_real_fields_collect_and_recall_without_resetting_spawns() {
    use crate::{
        inventory::Bag,
        progression::Progress,
        scene::{Region, Scene},
    };
    let mut app = game(true);
    let actor = local_entity(&app);
    for r in [Region::Pine, Region::Reed, Region::Chama] {
        stand(&mut app, r.gate());
        advance(&mut app, 1, &[KeyE]);
        assert_eq!(visit(&app).scene, Scene::Field(r));
        assert!((feet(&app) - r.origin()).xz().distance(r.entry()) < 0.1);
        advance(&mut app, 1, &[]);
        advance(&mut app, 1, &[KeyE]);
        assert!(visit(&app).in_town());
        assert!(town_pos(&app).distance(r.gate()) < 0.15);
        advance(&mut app, 1, &[]);
    }
    stand(&mut app, Region::Chama.gate());
    advance(&mut app, 1, &[KeyE]);
    assert_eq!(mobs(&app).len(), 289);
    let target = mobs(&app)[0].pos;
    let id = mobs(&app)[0].id();
    // Position at the first cart. Run the actual 60 Hz controller against Avian's floor.
    app.world_mut()
        .get_mut::<Hero>(actor)
        .unwrap()
        .reset_to(Hero::field(
            Region::Chama,
            (target - Region::Chama.origin()).xz() - Vec2::Y * 1.,
        ));
    for _ in 0..300 {
        advance(&mut app, 1, &[KeyJ]);
        if mobs(&app)[0].hp == 0 {
            break;
        }
    }
    advance(&mut app, 8, &[]);
    assert!(app.world().get::<Progress>(actor).unwrap().xp >= 10);
    assert!(app.world().get::<Bag>(actor).unwrap().gold >= 2);
    app.world_mut()
        .get_mut::<Hero>(actor)
        .unwrap()
        .reset_to(Hero::field(Region::Chama, Region::Chama.entry()));
    advance(&mut app, 1, &[KeyR]);
    advance(&mut app, 298, &[]);
    assert_eq!(visit(&app).scene, Scene::Field(Region::Chama));
    advance(&mut app, 1, &[]);
    assert!(town_pos(&app).distance(town::SPAWN) < 0.05);
    let arena = app
        .world()
        .resource::<crate::scene::Arenas>()
        .get(Scene::Field(Region::Chama));
    assert_eq!((arena.mobs[0].id(), arena.mobs[0].hp), (id, 0));
    advance(&mut app, 930, &[]);
    let arena = app
        .world()
        .resource::<crate::scene::Arenas>()
        .get(Scene::Field(Region::Chama));
    assert_ne!(arena.mobs[0].id(), id);
}

#[test]
fn active_cast_freezes_in_map_and_an_attack_cancels_and_executes() {
    let mut app = game(true);
    stand(&mut app, town::COURT);
    advance(&mut app, 1, &[KeyR]);
    advance(&mut app, 1, &[KeyM]);
    advance(&mut app, 30, &[]);
    assert_eq!(hero(&app).recall.ticks, 2);
    advance(&mut app, 1, &[Escape]);
    advance(&mut app, 1, &[KeyJ]);
    assert_eq!(hero(&app).recall.ticks, 0);
    assert!(hero(&app).combat.swing.is_some());
}

#[test]
fn whiffed_light_slash_chains_into_heavy_cleave_and_walls_block_melee_and_high_ledge_plunge() {
    use avian3d::prelude::{Collider, RigidBody};
    let mut app = world();
    let scene = visit(&app).scene;
    // 1. Whiffed J away from all guards still chains cleanly into K Heavy without dropping input.
    {
        let mut arena = app.world_mut().resource_mut::<crate::scene::Arenas>();
        arena.get_mut(scene).mobs.clear();
    }
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, 4, &[]);
    advance(&mut app, 1, &[KeyK]);
    advance(&mut app, 10, &[]);
    assert_eq!(
        hero(&app).combat.swing.as_ref().unwrap().kind,
        Strike::Heavy
    );
    advance(&mut app, 40, &[]);

    // 2. A solid static wall between hero (0,0) and mob (1.6, 0) blocks melee slash.
    let wall = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Collider::cuboid(0.18, 3.0, 4.0),
            Transform::from_xyz(0.85, 1.5, 0.0),
        ))
        .id();
    app.world_mut().spawn((
        RigidBody::Static,
        Collider::cuboid(1.2, 1.8, 1.2),
        Transform::from_xyz(1.8, 0.9, 1.8),
    ));
    // Also place a grounded mob on the 1.8m high ledge within horizontal plunge radius.
    {
        let mut high = Demon::new(1.8, 1.8, 100, 240);
        high.pos.y = 1.803;
        high.previous.y = 1.803;
        let behind_wall = Demon::new(1.6, 0.0, 100, 240);
        let mut arenas = app.world_mut().resource_mut::<crate::scene::Arenas>();
        arenas.get_mut(scene).mobs = vec![behind_wall, high];
    }
    advance(&mut app, 1, &[KeyD]);
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, 14, &[]);
    assert_eq!(mobs(&app)[0].hp, 100, "melee hit penetrated solid wall");

    // 3. Plunge shockwave on the ground floor must not hit the grounded mob perched 1.8m above.
    app.world_mut().despawn(wall);
    advance(&mut app, 20, &[]);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 6, &[]);
    advance(&mut app, 1, &[KeyK]);
    advance(&mut app, 24, &[]);
    assert!(hero(&app).grounded);
    assert!(
        mobs(&app)[0].hp < 100,
        "ground mob without wall should be hit"
    );
    assert_eq!(
        mobs(&app)[1].hp,
        100,
        "plunge shockwave should not hit grounded mob on 1.8m ledge"
    );
}

mod endurance;
