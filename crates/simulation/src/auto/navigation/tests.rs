use super::*;
use crate::{enemy::Arena, quests::Npc};

fn ordinary(r: Region) -> Vec<Vec2> {
    wild::sites::camps(r)
        .iter()
        .filter(|s| !s.elite)
        .map(|s| s.center)
        .collect()
}

fn check(scene: Scene, from: Vec2, goal: Vec2, mobs: &[Demon]) -> Route {
    let route = plan(scene, from, goal, 0.8, mobs)
        .unwrap_or_else(|| panic!("no path in {scene:?} from {from:?} to {goal:?}"));
    let mut pos = from;
    for &next in route.path.iter().rev() {
        assert!(passable(scene, pos, next), "{scene:?} {pos:?} -> {next:?}");
        assert!(!protected(scene, next, mobs));
        pos = next;
    }
    assert_eq!(pos, goal);
    route
}

#[test]
fn every_field_has_return_paths_to_ordinary_camps_and_its_own_pharmacy() {
    for region in Region::ALL {
        let scene = Scene::Field(region);
        let mobs = Arena::wild(region).mobs;
        let camps = ordinary(region);
        assert!(!camps.is_empty());
        for p in camps {
            check(scene, region.entry(), p, &mobs);
            check(scene, p, region.entry(), &mobs);
        }
        for m in mobs.iter().filter(|m| m.protected_pack()) {
            let p = m.pos.xz() - region.origin().xz();
            assert!(plan(scene, region.entry(), p, 1., &mobs).is_none());
            // A dead officer and all seven dead escorts still reserve the
            // camp. Natural respawns must never strand a returning pilot.
            assert!(protected(scene, p, &[]), "{region:?} {:?}", m.kind);
        }
        let shop = Npc::Herbalist.position();
        check(region.city(), region.gate(), shop, &[]);
        check(region.city(), shop, region.gate(), &[]);
    }
}

#[test]
fn water_forces_a_real_crossing_and_the_ridge_deck_requires_a_ramp() {
    for (r, bridge, ford, mid) in [
        (Region::Chama, -25., 65., 150.),
        (Region::Reed, -31., 19., 104.),
    ] {
        let scene = Scene::Field(r);
        for x in [bridge, ford] {
            let route = check(scene, vec2(x, mid - 10.), vec2(x, mid + 10.), &[]);
            assert!(
                route
                    .path
                    .iter()
                    .any(|&p| terrain::crossing(r, p) && (p.x - x).abs() < 2.)
            );
            assert!(route.path.iter().all(|&p| !terrain::water(r, p)));
        }
        assert!(plan(scene, r.entry(), vec2(0., mid), 0.8, &[]).is_none());
        assert!(plan(scene, r.entry(), vec2(110., 12.), 1., &[]).is_none());
    }
    let r = Region::Pine;
    let (ramp, _) = terrain::raised_route(r).unwrap();
    let deck = (ramp[1] + ramp[2]) * 0.5;
    let route = check(Scene::Field(r), ramp[0] - Vec2::Y, deck, &[]);
    assert!(
        route
            .path
            .iter()
            .any(|&p| (0.1..2.6).contains(&terrain::height(r, p)))
    );
    assert!(route.path.iter().any(|&p| terrain::height(r, p) > 2.6));
    assert!(!passable(Scene::Field(r), deck - Vec2::X * 5., deck));
}

