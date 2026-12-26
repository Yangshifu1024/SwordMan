use super::*;
use crate::{
    inventory::Bag,
    progression::Progress,
    quests::Quest,
    scene::{City, Region},
    wild::Kind,
};

#[test]
fn running_water_depends_on_the_current_city_and_saved_hand_in() {
    let mut app = App::new();
    app.init_resource::<Time>().add_systems(Update, flow);
    let id = app
        .world_mut()
        .spawn((LocalPlayer, Visit::in_city(City::Chixia), Quests::default()))
        .id();
    let layers = [WaterLayer::Surface, WaterLayer::Foam].map(|layer| {
        app.world_mut()
            .spawn((layer, Visibility::Inherited, Transform::default()))
            .id()
    });
    let check = |app: &mut App, expected| {
        app.update();
        for entity in layers {
            assert_eq!(
                app.world().get::<Visibility>(entity).copied(),
                Some(expected)
            );
        }
    };
    check(&mut app, Visibility::Hidden);
    let mut p = Progress {
        level: 95,
        ..default()
    };
    let mut bag = Bag::default();
    let city = City::Chixia;
    let mut q = Quests::default();
    q.refresh_at(city, p.level);
    for (quest, region, kind) in [
        (Quest::Letter, Region::Canyon, Kind::CliffBlade),
        (Quest::Cart, Region::Canyon, Kind::CliffBlade),
        (Quest::WaterMap, Region::Canyon, Kind::CliffDart),
        (Quest::Oasis, Region::Dunes, Kind::Blowgun),
        (Quest::Sluice, Region::Sun, Kind::BronzeGuard),
        (Quest::Sun, Region::Sun, Kind::SunLord),
    ] {
        let d = quest.details();
        if quest != Quest::Letter {
            for _ in 0..d.target {
                q.kill(region, kind);
            }
        }
        app.world_mut().entity_mut(id).insert(q.clone());
        check(&mut app, Visibility::Hidden);
        q.deliver_at(city, quest, d.npc, &mut p, &mut bag).unwrap();
    }
    let reloaded: Quests = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
    app.world_mut().entity_mut(id).insert(reloaded);
    check(&mut app, Visibility::Inherited);
    app.world_mut().entity_mut(id).insert(Visit::start());
    check(&mut app, Visibility::Hidden);
    app.world_mut().entity_mut(id).insert(Visit::in_city(city));
    check(&mut app, Visibility::Inherited);
    app.world_mut().entity_mut(id).insert(Quests::default());
    check(&mut app, Visibility::Hidden);
}
