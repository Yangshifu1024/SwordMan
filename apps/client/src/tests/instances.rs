use super::*;
use crate::character::{Character, CharacterId, WeaponId};

fn shared_court() -> (App, Entity) {
    let mut app = world();
    let second = app
        .world_mut()
        .spawn(Character::swordsman(CharacterId(2), "听澜", WeaponId(2)))
        .id();
    arena_mut(&mut app).mobs = vec![Demon::new(1.3, 0., 96, 0)];
    (app, second)
}

#[test]
fn shared_guard_advances_once_per_tick_and_keeps_its_target_during_hit_stop() {
    let (mut app, second) = shared_court();
    advance(&mut app, 1, &[]);
    assert_eq!(mobs(&app)[0].windup, 34);
    let local = local_entity(&app);
    let tick = hero(&app).combat.tick;
    app.world_mut().get_mut::<Hero>(local).unwrap().combat.stop = 3;
    advance(&mut app, 3, &[]);
    assert_eq!(hero(&app).combat.tick, tick);
    assert_eq!(app.world().get::<Hero>(second).unwrap().combat.tick, 4);
    assert_eq!(mobs(&app)[0].windup, 31);
    advance(&mut app, 30, &[]);
    assert_eq!(mobs(&app)[0].windup, 1);
    advance(&mut app, 1, &[]);
    assert_eq!(hero(&app).combat.life, 90);
    assert_eq!(app.world().get::<Hero>(second).unwrap().combat.life, 100);
}

#[test]
fn restarting_or_reentering_the_court_keeps_the_other_players_fight_separate() {
    for key in [KeyR, Tab] {
        let (mut app, second) = shared_court();
        let original = mobs(&app)[0].id();
        if key == KeyR {
            restart(&mut app);
        } else {
            advance(&mut app, 1, &[key]);
        }
        let guard = &arena_for(&app, second).mobs[0];
        assert_eq!((guard.id(), guard.windup), (original, 34));
        if key == Tab {
            assert!(visit(&app).in_town());
            advance(&mut app, 1, &[KeyE]);
        }
        assert!(!visit(&app).in_town());
        assert_eq!(mobs(&app).len(), 4);
        let other = app.world().get::<Hero>(second).unwrap();
        assert!(feet(&app).abs_diff_eq(other.feet(1.), 0.01));

        // Both players and both targets overlap in world space.
        guards(&mut app, &[(1.3, 0.)]);
        advance(&mut app, 8, &[KeyJ]);
        assert_eq!(mobs(&app)[0].hp, 86);
        let guard = &arena_for(&app, second).mobs[0];
        assert_eq!((guard.id(), guard.hp), (original, 96));
        let remaining = guard.windup;
        advance(&mut app, remaining as usize, &[]);
        assert_eq!(app.world().get::<Hero>(second).unwrap().combat.life, 90);
        assert_eq!(hero(&app).combat.life, 100);
    }
}

#[test]
fn simultaneous_swings_have_independent_history_without_a_local_client() {
    use crate::input::{Actions, InputQueue, PlayerCommand, SlotInput};

    let mut app = simulation();
    let players = [2, 1].map(|i| {
        app.world_mut()
            .spawn(Character::swordsman(CharacterId(i), "同名", WeaponId(i)))
            .id()
    });
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let first = SlotInput {
        pressed: true,
        held: false,
    };
    for actor in [CharacterId(2), CharacterId(1)] {
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor,
                sequence: 1,
                actions: Actions {
                    slots: [first, default(), default()],
                    ..default()
                },
            });
    }
    app.world_mut()
        .resource_mut::<Arenas>()
        .get_mut(default())
        .mobs
        .push(Demon::new(1.5, 0., 96, 240));
    for _ in 0..16 {
        app.update();
    }
    assert_eq!(arena_for(&app, players[0]).mobs[0].hp, 76);
    for player in players {
        assert_eq!(app.world().get::<Hero>(player).unwrap().combat.chain, 1);
    }
}

