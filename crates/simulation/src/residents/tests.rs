use super::*;

#[test]
fn selection_uses_facing_first_then_distance_and_stays_in_the_current_scene() {
    let mut hero = Hero::in_town(vec2(43.36, -3.78));
    let visit = Visit::start();
    hero.combat.face = Vec2::X;
    assert_eq!(nearby(&hero, &visit), Some(Npc::Herbalist));
    hero.combat.face = Vec2::NEG_X;
    assert_eq!(nearby(&hero, &visit), Some(Npc::Trader));
    hero.combat.face = Vec2::ZERO;
    assert_eq!(nearby(&hero, &visit), Some(Npc::Trader));
    hero.launch(8.);
    assert_eq!(nearby(&hero, &visit), None);
    for (r, place, npc) in [
        (Region::Chama, DRIVER, Npc::Driver),
        (Region::Reed, FERRY, Npc::Boatman),
    ] {
        assert!(r.walkable(place));
        let h = Hero::field(r, place - Vec2::X);
        let field = Visit {
            scene: Scene::Field(r),
            ..default()
        };
        assert_eq!(nearby(&h, &field), Some(npc));
        assert_eq!(nearby(&h, &visit), None);
    }
}

#[test]
fn every_town_service_has_a_walkable_approach_outside_the_gate_triggers() {
    use crate::{
        character::{Character, CharacterId, WeaponId},
        input::{Actions, InputQueue, PlayerCommand},
    };
    let mut app = crate::tests::simulation();
    app.add_systems(Startup, crate::town::simulation_colliders);
    let players = Npc::ALL.map(|npc| {
        let goal = npc.position();
        assert!(!Visit::entrance(goal) && Region::near_gate(goal).is_none());
        let offset = if npc == Npc::Boatman {
            -Vec2::Y
        } else {
            Vec2::Y
        };
        let actor = CharacterId(npc as u64 + 1);
        let entity = app
            .world_mut()
            .spawn((
                Character::swordsman(actor, "访客", WeaponId(actor.0)),
                Hero::in_town(goal + offset * 2.65),
                Visit::start(),
            ))
            .id();
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor,
                sequence: 1,
                actions: Actions {
                    direction: -offset,
                    ..default()
                },
            });
        (entity, npc)
    });
    app.finish();
    app.cleanup();
    for _ in 0..34 {
        app.update();
    }
    for (entity, npc) in players {
        let hero = app.world().get::<Hero>(entity).unwrap();
        let actual = Visit::local(hero);
        assert!(actual.distance(npc.position()) < 0.45, "{npc:?} {actual:?}");
        assert_eq!(nearby(hero, &Visit::start()), Some(npc));
    }
}
