use super::*;
use crate::{
    character::{Character, CharacterId, InnId, WeaponId},
    input::{Actions, InputQueue, PlayerCommand, SlotInput},
};

fn render_at(app: &mut App, hz: usize) {
    // Round up so a group of render frames never falls just short of a fixed tick.
    let tick = app.world().resource::<Time<Fixed>>().timestep();
    let nanos = (tick.as_nanos() * 60).div_ceil(hz as u128);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(
        nanos as u64,
    )));
}

#[test]
fn a_single_frame_tap_survives_zero_ticks_and_is_not_repeated_on_catch_up() {
    for hz in [30, 60, 90, 120] {
        let mut app = world();
        render_at(&mut app, hz);
        advance(&mut app, 1, &[Space, KeyJ]);
        advance(&mut app, hz / 5 - 1, &[]);
        let h = hero(&app);
        assert_eq!(h.jumps(), 2, "{hz} Hz");
        let swing = h.combat.swing.as_ref().unwrap();
        assert_eq!((swing.kind, swing.t), (Strike::Air1, 12), "{hz} Hz");
    }
}

#[test]
fn a_single_frame_flip_tap_moves_the_same_distance_across_render_rates() {
    let mut reference = None;
    let mut coast_reference = None;
    for hz in [60, 30, 90, 120] {
        let mut app = world();
        double_jump(&mut app);
        render_at(&mut app, hz);
        let start = feet(&app);
        advance(&mut app, 1, &[Space, KeyW]);
        advance(&mut app, 2 * hz / 5 - 1, &[]);
        let delta = feet(&app) - start;
        assert_eq!(hero(&app).jumps(), 0);
        assert!(
            delta.xz().abs_diff_eq(Vec2::NEG_Y * 3., 0.01),
            "{hz} Hz {delta:?}"
        );
        assert!(
            delta.abs_diff_eq(*reference.get_or_insert(delta), 0.001),
            "{hz} Hz"
        );
        advance(&mut app, hz / 10, &[]);
        let coast = (feet(&app) - start - delta).xz();
        assert!(coast.y < 0.);
        assert!(
            coast.abs_diff_eq(*coast_reference.get_or_insert(coast), 0.001),
            "{hz} Hz {coast:?}"
        );
    }
}

#[test]
fn focus_loss_freezes_an_airborne_flip_and_resume_finishes_it() {
    let mut app = world();
    let window = app.world_mut().spawn(Window::default()).id();
    double_jump(&mut app);
    let start = feet(&app);
    advance(&mut app, 6, &[Space, KeyD]);
    let paused = feet(&app);
    assert!(paused.x > start.x);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    advance(&mut app, 30, &[KeyA]);
    assert_eq!(feet(&app), paused);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    advance(&mut app, 18, &[]);
    assert!((feet(&app) - start).xz().abs_diff_eq(Vec2::X * 3., 0.01));
    assert_eq!(hero(&app).jumps(), 0);
}

#[test]
fn held_movement_and_chain_advance_at_the_same_rate_across_render_rates() {
    let mut reference = None;
    for hz in [60, 30, 90, 120] {
        let mut app = world();
        render_at(&mut app, hz);
        advance(&mut app, 3 * hz / 10, &[KeyD, KeyJ]);
        let swing = hero(&app).combat.swing.as_ref().unwrap();
        assert_eq!((swing.kind, swing.t), (Strike::Return, 6), "{hz} Hz");
        let pos = feet(&app);
        assert!(pos.x > 0.9, "{hz} Hz: {pos:?}");
        assert!(
            pos.abs_diff_eq(*reference.get_or_insert(pos), 0.001),
            "{hz} Hz"
        );
    }
}

#[test]
fn map_and_focus_loss_clear_pending_input_before_the_next_tick() {
    for map in [true, false] {
        let mut app = game(true);
        let window = app.world_mut().spawn(Window::default()).id();
        render_at(&mut app, 120);
        let start = feet(&app);
        let tick = hero(&app).combat.tick;
        // This press precedes the pause, but no simulation step has consumed it.
        advance(&mut app, 1, &[KeyJ, Space]);
        assert_eq!(hero(&app).combat.tick, tick);
        if map {
            advance(&mut app, 1, &[KeyM]);
            assert!(visit(&app).map);
        } else {
            app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
            advance(&mut app, 1, &[]);
        }
        advance(&mut app, 6, &[KeyD, KeyK]);
        assert_eq!(hero(&app).combat.tick, tick);
        if map {
            advance(&mut app, 1, &[Escape]);
        } else {
            app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        }
        advance(&mut app, 6, &[]);
        let h = hero(&app);
        assert!(h.combat.tick > tick);
        assert!(h.grounded && h.combat.swing.is_none());
        assert!(feet(&app).abs_diff_eq(start, 0.001));
    }
}