#[test]
fn travel_keeps_the_same_character_life_and_remaining_cooldown() {
    let mut app = game(true);
    stand(&mut app, town::COURT);
    let local = local_entity(&app);
    app.world_mut().get_mut::<Character>(local).unwrap().name = "听澜".into();
    app.world_mut()
        .get_mut::<Hero>(local)
        .unwrap()
        .combat
        .hurt(17);
    advance(&mut app, 1, &[KeyL]);
    for (key, cooldown) in [(KeyE, 29), (Tab, 28), (KeyR, 27)] {
        advance(&mut app, 1, &[key]);
        let c = &hero(&app).combat;
        assert_eq!((c.life, c.cooldown[2]), (83, cooldown));
        assert!(c.swing.is_none());
        assert_eq!(app.world().get::<Character>(local).unwrap().name, "听澜");
    }
    advance(&mut app, 299, &[]);
    assert!(town_pos(&app).distance(town::SPAWN) < 0.02);
}

#[test]
fn defeat_does_not_leave_the_player_stuck_when_exiting_to_town() {
    let mut app = game(true);
    stand(&mut app, town::COURT);
    advance(&mut app, 1, &[KeyE]);
    let local = local_entity(&app);
    app.world_mut()
        .get_mut::<Hero>(local)
        .unwrap()
        .combat
        .hurt(100);
    advance(&mut app, 1, &[Tab]);
    assert!(visit(&app).in_town() && hero(&app).combat.life > 0);
    advance(&mut app, 12, &[KeyD]);
    assert!(town_pos(&app).x > town::COURT.x + 0.5);
}

#[test]
fn a_new_player_can_restart_an_empty_court_after_its_last_visitor_left() {
    use crate::input::{Actions, InputQueue, PlayerCommand, Travel};
    let mut app = game(true);
    let actor = CharacterId(2);
    let other = app
        .world_mut()
        .spawn(Character::swordsman(actor, "听澜", WeaponId(2)))
        .id();
    app.world_mut()
        .resource_mut::<InputQueue>()
        .submit(PlayerCommand {
            actor,
            sequence: 1,
            actions: Actions {
                travel: Some(Travel::Restart),
                ..default()
            },
        });
    app.update();
    assert!(visit(&app).in_town());
    assert!(!app.world().get::<town::Visit>(other).unwrap().in_town());
    assert!(arena_for(&app, other).mobs.is_empty());
}

fn bow_world() -> App {
    use crate::{character::School, progression::Progress};
    let mut app = world();
    let e = local_entity(&app);
    let school = School::Archer;
    app.world_mut().entity_mut(e).insert((
        Character::new(school, CharacterId(1), "逐月", WeaponId(1)),
        Progress {
            school,
            ..default()
        },
        Hero::default(),
    ));
    arena_mut(&mut app).mobs = vec![Demon::new(5., 0., 100, 240)];
    app
}

#[test]
fn archer_local_travel_agrees_with_realm_and_walls_block() {
    use avian3d::prelude::{Collider, RigidBody};
    for blocked in [false, true] {
        let mut app = bow_world();
        if blocked {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(0.1, 3., 4.),
                Transform::from_xyz(2., 1., 0.),
            ));
        }
        let mut hit = None;
        for t in 0..24 {
            advance(&mut app, 1, if t == 0 { &[KeyJ] } else { &[] });
            if t == 5 {
                assert_eq!(arena_mut(&mut app).arrows.len(), 1);
            }
            if mobs(&app)[0].hp < 100 {
                hit.get_or_insert((t, mobs(&app)[0].hp));
            }
        }
        assert_eq!(hit, if blocked { None } else { Some((15, 85)) });
        assert!(arena_mut(&mut app).arrows.is_empty());
    }
}

