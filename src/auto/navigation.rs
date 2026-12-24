//! All coordinates are east/south metres in a single scene. The controller
//! owns the destination, timeout and travel command. No collision overrides.
use crate::{
    enemy::Demon,
    scene::{Region, Scene},
    terrain, town, wild,
};
use bevy::prelude::*;
use std::{cmp::Reverse, collections::BinaryHeap, sync::OnceLock};

const MAX_SLOPE: f32 = 0.42;
// Field obstacles use axis-aligned boxes padded by 0.50 m. At most 0.175 m
// per axis back from an open point still clears a 0.32 m capsule + 0.003 skin.
const FIELD_MARGIN: f32 = 0.175;
const MIN: IVec2 = IVec2::new(-105, -58);
const WIDTH: usize = 211;
const HEIGHT: usize = 299;
const LEN: usize = WIDTH * HEIGHT;
const _: () = assert!(LEN < u16::MAX as usize);

fn address(point: IVec2) -> Option<usize> {
    let p = (point - MIN).as_uvec2();
    (p.x < WIDTH as u32 && p.y < HEIGHT as u32).then(|| p.y as usize * WIDTH + p.x as usize)
}

fn point(i: usize) -> IVec2 {
    MIN + ivec2((i % WIDTH) as i32, (i / WIDTH) as i32)
}

// A capsule has a 32 cm radius. Allow extra room for steering and braking.
// Water and railings are colliders, including their openings at each bridge.
fn open(scene: Scene, p: Vec2) -> bool {
    match scene {
        Scene::Field(r) => r.walkable(p),
        Scene::Town | Scene::Chixia | Scene::Beiming => {
            (p - vec2(4., 3.)).abs().cmplt(vec2(83., 61.)).all()
                && !town::navigation_blocks(scene)
                    .iter()
                    .any(|&(center, size, turn)| {
                        if center.y + size.y * 0.5 <= 0.01 || center.y - size.y * 0.5 > 1.8 {
                            return false;
                        }
                        let mut delta = p - center.xz();
                        if turn != 0. {
                            // Undo a rotation around world Y in the XZ plane.
                            delta = Vec2::from_angle(turn).rotate(delta);
                        }
                        delta.abs().cmple(size.xz() * 0.5 + Vec2::splat(0.56)).all()
                    })
        }
        Scene::Court(_) => false,
    }
}

fn elevation(scene: Scene, p: Vec2) -> f32 {
    if let Scene::Field(r) = scene {
        terrain::height(r, p)
    } else {
        0.
    }
}

// Only cache immutable geometry. An enemy's current location is never baked
// into the map. Lazy cells avoid a full terrain scan during startup or travel.
type Cells = Vec<OnceLock<bool>>;
fn cells(scene: Scene) -> &'static Cells {
    static FIELDS: [OnceLock<Cells>; Region::ALL.len()] =
        [const { OnceLock::new() }; Region::ALL.len()];
    static CITIES: [OnceLock<Cells>; crate::scene::City::ALL.len()] =
        [const { OnceLock::new() }; crate::scene::City::ALL.len()];
    let map = match scene {
        Scene::Field(r) => &FIELDS[Region::ALL.iter().position(|&v| v == r).unwrap()],
        Scene::Court(_) => unreachable!(),
        city => {
            &CITIES[crate::scene::City::ALL
                .iter()
                .position(|c| c.scene() == city)
                .unwrap()]
        }
    };
    map.get_or_init(|| vec![OnceLock::new(); LEN])
}

#[derive(Clone, Copy)]
struct Buffer {
    pos: Vec2,
    radius: f32,
}
impl Buffer {
    fn contains(self, p: Vec2) -> bool {
        self.pos.distance_squared(p) < self.radius * self.radius
    }

