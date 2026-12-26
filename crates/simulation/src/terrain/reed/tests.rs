use super::*;
use crate::{
    character::{Character, CharacterId, WeaponId},
    enemy::Arena,
    input::{Actions, InputQueue, PlayerCommand},
    movement::Hero,
    scene::{Arenas, Region, Scene},
    terrain,
    town::Visit,
};

#[test]
fn bridge_ford_and_riverbanks_agree_with_the_map_and_enemy_ranges() {
    let region = Region::Reed;
    for &(_, point) in PLAN.stops {
        assert!(region.walkable(point), "inaccessible stop {point}");
    }
    for point in [
        vec2(5., 12.7),
        vec2(22., 60.),
        vec2(53., 159.),
        vec2(6., 217.),
    ] {
        assert!(region.walkable(point), "inaccessible landing {point}");
    }
    for x in -103..=103 {
        let p = vec2(x as f32, MID);
        assert_ne!(terrain::water(region, p), terrain::crossing(region, p));
        if !terrain::crossing(region, p) {
            assert!(!region.walkable(p), "river walkable at {p}");
        }
    }
    for x in [RIVER.bridge.0, RIVER.ford.0] {
        assert!(region.walkable(vec2(x, MID)));
    }
    let mut banks = [false; 2];
    for mob in Arena::wild(region).mobs {
        let point = mob.home.unwrap().destination() - region.origin().xz();
        assert!(region.spawnable(point));
        assert!(terrain::same_bank(crate::scene::Region::Reed, point, point));
        assert!(!terrain::same_bank(
            crate::scene::Region::Reed,
            point,
            vec2(point.x, MID)
        ));
        assert!(mob.reach() < RIVER.south - RIVER.north);
        assert!(point.distance(crate::residents::FERRY) > mob.reach());
        if mob.kind == ReedBow {
            banks[usize::from(point.y > RIVER.south)] = true;
        }
    }
    assert_eq!(banks, [true, true]);
}

#[test]
fn heroes_cross_on_deck_and_stones_but_stop_at_both_banks() {
    let mut app = crate::tests::simulation();
    app.add_systems(Startup, terrain::colliders);
    let region = Region::Reed;
    let scene = Scene::Field(region);
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = Arena::default();
    let runners = [
        (1, RIVER.bridge.0, 1.),
        (2, RIVER.ford.0, -1.),
        (3, 0., 1.),
        (4, 0., -1.),
    ]
    .map(|(id, x, sign)| {
        let actor = CharacterId(id);
        let z = if sign > 0. {
            RIVER.north - 3.
        } else {
            RIVER.south + 3.
        };
        let entity = app
            .world_mut()
            .spawn((
                Character::swordsman(actor, "行者", WeaponId(id)),
                Visit { scene, ..default() },
                Hero::field(region, vec2(x, z)),
            ))
            .id();
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor,
                sequence: 1,
                actions: Actions {
                    direction: Vec2::Y * sign,
                    ..default()
                },
            });
        entity
    });
    app.finish();
    app.cleanup();
    for _ in 0..280 {
        app.update();
    }
    let [bridge, ford, north, south] =
        runners.map(|e| app.world().get::<Hero>(e).unwrap().feet(1.).z - region.origin().z);
    assert!(bridge > RIVER.south + 1. && ford < RIVER.north - 1.);
    assert!((RIVER.north - 1.0..RIVER.north).contains(&north), "{north}");
    assert!((RIVER.south..RIVER.south + 1.0).contains(&south), "{south}");
}