#[test]
fn archer_overlap_priority_and_vacating_clear_old_flights() {
    let mut app = bow_world();
    let arena = arena_mut(&mut app);
    arena.mobs.push(Demon::new(5., 0., 100, 240));
    arena.mobs.reverse();
    advance(&mut app, 6, &[KeyJ]);
    let target = hero(&app).combat.bow.as_ref().unwrap().target;
    assert_eq!(target, Some(mobs(&app)[1].id()));
    advance(&mut app, 1, &[Tab]);
    assert!(visit(&app).in_town());
    advance(&mut app, 1, &[KeyE]);
    assert!(arena_mut(&mut app).arrows.is_empty());
}

#[test]
fn archer_release_curve_and_automatic_shot() {
    for (t, base) in [
        (0, 14.),
        (8, 14.),
        (22, 26.5),
        (35, 38.10714),
        (36, 39.),
        (60, 39.),
    ] {
        let mut app = bow_world();
        arena_mut(&mut app).mobs.clear();
        if t == 0 {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyK);
            keys.release(KeyK);
            app.update();
            advance(&mut app, 7, &[]);
        } else {
            advance(&mut app, t, &[KeyK]);
        }
        assert!(arena_mut(&mut app).arrows.is_empty());
        advance(&mut app, 1, if t == 60 { &[KeyK] } else { &[] });
        let a = &arena_mut(&mut app).arrows[0];
        assert!((a.base - base).abs() < 0.001, "release {t}");
        assert_eq!(a.draw.full, t >= 36);
        if t == 60 {
            let shot = a.start;
            advance(&mut app, 75, &[KeyK]);
            assert_eq!(hero(&app).combat.bow.as_ref().unwrap().last_shot, shot);
        }
    }
}
#[test]
fn archer_pierce_uses_contact_order_and_wall_priority() {
    use avian3d::prelude::{Collider, RigidBody};
    for wall in [false, true] {
        let mut app = bow_world();
        arena_mut(&mut app).mobs = (3..=6)
            .rev()
            .map(|x| Demon::new(x as f32, 0., 100, 240))
            .collect();
        if wall {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(0.1, 4., 3.),
                Transform::from_xyz(3.35, 1., 0.),
            ));
        }
        advance(&mut app, 36, &[KeyK]);
        advance(&mut app, 21, &[]);
        let lives = mobs(&app).iter().map(|m| m.hp).collect::<Vec<_>>();
        assert_eq!(
            lives,
            if wall {
                [100, 100, 100, 51]
            } else {
                [61, 61, 61, 51]
            }
        );
    }
}

#[test]
fn archer_volley_timing_and_air_limits() {
    let mut app = bow_world();
    arena_mut(&mut app).mobs.clear();
    let mut shots = vec![];
    for t in 0..50 {
        advance(&mut app, 1, &[KeyJ]);
        let c = &hero(&app).combat;
        if c.bow.as_ref().unwrap().last_shot == c.tick {
            shots.push(t);
        }
    }
    assert_eq!(shots, [5, 17, 29, 49]);
    let mut app = bow_world();
    arena_mut(&mut app).mobs.clear();
    let mut shots = 0;
    for t in 0..54 {
        advance(
            &mut app,
            1,
            if t == 0 || t == 23 {
                &[Space, KeyJ]
            } else {
                &[KeyJ]
            },
        );
        let c = &hero(&app).combat;
        if c.bow.as_ref().unwrap().last_shot == c.tick {
            shots += 1;
        }
    }
    assert_eq!(shots, 3);
}
#[test]
fn archer_retreat_cancels_draw_stops_at_walls_and_mobs() {
    use avian3d::prelude::{Collider, RigidBody};
    for mode in 0..3 {
        let mut app = bow_world();
        if mode == 1 {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(0.1, 4., 4.),
                Transform::from_xyz(-1.6, 1., 0.),
            ));
        }
        advance(&mut app, 20, &[KeyK]);
        if mode == 2 {
            // A flanker closes behind while the archer is already locked on mobs[0].
            arena_mut(&mut app)
                .mobs
                .push(Demon::new(-1.6, 0., 100, 240));
        }
        advance(&mut app, 1, &[KeyL]);
        advance(&mut app, 3, &[]);
        assert_eq!(arena_mut(&mut app).arrows.len(), 1);
        assert_eq!(arena_mut(&mut app).arrows[0].draw.kind.slot(), 2);
        advance(&mut app, 16, &[]);
        let x = hero(&app).feet(1.).x;
        if mode == 0 {
            assert!((x + 2.4).abs() < 0.02, "{x}");
        } else {
            assert!((-1.55..-0.5).contains(&x), "{mode} {x}");
        }
        assert_eq!(mobs(&app)[0].hp, 87);
        if mode == 2 {
            assert_eq!(mobs(&app)[1].hp, 93);
        }
    }
}