    fn permits(self, from: Vec2, to: Vec2) -> bool {
        if self.contains(from) {
            // If the player was pushed in or an elite approached, permit an
            // escape, but never permit a shorter path through the guard.
            return (to - from).dot(from - self.pos) >= 0.;
        }
        let d = to - from;
        let t = (self.pos - from).dot(d) / d.length_squared().max(f32::EPSILON);
        !self.contains(from + d * t.clamp(0., 1.))
    }
}

fn buffers(scene: Scene, mobs: &[Demon]) -> impl Iterator<Item = Buffer> + '_ {
    let special = match scene {
        Scene::Field(Region::Chama) => Some((crate::residents::DRIVER, 2.4)),
        Scene::Field(Region::Reed) => Some((crate::residents::FERRY, 2.4)),
        Scene::Field(Region::Gorge) => Some((wild::BOSS_HOME, 15.)),
        Scene::Field(Region::Sun) => Some((wild::SUN_HOME, 15.)),
        Scene::Field(Region::Palace) => Some((wild::PALACE_HOME, 15.)),
        _ => None,
    };
    let seal = match scene {
        Scene::Field(Region::Gorge) => Some((wild::BOSS_HOME - Vec2::Y * 26., 2.5)),
        Scene::Field(Region::Sun) => Some((wild::SUN_HOME - Vec2::Y * 50., 2.5)),
        _ => None,
    };
    let origin = scene.origin().xz();
    let fixed = if let Scene::Field(r) = scene
        && r.expanded()
    {
        Some(r)
    } else {
        None
    };
    special
        .into_iter()
        .chain(seal)
        .map(|(pos, radius)| Buffer { pos, radius })
        .chain(fixed.map(|r| Buffer {
            pos: wild::sites::leader(r),
            radius: 15.,
        }))
        // Even a temporarily empty officer slot remains dangerous. The
        // buffer includes its outermost guards and their ranged alert.
        .chain(fixed.into_iter().flat_map(|r| {
            wild::sites::camps(r)
                .iter()
                .filter(|s| s.elite)
                .map(|s| Buffer {
                    pos: s.center,
                    radius: 14.,
                })
        }))
        .chain(
            mobs.iter()
                .filter(|m| {
                    m.hp > 0
                        && m.protected_pack()
                        && !m
                            .home
                            .is_some_and(|h| h.guarded && h.destination() == m.pos.xz())
                })
                .map(move |m| Buffer {
                    pos: m.pos.xz() - origin,
                    radius: 6.8,
                }),
        )
}

// A hunt may evaluate dozens of nearby candidates on the same tick.
// Resolve the live threats once, always discarding them before the next tick.
pub(super) fn exclusions(scene: Scene, mobs: &[Demon]) -> impl Fn(Vec2) -> bool {
    let mut zones = Vec::with_capacity(14);
    zones.extend(buffers(scene, mobs));
    move |p| zones.iter().any(|b| b.contains(p))
}

pub(super) fn protected(scene: Scene, local: Vec2, mobs: &[Demon]) -> bool {
    buffers(scene, mobs).any(|b| b.contains(local))
}

pub(crate) fn passable(scene: Scene, from: Vec2, to: Vec2) -> bool {
    // Clear sight is not enough. Check the whole capsule corridor and the
    // local slope, so a bridge deck can only be reached via its ramps.
    let steps = (from.distance(to) * 4.).ceil().max(1.) as usize;
    let mut previous = from;
    let mut height = elevation(scene, from);
    for i in 1..=steps {
        let p = from.lerp(to, i as f32 / steps as f32);
        let h = elevation(scene, p);
        if !open(scene, p) || (h - height).abs() > MAX_SLOPE * p.distance(previous) + 0.01 {
            return false;
        }
        previous = p;
        height = h;
    }
    true
}

#[derive(Debug, Clone)]
pub(super) struct Route {
    scene: Scene,
    goal: Vec2,
    reach: f32,
    // Next waypoint is at the end. Intermediate nodes are one metre apart.
    path: Vec<Vec2>,
}

