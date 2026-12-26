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
fn sentry_decks_have_exposed_flanks_and_spawn_free_slopes() {
    let r = Region::Canyon;
    for p in TOWERS {
        assert!(terrain::perch(r, p) && r.spawnable(p));
        for sign in [-1., 1.] {
            let foot = p + Vec2::X * 8.2 * sign;
            assert!(r.walkable(foot) && r.clear_line(p, foot));
            assert!(!r.clear_line(foot, p - Vec2::X * 8.2 * sign));
            assert_eq!(terrain::height(r, foot), 0.);
            let ramp = p + Vec2::Y * sign * (WIDTH + RAMP) * 0.5;
            assert!(r.walkable(ramp) && !r.spawnable(ramp));
            assert!(!terrain::perch(r, ramp));
            assert_eq!(terrain::height(r, ramp), TOP * 0.5);
        }
    }
    for camp in PLAN.camps {
        assert_eq!(perch(camp.center), camp.kinds.contains(&CliffDart));
    }
    assert!(!r.clear_line(TOWERS[0], vec2(-54., 88.)));
}

#[test]
fn sentry_platforms_can_be_crossed_on_foot_from_both_approaches() {
    let mut app = crate::tests::simulation();
    app.add_systems(Startup, terrain::colliders);
    let region = Region::Canyon;
    let scene = Scene::Field(region);
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = Arena::default();
    let runners = [(1, TOWERS[0], 1.), (2, TOWERS[1], -1.)].map(|(id, center, sign)| {
        let actor = CharacterId(id);
        let direction = Vec2::Y * sign;
        let entity = app
            .world_mut()
            .spawn((
                Character::swordsman(actor, "行者", WeaponId(id)),
                Visit { scene, ..default() },
                Hero::field(region, center - direction * 15.),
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
        (entity, center, sign)
    });
    app.finish();
    app.cleanup();
    let mut climbed = [false; 2];
    let mut descended = [false; 2];
    for _ in 0..430 {
        app.update();
        for (i, (actor, center, sign)) in runners.iter().copied().enumerate() {
            if descended[i] {
                continue;
            }
            let feet = app.world().get::<Hero>(actor).unwrap().feet(1.) - region.origin();
            let dz = (feet.z - center.y) * sign;
            if dz.abs() < 12. {
                let ground = terrain::height(region, feet.xz());
                assert!(
                    (feet.y - ground).abs() < 0.09,
                    "feet={feet:?} / surface={ground}"
                );
                climbed[i] |= ground == TOP;
            }
            descended[i] = dz > 14. && feet.y.abs() < 0.04;
        }
        if descended == [true; 2] {
            break;
        }
    }
    assert_eq!(climbed, [true; 2]);
    assert_eq!(descended, [true; 2]);
}