#[test]
fn archer_midair_retreat_and_flip_do_not_refresh_the_bow() {
    let mut app = bow_world();
    arena_mut(&mut app).mobs.clear();
    advance(&mut app, 1, &[Space, KeyL]);
    advance(&mut app, 20, &[]);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 11, &[]);
    assert!(!hero(&app).grounded);
    let last = hero(&app).combat.bow.as_ref().unwrap().last_shot;
    assert!(last > 0);
    advance(&mut app, 1, &[KeyL]);
    advance(&mut app, 5, &[]);
    assert_eq!(hero(&app).combat.bow.as_ref().unwrap().last_shot, last);
    advance(&mut app, 4, &[KeyK]);
    assert!(hero(&app).combat.busy());
    advance(&mut app, 1, &[KeyK, Space]);
    advance(&mut app, 12, &[]);
    assert!(!hero(&app).combat.busy());
    assert_eq!(hero(&app).combat.bow.as_ref().unwrap().last_shot, last);
}

#[test]
fn archer_stays_locked_while_strafing_and_holds_direction_when_cleared() {
    let mut app = bow_world();
    advance(&mut app, 3, &[KeyK]);
    let id = mobs(&app)[0].id();
    advance(&mut app, 10, &[KeyK, KeyS]);
    let bow = hero(&app).combat.bow.as_ref().unwrap();
    assert_eq!(bow.target, Some(id));
    // Replacing the lost primary with another mob in range retargets smoothly.
    arena_mut(&mut app).mobs = vec![Demon::new(4., 1., 100, 240)];
    let replacement = mobs(&app)[0].id();
    advance(&mut app, 2, &[KeyK, KeyS]);
    let b = hero(&app).combat.bow.as_ref().unwrap();
    assert_eq!(b.target, Some(replacement));
    let dir = b.direction;
    // When all mobs vanish mid-charge, hold the last aim direction without jerking.
    arena_mut(&mut app).mobs.clear();
    advance(&mut app, 4, &[KeyK, KeyS]);
    let b = hero(&app).combat.bow.as_ref().unwrap();
    assert_eq!(b.target, None);
    assert_eq!(b.direction, dir);
}

#[test]
fn archer_sweep_handles_93_mobs_and_never_credits_overkill() {
    let mut app = bow_world();
    arena_mut(&mut app).mobs = (0..93).map(|_| Demon::new(5., 0., 2, 240)).collect();
    advance(&mut app, 36, &[KeyK]);
    advance(&mut app, 8, &[]);
    assert_eq!(mobs(&app).iter().filter(|m| m.hp == 0).count(), 5);
    assert_eq!(hero(&app).combat.chain, 5);
    assert_eq!(hero(&app).combat.stop, 0);
    assert_eq!(hero(&app).combat.hang, 0);
}