impl Route {
    /// Some(ZERO) means arrival. None requires a fresh route, for instance
    /// when a knockback leaves the corridor or an elite moves across it.
    pub(super) fn direction(&mut self, pos: Vec2, mobs: &[Demon]) -> Option<Vec2> {
        if !pos.is_finite() || protected(self.scene, self.goal, mobs) {
            return None;
        }
        let on_grid = open(self.scene, pos);
        if on_grid
            && pos.distance(self.goal) <= self.reach
            && !protected(self.scene, pos, mobs)
            && passable(self.scene, pos, self.goal)
        {
            return Some(Vec2::ZERO);
        }
        // Never skip the short first step out of the steering margin.
        while on_grid && self.path.len() > 1 && self.path.last()?.distance(pos) < 0.47 {
            self.path.pop();
        }
        let next = *self.path.last()?;
        let delta = next - pos;
        if !on_grid && delta.abs().max_element() > FIELD_MARGIN + 0.0001
            || delta.length_squared() > 2.6 * 2.6
            || !passable(self.scene, pos, next)
            || buffers(self.scene, mobs).any(|b| !b.permits(pos, next))
        {
            return None;
        }
        let step = std::f32::consts::FRAC_PI_4;
        Some(Vec2::from_angle((delta.to_angle() / step).round() * step).round())
    }
}

fn estimate(a: IVec2, b: IVec2) -> u32 {
    let d = (a - b).abs();
    (10 * d.max_element() + 4 * d.min_element()) as u32
}

pub(super) fn plan(
    scene: Scene,
    from: Vec2,
    goal: Vec2,
    reach: f32,
    mobs: &[Demon],
) -> Option<Route> {
    if !from.is_finite()
        || !goal.is_finite()
        || !reach.is_finite()
        || reach < 0.
        || !open(scene, goal)
        || protected(scene, goal, mobs)
    {
        return None;
    }
    if !open(scene, from) {
        // A knockback can leave the player inside the planner's extra
        // clearance but outside every physical wall. Only rejoin via one
        // short eight-way step into open field. The full path from there
        // must still pass the ordinary terrain and moving-guard tests.
        if !matches!(scene, Scene::Field(_)) {
            return None;
        }
        for dir in [
            Vec2::X,
            Vec2::NEG_X,
            Vec2::Y,
            Vec2::NEG_Y,
            Vec2::ONE,
            Vec2::NEG_ONE,
            vec2(1., -1.),
            vec2(-1., 1.),
        ] {
            let start = from + dir * FIELD_MARGIN;
            if open(scene, start) && clear(scene, from, start, mobs) {
                let mut route = plan(scene, start, goal, reach, mobs)?;
                route.path.push(start);
                return Some(route);
            }
        }
        return None;
    }
    let mut route = Route {
        scene,
        goal,
        reach,
        path: vec![goal],
    };
    let zones: Vec<_> = buffers(scene, mobs).collect();
    let permitted = |a: Vec2, b: Vec2| zones.iter().all(|z| z.permits(a, b));
    if from.distance(goal) < 2. && passable(scene, from, goal) && permitted(from, goal) {
        return Some(route);
    }

    // Eight-connected A*. Never cut a diagonal between two blocked corners.
    // A small margin on grid cells leaves steering room at turns. The exact
    // destination and the first metre are checked at full precision instead.
    let map = cells(scene);
    let safe = |cell: IVec2| {
        address(cell).is_some_and(|i| {
            *map[i].get_or_init(|| {
                let p = cell.as_vec2();
                let h = elevation(scene, p);
                open(scene, p)
                    && [Vec2::ONE, Vec2::NEG_ONE, vec2(-1., 1.), vec2(1., -1.)]
                        .into_iter()
                        .all(|offset| {
                            let sample = p + offset * 0.35;
                            open(scene, sample)
                                && (h - elevation(scene, sample)).abs() <= MAX_SLOPE * 0.35 + 0.01
                        })
            })
        })
    };
    let target = goal.round().as_ivec2();
    let mut best = vec![u32::MAX; LEN];
    let mut parent = vec![u16::MAX; LEN];
    let mut pending = BinaryHeap::new();
    for y in -1..=1 {
        for x in -1..=1 {
            let seed = from.round().as_ivec2() + ivec2(x, y);
            let p = seed.as_vec2();
            if !safe(seed) || !permitted(from, p) || !passable(scene, from, p) {
                continue;
            }
            let i = address(seed)?;
            best[i] = (10. * p.distance(from)).round() as u32;
            let h = estimate(seed, target);
            pending.push(Reverse((best[i] + h, h, i)));
        }
    }
    while let Some(Reverse((score, h, i))) = pending.pop() {
        if score != best[i] + h {
            continue;
        }
        let cell = point(i);
        let p = cell.as_vec2();
        if p.distance(goal) <= 1.6 && permitted(p, goal) && passable(scene, p, goal) {
            let mut at = i;
            loop {
                let q = point(at).as_vec2();
                if q != goal {
                    route.path.push(q);
                }
                if parent[at] == u16::MAX {
                    break;
                }
                at = usize::from(parent[at]);
            }
            return Some(route);
        }
        for y in -1..=1 {
            for x in -1..=1 {
                if x == 0 && y == 0 {
                    continue;
                }
                let next = cell + ivec2(x, y);
                let Some(j) = address(next) else { continue };
                let diagonal = x != 0 && y != 0;
                let cost = best[i] + if diagonal { 14 } else { 10 };
                if cost >= best[j]
                    || !safe(next)
                    || diagonal && (!safe(cell + ivec2(x, 0)) || !safe(cell + ivec2(0, y)))
                {
                    continue;
                }
                let q = next.as_vec2();
                // Low ramp sides may differ by less than the one-metre slope
                // threshold but are vertical steps. Check the interior as well.
                if elevation(scene, p) != elevation(scene, q) && !passable(scene, p, q)
                    || zones.iter().any(|&z| {
                        !Buffer {
                            radius: z.radius + 0.6,
                            ..z
                        }
                        .permits(p, q)
                    })
                {
                    continue;
                }
                let h = estimate(next, target);
                best[j] = cost;
                parent[j] = i as u16;
                pending.push(Reverse((cost + h, h, j)));
            }
        }
    }
    None
}