#[test]
fn court_entry_and_exit_are_resolved_in_order_within_one_tick() {
    let mut app = game(true);
    stand(&mut app, town::COURT);
    // Step off the exact return point so dropping both commands would also fail.
    advance(&mut app, 3, &[KeyD]);
    assert!(town_pos(&app).distance(town::COURT) > 0.02);
    render_at(&mut app, 120);
    let tick = hero(&app).combat.tick;
    advance(&mut app, 1, &[KeyE]);
    assert_eq!(hero(&app).combat.tick, tick);
    advance(&mut app, 1, &[Tab]);
    assert_eq!(hero(&app).combat.tick, tick + 1);
    assert!(visit(&app).in_town());
    assert!(town_pos(&app).distance(town::COURT) < 0.02);
}

#[test]
fn only_a_new_command_for_the_right_character_spends_an_air_jump() {
    let mut app = world();
    let actor = CharacterId(2);
    let second = app
        .world_mut()
        .spawn(Character::swordsman(actor, "听澜", WeaponId(2)))
        .id();
    let jump = Actions {
        jump: true,
        ..default()
    };
    for (recipient, sequence, remaining) in [
        (actor, 2, 2),
        (actor, 2, 2),
        (actor, 1, 2),
        (CharacterId(3), 3, 2),
        (actor, 3, 1),
        (actor, 3, 1),
        (actor, 4, 0),
    ] {
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor: recipient,
                sequence,
                actions: jump,
            });
        app.update();
        assert_eq!(
            app.world().get::<Hero>(second).unwrap().jumps(),
            remaining,
            "{recipient:?} sequence {sequence}"
        );
        assert_eq!(hero(&app).jumps(), 3);
    }
}

fn hold_left_and_chain(app: &mut App, actor: CharacterId) {
    let held = SlotInput {
        pressed: true,
        held: true,
    };
    app.world_mut()
        .resource_mut::<InputQueue>()
        .submit(PlayerCommand {
            actor,
            sequence: 1,
            actions: Actions {
                direction: Vec2::NEG_X,
                slots: [held, default(), default()],
                ..default()
            },
        });
}

#[test]
fn focus_loss_releases_held_input_for_the_second_character_too() {
    let mut app = world();
    let window = app.world_mut().spawn(Window::default()).id();
    let actor = CharacterId(2);
    let second = app
        .world_mut()
        .spawn(Character::swordsman(actor, "听澜", WeaponId(2)))
        .id();
    hold_left_and_chain(&mut app, actor);
    advance(&mut app, 6, &[]);
    let h = app.world().get::<Hero>(second).unwrap();
    assert!(h.running());
    assert_eq!(h.combat.swing.as_ref().unwrap().kind, Strike::Light);
    let tick = h.combat.tick;
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    advance(&mut app, 4, &[]);
    let h = app.world().get::<Hero>(second).unwrap();
    assert_eq!(h.combat.tick, tick);
    assert_eq!(h.combat.swing.as_ref().unwrap().t, 6);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    // Let the original slash finish without sending any release command.
    advance(&mut app, Strike::Light.data().length.into(), &[]);
    let h = app.world().get::<Hero>(second).unwrap();
    assert!(!h.running());
    assert!(h.combat.swing.is_none());
}

#[test]
fn local_keyboard_and_queued_commands_control_independent_characters() {
    let mut app = world();
    let local = local_entity(&app);
    let actor = CharacterId(2);
    let second = app
        .world_mut()
        .spawn(Character::swordsman(actor, "听澜", WeaponId(22)))
        .id();
    app.world_mut().get_mut::<Character>(second).unwrap().inn = InnId(2);
    app.world_mut()
        .get_mut::<Hero>(second)
        .unwrap()
        .combat
        .hurt(13);
    hold_left_and_chain(&mut app, actor);
    // A single command holds the second character's chain across the first cancel window.
    advance(&mut app, 13, &[KeyD, KeyL]);
    let world = app.world();
    assert_eq!(
        world.get::<Character>(local).unwrap(),
        &Character::swordsman(CharacterId(1), "隼", WeaponId(1))
    );
    assert_eq!(
        world.get::<Character>(second).unwrap(),
        &Character {
            inn: InnId(2),
            ..Character::swordsman(actor, "听澜", WeaponId(22))
        }
    );
    let a = hero(&app);
    let b = world.get::<Hero>(second).unwrap();
    assert!(a.feet(1.).x > 1. && b.feet(1.).x < -0.6);
    assert_eq!(a.combat.swing.as_ref().unwrap().kind, Strike::Dash);
    assert_eq!(b.combat.swing.as_ref().unwrap().kind, Strike::Return);
    assert_eq!((a.combat.life, b.combat.life), (100, 87));
    assert_eq!((a.combat.cooldown[2], b.combat.cooldown[2]), (18, 0));
}