#[test]
fn archer_kiting_360_multishot_and_tier_caps() {
    use crate::progression::Progress;
    // 1. Running west (-X) away from 6 surrounding mobs: J fires 360° at the 5 closest without turning back.
    let mut app = bow_world();
    arena_mut(&mut app).mobs = vec![
        Demon::new(3.0, 0.0, 100, 240), // behind (+X), closest -> primary 100% (15 dmg)
        Demon::new(3.5, 1.5, 100, 240), // behind-south -> secondary 55% (8 dmg)
        Demon::new(3.5, -1.5, 100, 240), // behind-north -> secondary 55% (8 dmg)
        Demon::new(0.0, 4.0, 100, 240), // side -> secondary 55% (8 dmg)
        Demon::new(0.0, -4.0, 100, 240), // side -> secondary 55% (8 dmg)
        Demon::new(6.8, 0.0, 100, 240), // 6th furthest -> untouched at Lv.1 (cap=5)
    ];
    advance(&mut app, 4, &[KeyA]); // face west away from pursuers
    advance(&mut app, 1, &[KeyA, KeyJ]);
    advance(&mut app, 25, &[KeyA]);
    let hps: Vec<i32> = mobs(&app).iter().map(|m| m.hp).collect();
    assert_eq!(hps, [85, 92, 92, 92, 92, 100]);

    // 2. Pressing L while fleeing west shoots the pursuer behind (+X) and retreats further west (-X).
    let mut app = bow_world();
    arena_mut(&mut app).mobs = vec![Demon::new(3.2, 0.0, 100, 240)];
    advance(&mut app, 4, &[KeyA]);
    let x_before = hero(&app).feet(1.).x;
    advance(&mut app, 1, &[KeyA, KeyL]);
    advance(&mut app, 18, &[]);
    assert!(hero(&app).feet(1.).x < x_before - 1.8);
    assert_eq!(mobs(&app)[0].hp, 87);

    // 3. Single target only fires 1 bolt (never stacks 5 bolts onto a single boss).
    let mut app = bow_world();
    advance(&mut app, 6, &[KeyJ]);
    assert_eq!(arena_mut(&mut app).arrows.len(), 1);
    assert_eq!(arena_mut(&mut app).arrows[0].bolts.len(), 1);

    // 4. Every 30-level tier increases multi-target cap from 5 to 11 across J, K, and L.
    for (tier, level) in [1u16, 30, 60, 90, 120, 150, 180].into_iter().enumerate() {
        let expected = 5 + tier;
        for (key, hold) in [(KeyJ, 1usize), (KeyK, 36), (KeyL, 1)] {
            let mut app = bow_world();
            let actor = local_entity(&app);
            app.world_mut().entity_mut(actor).insert(Progress {
                school: crate::character::School::Archer,
                level,
                ..default()
            });
            arena_mut(&mut app).mobs = (0..12)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 12.;
                    let r = 2.4 + (i as f32) * 0.06;
                    Demon::new(a.cos() * r, a.sin() * r, 5000, 240)
                })
                .collect();
            advance(&mut app, hold, &[key]);
            advance(&mut app, 28, &[]);
            let hit_count = mobs(&app).iter().filter(|m| m.hp < 5000).count();
            assert_eq!(hit_count, expected, "level {level} key {key:?}");
        }
    }
}

