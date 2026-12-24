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