#[test]
fn canyon_lookouts_use_the_ramps_and_both_oases_force_a_detour() {
    let scene = Scene::Field(Region::Canyon);
    for center in [vec2(-32., 88.), vec2(34., 151.)] {
        let side = center + Vec2::X * 8.;
        assert!(open(scene, side) && !passable(scene, side, center));
        for (from, to) in [(side, center), (center, side)] {
            let route = check(scene, from, to, &[]);
            assert!(
                route
                    .path
                    .iter()
                    .any(|&p| (0.1..1.3).contains(&elevation(scene, p)))
            );
        }
    }

    let r = Region::Dunes;
    let scene = Scene::Field(r);
    for center in [vec2(43., 96.), vec2(-34., 80.)] {
        assert!(terrain::water(r, center));
        assert!(plan(scene, r.entry(), center, 1., &[]).is_none());
        let bank = Vec2::X * 19.;
        let route = check(scene, center - bank, center + bank, &[]);
        assert!(route.path.iter().all(|&p| !terrain::water(r, p)));
        assert!(route.path.iter().any(|p| (p.y - center.y).abs() > 13.));
    }

    // A cleared boss map still protects its story mechanism.
    for (r, name) in [(Region::Gorge, "镇水堰台"), (Region::Sun, "闸机")] {
        let (_, gate) = terrain::stops(r).iter().find(|(n, _)| *n == name).unwrap();
        assert!(protected(Scene::Field(r), *gate, &[]));
        assert!(plan(Scene::Field(r), r.entry(), *gate, 1., &[]).is_none());
    }
}

const OASIS_SHED: Vec2 = vec2(-36.903015, 107.59347);

#[test]
fn a_knockback_at_the_western_oasis_can_rejoin_but_cannot_cross_the_shed() {
    let r = Region::Dunes;
    let scene = Scene::Field(r);
    let mut mobs = Arena::wild(r).mobs;
    assert!(!open(scene, OASIS_SHED));
    for goal in [vec2(-37., 114.), r.entry()] {
        let mut route = check(scene, OASIS_SHED, goal, &mobs);
        assert_eq!(route.direction(OASIS_SHED, &mobs), Some(Vec2::Y));
        let start = *route.path.last().unwrap();
        assert!(open(scene, start));
        assert!(start.y > 107.65);
        // Starting inside an obstacle or targeting the clearance strip
        // must never be permitted, even when close to valid ground.
        assert!(plan(scene, vec2(-36.9, 107.41), goal, 0.8, &mobs).is_none());
        assert!(plan(scene, goal, OASIS_SHED, 0.8, &mobs).is_none());
    }
    let elite = mobs.iter_mut().find(|m| m.elite()).unwrap();
    elite.pos = r.origin() + vec3(OASIS_SHED.x, 0., OASIS_SHED.y + 2.);
    assert!(plan(scene, OASIS_SHED, r.entry(), 0.8, &mobs).is_none());
}

#[test]
fn an_approaching_elite_invalidates_a_route_but_allows_retreat() {
    let r = Region::Gorge;
    let scene = Scene::Field(r);
    let mut mobs = Arena::wild(r).mobs;
    let from = r.entry();
    let goal = from + Vec2::Y * 7.;
    let mut route = check(scene, from, goal, &mobs);
    let guard = mobs.iter_mut().find(|m| m.elite()).unwrap();
    guard.pos = r.origin() + vec3(goal.x, 0., goal.y);
    assert!(route.direction(from, &mobs).is_none());
    let escape = plan(scene, goal, from, 0.7, &mobs).unwrap();
    let mut previous = 0.;
    for &p in escape.path.iter().rev() {
        let d = p.distance(goal);
        assert!(d >= previous);
        previous = d;
    }
    assert!(protected(scene, wild::BOSS_HOME, &[]));
    assert!(protected(Scene::Field(Region::Sun), wild::SUN_HOME, &[]));
}