#[test]
fn archer_map_toggle_does_not_swallow_close_or_resume_a_held_draw() {
    use crate::{character::School, progression::Progress};
    let mut app = game(true);
    let id = local_entity(&app);
    app.world_mut().entity_mut(id).insert((
        Character::new(School::Archer, CharacterId(1), "逐月", WeaponId(1)),
        Progress {
            school: School::Archer,
            ..default()
        },
    ));
    advance(&mut app, 8, &[KeyK]);
    assert!(hero(&app).combat.busy());
    advance(&mut app, 1, &[KeyM, KeyK]);
    assert!(visit(&app).map);
    advance(&mut app, 3, &[KeyK]);
    advance(&mut app, 1, &[KeyM, KeyK]);
    assert!(!visit(&app).map);
    advance(&mut app, 64, &[KeyK]);
    advance(&mut app, 32, &[]);
    let bow = hero(&app).combat.bow.as_ref().unwrap();
    assert!(bow.draw.is_none() && bow.last_shot == 0);
    advance(&mut app, 1, &[KeyM]);
    advance(&mut app, 4, &[]);
    advance(&mut app, 1, &[KeyM]);
    assert!(!visit(&app).map);
    advance(&mut app, 5, &[KeyK]);
    assert!(hero(&app).combat.busy());
}

#[test]
fn closing_map_or_panel_with_held_keys_unpauses_immediately_and_resumes_movement() {
    let mut app = game(true);
    let start = feet(&app);
    advance(&mut app, 1, &[KeyM, KeyD, KeyJ]);
    assert!(visit(&app).map);
    let paused_tick = hero(&app).combat.tick;
    advance(&mut app, 4, &[KeyD, KeyJ]);
    assert_eq!(hero(&app).combat.tick, paused_tick);
    // Close map while still holding D (move) and J (attack) and Tab (non-combat binding).
    advance(&mut app, 1, &[KeyM, KeyD, KeyJ, Tab]);
    assert!(!visit(&app).map);
    advance(&mut app, 10, &[KeyD, KeyJ, Tab]);
    let h = hero(&app);
    assert!(h.combat.tick > paused_tick);
    assert!(feet(&app).x > start.x + 0.3);
    assert!(h.combat.swing.is_none());
}

#[test]
fn downhill_ramp_stays_grounded_and_triggers_heavy_cleave_instead_of_plunge() {
    use avian3d::prelude::{Collider, RigidBody};
    let mut app = world();
    // Spawn a 15-degree ramp elevated cleanly above the arena floor, climb up, then run downhill.
    let angle = 15_f32.to_radians();
    app.world_mut().spawn((
        RigidBody::Static,
        Collider::cuboid(6.0, 0.4, 3.0),
        Transform::from_xyz(0.0, 2.2, 0.0).with_rotation(Quat::from_rotation_z(-angle)),
    ));
    let id = local_entity(&app);
    {
        let mut h = app.world_mut().get_mut::<Hero>(id).unwrap();
        let top = Hero::at(crate::scene::Scene::Court(1), vec2(-2.2, 0.0));
        h.reset_to(top);
        h.lift_to(3.4);
    }
    // Settle onto the upper part of the 15-degree ramp.
    for _ in 0..35 {
        advance(&mut app, 1, &[]);
        if hero(&app).grounded {
            break;
        }
    }
    assert!(
        hero(&app).grounded && feet(&app).y > 2.6,
        "{:?}",
        feet(&app)
    );
    let start_y = feet(&app).y;
    for step in 0..18 {
        advance(&mut app, 1, &[KeyD]);
        assert!(
            hero(&app).grounded,
            "lost ground running downhill at step {step}: {:?}",
            feet(&app)
        );
    }
    assert!(feet(&app).y < start_y - 0.2, "{:?}", feet(&app));
    advance(&mut app, 1, &[KeyD, KeyK]);
    assert_eq!(
        hero(&app).combat.swing.as_ref().unwrap().kind,
        Strike::Heavy
    );
}

#[test]
fn single_frame_opposite_direction_tap_completes_model_yaw_rotation() {
    let mut app = world();
    advance(&mut app, 4, &[KeyD]);
    assert!((hero(&app).yaw - 0.0).abs() < 0.05);
    // Tap A for just 1 frame (not long enough to finish 180 deg turn in 1 tick).
    advance(&mut app, 1, &[KeyA]);
    assert_eq!(hero(&app).combat.face, Vec2::NEG_X);
    advance(&mut app, 12, &[]);
    let diff = (hero(&app).yaw - std::f32::consts::PI).sin().abs();
    assert!(diff < 0.02, "yaw stopped mid-turn: {}", hero(&app).yaw);
}

#[test]
fn falling_out_of_bounds_recovers_to_last_safe_ground_instead_of_region_entry() {
    let mut app = game(true);
    let safe_spot = vec2(8.0, -6.0);
    stand(&mut app, safe_spot);
    advance(&mut app, 3, &[]);
    assert!(hero(&app).grounded);
    let id = local_entity(&app);
    // Teleport hero off the world below y = -5 without clearing safe_ground.
    app.world_mut().get_mut::<Hero>(id).unwrap().lift_to(-12.0);
    advance(&mut app, 2, &[]);
    assert!(
        town_pos(&app).distance(safe_spot) < 0.2 && hero(&app).grounded,
        "expected safe_spot {safe_spot:?}, got {:?}",
        town_pos(&app)
    );
}
