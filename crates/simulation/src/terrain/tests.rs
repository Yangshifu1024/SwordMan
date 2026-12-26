use super::*;
use crate::{
    character::{Character, CharacterId, WeaponId},
    input::{Actions, InputQueue, PlayerCommand},
    movement::Hero,
};

#[test]
fn avian_capsules_walk_over_both_crossings_and_up_the_tea_steps() {
    let mut app = crate::tests::simulation();
    app.add_systems(Startup, colliders);
    // Keep the arena empty to isolate static geometry from enemy pushes.
    let runners = [
        (1, -25., 143.),
        (2, 65., 143.),
        (3, 0., 143.),
        (4, -81., 60.),
    ]
    .map(|(id, x, z)| {
        let actor = CharacterId(id);
        let entity = app
            .world_mut()
            .spawn((
                Character::swordsman(actor, "行者", WeaponId(id)),
                Hero::field(Region::Chama, vec2(x, z)),
            ))
            .id();
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor,
                sequence: 1,
                actions: Actions {
                    direction: Vec2::Y,
                    ..default()
                },
            });
        entity
    });
    app.finish();
    app.cleanup();
    for _ in 0..170 {
        app.update();
    }
    let [bridge, ford, channel, steps] = runners
        .map(|entity| app.world().get::<Hero>(entity).unwrap().feet(1.) - Region::Chama.origin());
    assert!(bridge.z > 155. && ford.z > 155., "{bridge:?} {ford:?}");
    assert!((144.5..145.).contains(&channel.z), "{channel:?}");
    assert!(steps.z > 68.5 && (steps.y - 2.1).abs() < 0.03, "{steps:?}");
}

#[test]
fn western_and_northern_roads_connect_every_camp_and_have_accessible_landmarks() {
    for r in [
        Region::Canyon,
        Region::Dunes,
        Region::Sun,
        Region::Frost,
        Region::Lake,
        Region::Mine,
        Region::Ridge,
        Region::Palace,
        Region::Skyway,
        Region::Stars,
        Region::Tombs,
        Region::Citadel,
        Region::Empyrean,
    ] {
        let plan = plan(r).unwrap();
        let main = plan.roads[0].0;
        for &(branch, _) in &plan.roads[1..] {
            assert!(
                main.contains(branch.first().unwrap()) && main.contains(branch.last().unwrap())
            );
        }
        for &(name, p) in plan.stops {
            assert!(r.walkable(p), "{r:?} {name} at {p}");
        }
        let (min, max) = r.levels();
        assert_eq!(plan.camps.first().unwrap().level, min);
        assert_eq!(plan.camps.last().unwrap().level, max);
        for camp in plan.camps {
            assert!(r.spawnable(camp.center), "{r:?} at {}", camp.center);
            assert!((min..=max).contains(&camp.level));
            assert!(
                plan.roads
                    .iter()
                    .any(|(road, _)| road.contains(&camp.center))
            );
        }
    }
}

#[test]
fn marked_routes_clear_the_capsule_and_cross_the_stream_only_at_openings() {
    for region in Region::ALL {
        assert!(region.walkable(region.entry()));
        for &(path, _) in routes(region) {
            for pair in path.windows(2) {
                let len = (pair[1] - pair[0]).length().ceil() as usize;
                for i in 0..=len {
                    let p = pair[0].lerp(pair[1], i as f32 / len as f32);
                    if (1.0..=239.).contains(&p.y) {
                        assert!(region.walkable(p), "{region:?} {p:?}");
                    }
                }
            }
        }
    }
    let south = Region::Chama;
    for z in 145..=155 {
        assert!(south.walkable(vec2(-25., z as f32)));
        assert!(south.walkable(vec2(65., z as f32)));
        assert!(!south.walkable(vec2(0., z as f32)));
    }
    assert!(!south.clear_line(vec2(-17., 49.), vec2(-10., 49.)));
    assert!(south.clear_line(vec2(-24., 49.), vec2(-18., 49.)));
}