#[test]
fn archer_peak_all_three_forms_have_distinct_finite_release_meshes() {
    use crate::{
        outfit::{ArcherSlot, archer, archer_light},
        progression::Progress,
    };
    use bevy::mesh::VertexAttributeValues;
    let mut forms = std::collections::HashSet::new();
    for (key, windup) in [(KeyJ, 5), (KeyK, 38), (KeyL, 3)] {
        let mut app = bow_world();
        arena_mut(&mut app).mobs.clear();
        let actor = local_entity(&app);
        let p = Progress {
            school: crate::character::School::Archer,
            level: 200,
            enhancement: 100,
            ..default()
        };
        app.world_mut().entity_mut(actor).insert(p.clone());
        advance(&mut app, windup, &[key]);
        let draw = hero(&app).combat.bow.as_ref().unwrap().draw.unwrap();
        assert_eq!(draw.tier, 6);
        assert!(!draw.fired);
        assert_eq!(draw.full, key == KeyK);
        forms.insert(draw.kind.slot());
        for slot in [
            ArcherSlot::AHead,
            ArcherSlot::AChest,
            ArcherSlot::ABracer(-1),
            ArcherSlot::ABracer(1),
            ArcherSlot::AQuiver,
            ArcherSlot::ACoat(1),
            ArcherSlot::ACoat(-1),
            ArcherSlot::ABowRiser,
            ArcherSlot::ABowLimb(1),
            ArcherSlot::ABowLimb(-1),
            ArcherSlot::ATassel,
        ] {
            let mesh = archer::gear(slot, p.look(), slot == ArcherSlot::ATassel);
            assert!(mesh.count_vertices() > 0, "{slot:?}");
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            let Some(VertexAttributeValues::Float32x3(norms)) =
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
            else {
                panic!()
            };
            assert!(
                points
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() < 3.5)
            );
            assert!(norms.iter().all(|&n| Vec3::from_array(n).is_normalized()));
        }
        for mesh in archer_light::light(p.glow()) {
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            assert!(
                points
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() < 3.5)
            );
        }
        advance(&mut app, 7, &[]);
        assert_eq!(arena_mut(&mut app).arrows.len(), 1);
    }
    assert_eq!(forms.len(), 3);
}