pub(super) fn clear(scene: Scene, from: Vec2, to: Vec2, mobs: &[Demon]) -> bool {
    passable(scene, from, to) && buffers(scene, mobs).all(|b| b.permits(from, to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{enemy::Arena, inventory::EnemyRank, quests::Npc};

    fn ordinary(r: Region, mobs: &[Demon]) -> Vec<Vec2> {
        if r.expanded() {
            wild::sites::camps(r)
                .iter()
                .filter(|s| !s.elite)
                .map(|s| s.center)
                .collect()
        } else if let Some(camps) = terrain::camps(r) {
            camps
                .iter()
                .filter(|c| {
                    c.kinds
                        .iter()
                        .any(|k| matches!(k.rank(), EnemyRank::Normal | EnemyRank::Enhanced))
                })
                .map(|c| c.center)
                .collect()
        } else {
            // The original trade road owns its pack spawns in Arena::wild.
            mobs.iter()
                .filter(|m| !m.elite())
                .map(|m| m.pos.xz() - r.origin().xz())
                .filter(|&p| !protected(Scene::Field(r), p, mobs))
                .collect()
        }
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
            let camps = ordinary(region, &mobs);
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
                if region.expanded() {
                    assert!(protected(scene, p, &[]), "{region:?} {:?}", m.kind);
                }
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
        for (r, name) in [(Region::Gorge, "封印台"), (Region::Sun, "闸机")] {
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
        app.add_systems(Startup, (town::test_colliders, terrain::colliders));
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
            let far = ordinary(r, &mobs)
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
                let pos =
                    |w: &World| (w.get::<Hero>(player).unwrap().feet(1.) - scene.origin()).xz();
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
}