#[test]
fn avian_walks_every_approach_and_returns_on_eight_way_commands() {
    use crate::{
        character::{Character, CharacterId, WeaponId},
        input::{Actions, InputQueue, PlayerCommand},
        movement::Hero,
        scene::Arenas,
        town::Visit,
    };
    let mut app = crate::tests::simulation();
    app.add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    app.edit_schedule(FixedUpdate, |s| {
        s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    let actor = CharacterId(1);
    let player = app
        .world_mut()
        .spawn(Character::swordsman(actor, "行者", WeaponId(1)))
        .id();
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let world = app.world_mut();
    let mut sequence = 0;
    for r in Region::ALL {
        let mobs = Arena::wild(r).mobs;
        let far = ordinary(r)
            .into_iter()
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap();
        let mut trips = vec![
            (Scene::Field(r), r.entry(), far, mobs.as_slice()),
            (r.city(), r.gate(), Npc::Herbalist.position(), &[][..]),
        ];
        if r == Region::Dunes {
            // Begin in the shed's steering margin, then walk back to
            // the normal hunting point after a full evacuation route.
            trips.push((Scene::Field(r), OASIS_SHED, r.entry(), &mobs));
        }
        if r == Region::Canyon {
            for center in [vec2(-32., 88.), vec2(34., 151.)] {
                trips.push((Scene::Field(r), center + Vec2::X * 8., center, &mobs));
            }
        }
        for (scene, from, goal, guard) in trips {
            // Isolate the route from combat. The original elite positions
            // are still supplied to the planner in each field.
            *world.resource_mut::<Arenas>().get_mut(scene) = Arena::default();
            let hero = if scene.is_city() {
                Hero::in_city(scene, from)
            } else {
                Hero::field(r, from)
            };
            world
                .entity_mut(player)
                .insert((hero, Visit { scene, ..default() }));
            let pos = |w: &World| (w.get::<Hero>(player).unwrap().feet(1.) - scene.origin()).xz();
            let return_to = if r == Region::Dunes && from == OASIS_SHED {
                vec2(-37., 114.)
            } else {
                from
            };
            for target in [goal, return_to] {
                let mut route = plan(scene, pos(world), target, 0.9, guard).unwrap();
                for tick in 0..6000 {
                    let p = pos(world);
                    let direction = route.direction(p, guard).unwrap_or_else(|| {
                        route = plan(scene, p, target, 0.9, guard)
                            .unwrap_or_else(|| panic!("{scene:?} blocked {p:?} -> {target:?}"));
                        route.direction(p, guard).unwrap()
                    });
                    if direction == Vec2::ZERO {
                        break;
                    }
                    assert_eq!(direction, direction.round().clamp(-Vec2::ONE, Vec2::ONE));
                    sequence += 1;
                    world.resource_mut::<InputQueue>().submit(PlayerCommand {
                        actor,
                        sequence,
                        actions: Actions {
                            direction,
                            ..default()
                        },
                    });
                    let mut clock = world.resource_mut::<Time<Fixed>>();
                    let dt = clock.timestep();
                    clock.advance_by(dt);
                    world.run_schedule(FixedUpdate);
                    assert!(tick < 5999, "{scene:?} stalled {p:?} -> {target:?}");
                }
                assert!(pos(world).distance(target) <= 0.9);
                if matches!(scene, Scene::Field(Region::Canyon)) {
                    let feet = world.get::<Hero>(player).unwrap().feet(1.) - scene.origin();
                    assert!((feet.y - elevation(scene, target)).abs() < 0.2);
                }
            }
        }
    }
}

#[test]
fn scratch_reuse_and_retarget_preserve_routes_and_reject_bad_goals() {
    let dunes = Scene::Field(Region::Dunes);
    let mobs = Arena::wild(Region::Dunes).mobs;
    let first = check(dunes, OASIS_SHED, Region::Dunes.entry(), &mobs);
    let second = check(dunes, OASIS_SHED, Region::Dunes.entry(), &mobs);
    assert_eq!(first.path, second.path);

    let chama = Scene::Field(Region::Chama);
    let chama_mobs = Arena::wild(Region::Chama).mobs;
    let camp = ordinary(Region::Chama)[0];
    let goal = camp + vec2(10., 0.);
    let mut route = check(chama, camp, goal, &chama_mobs);
    let nudged = goal + vec2(0.8, 0.2);
    assert!(route.retarget(nudged, &chama_mobs));
    assert_eq!(route.goal, nudged);
    assert_eq!(route.path[0], nudged);

    assert!(!route.retarget(Vec2::splat(f32::NAN), &chama_mobs));
    assert!(!route.retarget(vec2(110., 12.), &chama_mobs));
    let elite = chama_mobs
        .iter()
        .find(|m| m.protected_pack())
        .map(|m| m.pos.xz() - Region::Chama.origin().xz())
        .unwrap();
    assert!(!route.retarget(elite, &chama_mobs));
    assert_eq!(route.goal, nudged);
}