fn rain_world(level: u16) -> App {
    use crate::{character::School, progression::Progress};
    let mut app = world();
    let e = local_entity(&app);
    let school = School::Umbrella;
    app.world_mut().entity_mut(e).insert((
        Character::new(school, CharacterId(1), "听雨", WeaponId(1)),
        Progress {
            school,
            level,
            ..default()
        },
        Hero::default(),
    ));
    arena_mut(&mut app).mobs.clear();
    app
}
#[test]
fn umbrella_flight_pulses_once_and_returns() {
    let mut app = rain_world(1);
    arena_mut(&mut app).mobs = vec![Demon::new(4.8, 0., 500, 240)];
    let mut hits = vec![];
    for t in 0..=106 {
        advance(&mut app, 1, if t % 2 == 0 { &[KeyK] } else { &[] });
        let c = &hero(&app).combat;
        let r = c.rain.as_ref().unwrap();
        if !c.damage_log.is_empty() {
            assert_eq!(c.damage_log.len(), 1);
            hits.push(t);
        }
        if (8..=104).contains(&t) {
            assert_eq!(r.flight.as_ref().unwrap().age, t);
        }
        if t == 30 {
            assert_eq!(c.cooldown[1], 0);
        }
        if t == 106 {
            assert!(r.flight.is_none());
            assert_eq!(c.cooldown[1], 30);
        }
    }
    assert_eq!(&hits[..4], &[22, 40, 58, 76]);
    assert_eq!(hits.len(), 5);
    assert!(hits[4] >= 94);
}
#[test]
fn umbrella_wall_blocks_pulses_and_recast_waits() {
    use avian3d::prelude::{Collider, RigidBody};
    let mut app = rain_world(1);
    app.world_mut().spawn((
        RigidBody::Static,
        Collider::cuboid(0.1, 4., 3.),
        Transform::from_xyz(2., 1., 0.),
    ));
    arena_mut(&mut app).mobs = vec![Demon::new(3., 0., 200, 240)];
    advance(&mut app, 23, &[KeyK]);
    let f = hero(&app)
        .combat
        .rain
        .as_ref()
        .unwrap()
        .flight
        .as_ref()
        .unwrap();
    assert!(f.pos.x < 1.71 && f.pos.x > 1.4);
    advance(&mut app, 78, &[]);
    let r = hero(&app).combat.rain.as_ref().unwrap();
    assert!(r.flight.is_none() && r.recast > 0);
    assert_eq!(mobs(&app)[0].hp, 200);
}
#[test]
fn umbrella_early_tap_is_not_buffered() {
    let mut app = rain_world(1);
    advance(&mut app, 13, &[KeyK]);
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, 9, &[]);
    let r = hero(&app).combat.rain.as_ref().unwrap();
    assert_eq!((r.action.unwrap().slot, r.action.unwrap().age), (1, 22));
}
#[test]
fn umbrella_buffer_extension_and_cleanup() {
    let mut app = rain_world(90);
    advance(&mut app, 14, &[KeyK]);
    advance(&mut app, 1, &[KeyJ]);
    advance(&mut app, 8, &[]);
    let r = hero(&app).combat.rain.as_ref().unwrap();
    assert_eq!((r.action.unwrap().slot, r.action.unwrap().age), (0, 0));
    assert!(!r.glide());
    advance(&mut app, 9, &[]);
    advance(&mut app, 4, &[KeyL]);
    let r = hero(&app).combat.rain.as_ref().unwrap();
    assert_eq!(r.flight.as_ref().unwrap().returning(), 112);
    restart(&mut app);
    assert!(
        hero(&app)
            .combat
            .rain
            .as_ref()
            .is_none_or(|r| r.flight.is_none())
    );
}
#[test]
fn umbrella_glide_requires_held_canopy() {
    let mut app = rain_world(1);
    advance(&mut app, 2, &[]);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 23, &[]);
    advance(&mut app, 15, &[KeyJ]);
    let h = hero(&app);
    assert!(h.combat.rain.as_ref().unwrap().glide());
    assert!(h.velocity.y >= -6.);
    advance(&mut app, 1, &[]);
    assert!(!hero(&app).combat.rain.as_ref().unwrap().glide());
}
#[test]
fn umbrella_slide_stops_without_carry_and_respects_wall() {
    use avian3d::prelude::{Collider, RigidBody};
    for wall in [false, true] {
        let mut app = rain_world(1);
        if wall {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(0.1, 4., 3.),
                Transform::from_xyz(1.5, 1., 0.),
            ));
        }
        advance(&mut app, 2, &[]);
        advance(&mut app, 24, &[KeyL]);
        let x = feet(&app).x;
        if wall {
            assert!((1.0..1.2).contains(&x), "{x}");
        } else {
            assert!((x - 2.5).abs() < 0.02, "{x}");
        }
    }
}
#[test]
fn umbrella_air_throw_removes_glide_and_death_removes_flight() {
    let mut app = rain_world(1);
    advance(&mut app, 3, &[]);
    advance(&mut app, 1, &[Space]);
    advance(&mut app, 9, &[KeyK]);
    let r = hero(&app).combat.rain.as_ref().unwrap();
    assert!(r.flight.is_some());
    advance(&mut app, 15, &[KeyJ]);
    assert!(!hero(&app).combat.rain.as_ref().unwrap().glide());
    let e = local_entity(&app);
    let mut h = app.world_mut().get_mut::<Hero>(e).unwrap();
    for _ in 0..10 {
        h.combat.hurt(10000);
    }
    assert_eq!(h.combat.life, 0);
    assert!(h.combat.rain.is_none());
}

#[test]
fn umbrella_return_follows_the_new_position_once() {
    for moving in [false, true] {
        let mut app = rain_world(1);
        advance(&mut app, 1, &[KeyK]);
        advance(&mut app, 48, &[]);
        advance(&mut app, 45, if moving { &[KeyS] } else { &[] });
        // At t=93 all pulses have finished. Only the diagonal return can hit this guard.
        arena_mut(&mut app).mobs = vec![Demon::new(2.4, 2., 500, 240)];
        let mut hits = 0;
        for _ in 0..24 {
            advance(&mut app, 1, &[]);
            hits += hero(&app).combat.damage_log.len();
        }
        assert_eq!(hits, usize::from(moving));
        assert!(hero(&app).combat.rain.as_ref().unwrap().flight.is_none());
    }
}

