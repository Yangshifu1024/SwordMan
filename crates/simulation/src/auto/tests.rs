use super::*;

#[test]
fn save_preserves_preferences_and_totals_but_never_restarts_or_doubles_a_run() {
    let mut p = Pilot {
        radius: 32,
        limit: 5,
        manual_ticks: 125,
        ..default()
    };
    p.toggle();
    p.stats.ticks = 3600;
    p.stats.gold = 120;
    let save = p.history();
    let mut restored = Pilot::from(
        serde_json::from_slice::<History>(&serde_json::to_vec(&save).unwrap()).unwrap(),
    );
    assert!(!restored.enabled());
    assert_eq!((restored.radius, restored.limit), (32, 5));
    assert_eq!(restored.history(), save);
    restored.toggle();
    restored.stats.ticks += 42;
    restored.defeated();
    let after = restored.history();
    assert_eq!(after.manual_ticks, 125);
    assert_eq!(
        (after.total.ticks, after.total.gold, after.total.deaths),
        (3642, 120, 1)
    );
    assert!(!History { limit: 0, ..after }.valid());
}

#[test]
fn connected_resupply_waits_for_a_receipt_without_opening_a_local_session() {
    use crate::{
        character::{CharacterId, WeaponId},
        multiplayer::Network,
    };
    let mut app = App::new();
    app.init_resource::<Network>()
        .init_resource::<InputQueue>()
        .init_resource::<Halt>()
        .init_resource::<Arenas>()
        .add_systems(Update, control);
    let mut bot = Pilot::default();
    bot.toggle();
    bot.phase = Phase::Shop;
    bot.camp = Some(Camp {
        region: Region::Chama,
        pos: Vec2::ZERO,
    });
    let bag = Bag {
        auto: 30,
        gold: 10000,
        ..default()
    };
    let id = app
        .world_mut()
        .spawn((
            Character::swordsman(CharacterId(1), "隼", WeaponId(1)),
            crate::character::LocalPlayer,
            bot,
            bag,
            Visit::start(),
            Hero::in_town(Npc::Herbalist.position()),
        ))
        .id();
    app.update();
    app.update();
    assert!(app.world().resource::<Network>().restock_pending());
    let e = app.world().entity(id);
    assert_eq!(e.get::<Bag>().unwrap().gold, 10000);
    assert_eq!(e.get::<Pilot>().unwrap().stats.trips, 0);
    let mut pilot = app.world_mut().get_mut::<Pilot>(id).unwrap();
    pilot.restocked(10, None);
    pilot.restocked(10, None);
    assert_eq!(pilot.phase, Phase::Gate);
    assert_eq!((pilot.stats.trips, pilot.stats.spent), (1, 10));
}
