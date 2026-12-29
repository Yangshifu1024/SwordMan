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
        Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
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
        Scene::Court(_) | Scene::Trial(..) => false,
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
        Scene::Court(_) | Scene::Trial(..) => unreachable!(),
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

pub(super) struct Zones(Vec<Buffer>);

impl Zones {
    pub(super) fn contains(&self, p: Vec2) -> bool {
        self.0.iter().any(|b| b.contains(p))
    }

    pub(super) fn clear(&self, scene: Scene, from: Vec2, to: Vec2) -> bool {
        passable(scene, from, to) && self.0.iter().all(|b| b.permits(from, to))
    }

    pub(super) fn sight(&self, scene: Scene, from: Vec2, to: Vec2) -> bool {
        let clear = match scene {
            Scene::Field(r) => r.clear_line(from, to),
            _ => passable(scene, from, to),
        };
        clear && self.0.iter().all(|b| b.permits(from, to))
    }
}

fn buffers(scene: Scene, mobs: &[Demon]) -> impl Iterator<Item = Buffer> + '_ {
    let special = match scene {
        Scene::Field(Region::Chama) => Some((crate::residents::DRIVER, 2.4)),
        Scene::Field(Region::Reed) => Some((crate::residents::FERRY, 2.4)),
        Scene::Field(Region::Gorge) => Some((wild::BOSS_HOME, 15.)),
        Scene::Field(Region::Sun) => Some((wild::SUN_HOME, 15.)),
        Scene::Field(Region::Palace) => Some((wild::PALACE_HOME, 15.)),
        Scene::Field(Region::Empyrean) => Some((wild::BALANCE_HOME, 15.)),
        _ => None,
    };
    let seal = match scene {
        Scene::Field(Region::Gorge) => Some((wild::BOSS_HOME - Vec2::Y * 26., 2.5)),
        Scene::Field(Region::Sun) => Some((wild::SUN_HOME - Vec2::Y * 50., 2.5)),
        _ => None,
    };
    let origin = scene.origin().xz();
    let fixed = if let Scene::Field(r) = scene {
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
pub(super) fn exclusions(scene: Scene, mobs: &[Demon]) -> Zones {
    let mut zones = Vec::with_capacity(14);
    zones.extend(buffers(scene, mobs));
    Zones(zones)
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

    /// 修补移动目标的最后一段路点，避免追怪时频繁重跑整张 A*。
    pub(super) fn retarget(&mut self, goal: Vec2, mobs: &[Demon]) -> bool {
        if !goal.is_finite() || !open(self.scene, goal) || protected(self.scene, goal, mobs) {
            return false;
        }
        if self.path.len() >= 2
            && self.path[1].distance(goal) <= 2.0
            && clear(self.scene, self.path[1], goal, mobs)
        {
            self.goal = goal;
            self.path[0] = goal;
            return true;
        }
        false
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
    SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        let stamp = scratch.reset();
        let Scratch {
            seen,
            best,
            parent,
            pending,
            ..
        } = &mut *scratch;
        for y in -1..=1 {
            for x in -1..=1 {
                let seed = from.round().as_ivec2() + ivec2(x, y);
                let p = seed.as_vec2();
                if !safe(seed) || !permitted(from, p) || !passable(scene, from, p) {
                    continue;
                }
                let i = address(seed)?;
                seen[i] = stamp;
                best[i] = (10. * p.distance(from)).round() as u32;
                parent[i] = u16::MAX;
                let h = estimate(seed, target);
                pending.push(Reverse((best[i] + h, h, i)));
            }
        }
        while let Some(Reverse((score, h, i))) = pending.pop() {
            if seen[i] != stamp || score != best[i] + h {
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
            let hp = elevation(scene, p);
            for y in -1..=1 {
                for x in -1..=1 {
                    if x == 0 && y == 0 {
                        continue;
                    }
                    let next = cell + ivec2(x, y);
                    let Some(j) = address(next) else { continue };
                    let diagonal = x != 0 && y != 0;
                    let cost = best[i] + if diagonal { 14 } else { 10 };
                    let prev_best = if seen[j] == stamp { best[j] } else { u32::MAX };
                    if cost >= prev_best
                        || !safe(next)
                        || diagonal && (!safe(cell + ivec2(x, 0)) || !safe(cell + ivec2(0, y)))
                    {
                        continue;
                    }
                    let q = next.as_vec2();
                    // Low ramp sides may differ by less than the one-metre slope
                    // threshold but are vertical steps. Check the interior as well.
                    if hp != elevation(scene, q) && !passable(scene, p, q)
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
                    seen[j] = stamp;
                    best[j] = cost;
                    parent[j] = i as u16;
                    pending.push(Reverse((cost + h, h, j)));
                }
            }
        }
        None
    })
}

struct Scratch {
    epoch: u32,
    seen: Vec<u32>,
    best: Vec<u32>,
    parent: Vec<u16>,
    pending: BinaryHeap<Reverse<(u32, u32, usize)>>,
}

impl Scratch {
    fn new() -> Self {
        Self {
            epoch: 0,
            seen: vec![0; LEN],
            best: vec![u32::MAX; LEN],
            parent: vec![u16::MAX; LEN],
            pending: BinaryHeap::new(),
        }
    }

    fn reset(&mut self) -> u32 {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.epoch = 1;
            self.seen.fill(0);
        }
        self.pending.clear();
        self.epoch
    }
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::new(Scratch::new());
}

pub(super) fn clear(scene: Scene, from: Vec2, to: Vec2, mobs: &[Demon]) -> bool {
    passable(scene, from, to) && buffers(scene, mobs).all(|b| b.permits(from, to))
}

#[cfg(all(test, not(headless)))]
mod tests;