#[test]
fn umbrella_missed_pulses_and_return_do_not_make_up_damage() {
    let mut app = rain_world(1);
    advance(&mut app, 1, &[KeyK]);
    advance(&mut app, 38, &[]);
    arena_mut(&mut app).mobs = vec![Demon::new(4.8, 0., 500, 240)];
    let mut hits = vec![];
    for tick in 39..=106 {
        if tick == 50 || tick == 85 {
            arena_mut(&mut app).mobs[0].pos.z = 6.;
        } else if tick == 70 {
            arena_mut(&mut app).mobs[0].pos.z = 0.;
        }
        advance(&mut app, 1, &[]);
        if !hero(&app).combat.damage_log.is_empty() {
            hits.push(tick);
        }
    }
    assert_eq!(hits, [40, 76]);
}

#[test]
fn umbrella_boss_takes_damage_without_pull_slow_or_weaken() {
    let mut app = rain_world(180);
    let mut boss = Demon::new(4., 0., 100_000, 240);
    boss.kind = crate::wild::Kind::Arbiter;
    assert!(boss.elite());
    arena_mut(&mut app).mobs = vec![boss];
    advance(&mut app, 1, &[KeyK]);
    advance(&mut app, 76, &[]);
    let m = &mobs(&app)[0];
    assert!(m.hp < 100_000);
    assert_eq!((m.slow, m.weaken), (0, 0));
    assert!((m.pos.x - 4.).abs() < 0.05);
}

#[test]
fn umbrella_normal_recovery_grants_guard_but_timeout_does_not() {
    for timeout in [false, true] {
        let mut app = rain_world(180);
        advance(&mut app, 1, &[KeyK]);
        advance(&mut app, 93, &[]);
        if timeout {
            let e = local_entity(&app);
            let mut h = app.world_mut().get_mut::<Hero>(e).unwrap();
            let f = h.combat.rain.as_mut().unwrap().flight.as_mut().unwrap();
            f.pos.x = 60.;
            advance(&mut app, 89, &[]);
            assert!(hero(&app).combat.rain.as_ref().unwrap().flight.is_some());
            advance(&mut app, 1, &[]);
        } else {
            advance(&mut app, 12, &[]);
        }
        let r = hero(&app).combat.rain.as_ref().unwrap();
        assert!(r.flight.is_none());
        assert_eq!(r.guard, if timeout { 0 } else { 60 });
    }
}

#[test]
fn umbrella_slide_checks_angle_and_hover_end_on_the_trigger_tick() {
    for (angle, tick, extended) in [
        (44_f32, 31, true),
        (46., 31, false),
        (0., 93, true),
        (0., 94, false),
    ] {
        let mut app = rain_world(90);
        advance(&mut app, tick - 3, &[KeyK]);
        advance(&mut app, 3, &[KeyL]);
        let e = local_entity(&app);
        {
            let mut h = app.world_mut().get_mut::<Hero>(e).unwrap();
            let (z, x) = angle.to_radians().sin_cos();
            let r = h.combat.rain.as_mut().unwrap();
            let dir = r.action.unwrap().dir;
            // The sweep runs before the angle check on L step 3.
            let mut trigger = r.clone();
            trigger.action.as_mut().unwrap().age = 3;
            let offset = (dir * x + vec2(-dir.y, dir.x) * z) * 4. + trigger.slide().unwrap();
            let point = vec3(offset.x, 0.9, offset.y);
            r.flight.as_mut().unwrap().pos = point;
        }
        advance(&mut app, 1, &[]);
        let r = hero(&app).combat.rain.as_ref().unwrap();
        assert_eq!(
            r.flight.as_ref().unwrap().extended,
            extended,
            "{angle}° at {tick}"
        );
        assert_eq!(
            usize::from(r.recast) + tick,
            if extended { 124 } else { 106 }
        );
    }
}
