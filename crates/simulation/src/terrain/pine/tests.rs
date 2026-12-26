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
fn ridge_links_both_paths_and_keeps_ground_spawns_off_the_walkway() {
    let region = Region::Pine;
    assert_eq!((HIGH.first(), HIGH.last()), (LOW.first(), LOW.last()));
    for &(_, point) in terrain::stops(region) {
        assert!(region.walkable(point), "inaccessible stop {point}");
    }
    let (bridge, width) = terrain::raised_route(region).unwrap();
    assert_eq!(width, WIDTH);
    let center = bridge[1].midpoint(bridge[2]);
    assert_eq!(terrain::height(region, center), HEIGHT);
    assert!(region.walkable(center));
    assert!(!region.spawnable(center));
    assert_eq!(terrain::height(region, LOW[2]), 0.);
    assert_eq!(terrain::height(Region::Chama, vec2(-81., 72.)), 2.1);
    assert_eq!(terrain::height(Region::Chama, vec2(-81., 65.)), 1.05);
}

#[test]
fn capsules_cross_both_ramps_in_both_directions_without_jumping() {
    let mut app = crate::tests::simulation();
    app.add_systems(Startup, terrain::colliders);
    let region = Region::Pine;
    let scene = Scene::Field(region);
    // Isolate walking contact from enemy pushes in the two camps.
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = Arena::default();
    let runners = [(1, HIGH[2], 1.), (2, HIGH[5], -1.)].map(|(id, end, sign)| {
        let actor = CharacterId(id);
        let direction = Vec2::Y * sign;
        let entity = app
            .world_mut()
            .spawn((
                Character::swordsman(actor, "行者", WeaponId(id)),
                Visit { scene, ..default() },
                Hero::field(region, end - direction * 3.),
            ))
            .id();
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor,
                sequence: 1,
                actions: Actions {
                    direction,
                    ..default()
                },
            });
        entity
    });
    app.finish();
    app.cleanup();
    let mut crossed = [false; 2];
    for _ in 0..900 {
        app.update();
        for (i, actor) in runners.iter().enumerate() {
            let feet = app.world().get::<Hero>(*actor).unwrap().feet(1.) - region.origin();
            if (82.0..144.).contains(&feet.z) {
                let height = terrain::height(region, feet.xz());
                assert!(
                    (feet.y - height).abs() < 0.09,
                    "feet={feet:?}, surface={height}"
                );
                crossed[i] |= height == HEIGHT;
            }
        }
    }
    assert_eq!(crossed, [true; 2]);
    let [forward, backward] =
        runners.map(|e| app.world().get::<Hero>(e).unwrap().feet(1.) - region.origin());
    assert!(
        forward.z > 148. && backward.z < 78.,
        "{forward:?}, {backward:?}"
    );
    assert!(forward.y.abs() < 0.04 && backward.y.abs() < 0.04);
}
