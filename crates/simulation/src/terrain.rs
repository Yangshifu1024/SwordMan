//! Field regions. Coordinates are local metres east and south of each trailhead.
//! The collision plan is shared by Avian, spawn validation and ranged sight lines.
mod canyon;
mod dunes;
mod gorge;
mod ground;
mod index;
mod north;
mod pine;
mod plateau;
#[cfg(not(headless))]
mod preparation;
mod reed;
mod scenery;
mod structures;
mod sun;

use crate::{
    court::geometry::{Stonework, mm, polar},
    scene::Region,
};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::{f32::consts::TAU, sync::OnceLock};

#[cfg(not(headless))]
pub fn install(app: &mut App) {
    // Gate proximity controls rendering work only. World queries always see
    // the full collision layout, including fields never visited by this client.
    app.add_systems(Startup, colliders)
        .add_systems(Update, preparation::build);
}

fn at(x: f32, z: f32) -> Vec3 {
    vec3(x, 0., z)
}
fn y(height: f32) -> Vec3 {
    Vec3::Y * height
}

// Main track, tea terraces, the pine/ford detour and the two southern approaches.
const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 10.),
    vec2(-6., 24.),
    vec2(-17., 38.),
    vec2(-20., 50.),
    vec2(-14., 62.),
    vec2(0., 74.),
    vec2(15., 90.),
    vec2(8., 103.),
    vec2(-13., 117.),
    vec2(-25., 135.),
    vec2(-25., 145.),
];
const TEA: &[Vec2] = &[
    vec2(-20., 50.),
    vec2(-38., 46.),
    vec2(-61., 48.),
    vec2(-73., 56.),
    vec2(-68., 72.),
    vec2(-57., 89.),
    vec2(-34., 96.),
    vec2(-10., 94.),
    vec2(15., 90.),
];
const FORD: &[Vec2] = &[
    vec2(15., 90.),
    vec2(29., 83.),
    vec2(43., 85.),
    vec2(53., 104.),
    vec2(65., 128.),
    vec2(65., 145.),
];
const BRIDGE_EXIT: &[Vec2] = &[
    vec2(-25., 155.),
    vec2(-24., 165.),
    vec2(-8., 174.),
    vec2(5., 184.),
];
const FORD_EXIT: &[Vec2] = &[
    vec2(65., 155.),
    vec2(50., 166.),
    vec2(27., 178.),
    vec2(5., 184.),
];
const STATION: &[Vec2] = &[
    vec2(5., 184.),
    vec2(5., 199.),
    vec2(5., 220.),
    vec2(5., 240.),
];
pub(crate) type Route = (&'static [Vec2], f32);

// Road intersections, camp locations and map labels share local coordinates.
// Combat owns the behaviour and timers of each enemy life.
pub(crate) struct Camp {
    pub center: Vec2,
    pub level: u16,
    pub count: usize,
    pub kinds: &'static [crate::wild::Kind],
}

impl Camp {
    const fn new(
        center: Vec2,
        level: u16,
        count: usize,
        kinds: &'static [crate::wild::Kind],
    ) -> Self {
        Self {
            center,
            level,
            count,
            kinds,
        }
    }
}

struct Plan {
    roads: &'static [Route],
    stops: &'static [(&'static str, Vec2)],
    camps: &'static [Camp],
}

fn plan(region: Region) -> Option<&'static Plan> {
    match region {
        Region::Pine => Some(&pine::PLAN),
        Region::Reed => Some(&reed::PLAN),
        Region::Gorge => Some(&gorge::PLAN),
        Region::Canyon => Some(&canyon::PLAN),
        Region::Dunes => Some(&dunes::PLAN),
        Region::Sun => Some(&sun::PLAN),
        Region::Frost => Some(&north::FOREST),
        Region::Lake => Some(&north::MIRROR),
        Region::Mine => Some(&north::QUARRY),
        Region::Ridge => Some(&north::SUMMIT),
        Region::Palace => Some(&north::TEMPLE),
        Region::Skyway => Some(&plateau::SKYWAY),
        Region::Stars => Some(&plateau::STARS),
        Region::Tombs => Some(&plateau::TOMBS),
        Region::Citadel => Some(&plateau::CITADEL),
        Region::Empyrean => Some(&plateau::EMPYREAN),
        Region::Chama => None,
    }
}

pub(crate) fn camps(region: Region) -> Option<&'static [Camp]> {
    plan(region).map(|p| p.camps)
}

pub(crate) fn stops(region: Region) -> &'static [(&'static str, Vec2)] {
    plan(region).map_or(&[], |p| p.stops)
}

pub(crate) fn raised_route(region: Region) -> Option<Route> {
    match region {
        Region::Pine => Some(pine::raised_route()),
        Region::Mine => Some(north::ramp()),
        _ => None,
    }
}

pub(crate) fn routes(region: Region) -> &'static [Route] {
    if let Some(p) = plan(region) {
        p.roads
    } else {
        &[
            (MAIN, 8.8),
            (TEA, 5.),
            (FORD, 5.),
            (BRIDGE_EXIT, 8.8),
            (FORD_EXIT, 5.),
            (STATION, 8.8),
        ]
    }
}

fn road_distance(region: Region, p: Vec2) -> f32 {
    let mut nearest = f32::INFINITY;
    for &(track, width) in routes(region) {
        for pair in track.windows(2) {
            let d = pair[1] - pair[0];
            let t = ((p - pair[0]).dot(d) / d.length_squared()).clamp(0., 1.);
            nearest = nearest.min(p.distance(pair[0] + t * d) - width * 0.5);
        }
    }
    nearest
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Water,
    Pine,
    Gold,
    Rock,
    Tea,
    Terrace,
    Steps,
    Cart,
    Shed,
    Flag,
    Wall,
    Kiln,
    Crystal,
    Tablet,
    Horse,
    Pillar,
    Ferry,
    Reeds,
    Stone,
    Cargo,
    Arch,
    Cliff,
    Timber,
    RampUp,
    Deck,
    RampDown,
    Railing,
    Palm,
    Sluice,
    SunColumn,
    WaterJar,
    SnowFir,
    IceShard,
    Brazier,
    MineLift,
    BronzeBells,
    Watchtower,
}
use Kind::*;

#[derive(Clone, Copy)]
struct Lot {
    kind: Kind,
    center: Vec2,
    size: Vec2,
    height: f32,
}

impl Lot {
    fn raised_path(self) -> bool {
        matches!(self.kind, RampUp | Deck | RampDown)
    }

    fn contains(&self, p: Vec2, margin: f32) -> bool {
        (p - self.center)
            .abs()
            .cmple(self.size * 0.5 + Vec2::splat(margin))
            .all()
    }

    fn blocks_shot(&self, from: Vec2, to: Vec2) -> bool {
        if self.height < 1.15 || self.kind == Water {
            return false;
        }
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for axis in 0..2 {
            let half = self.size[axis] * 0.5;
            let a = self.center[axis] - from[axis];
            let d = to[axis] - from[axis];
            if d.abs() < 0.00001 {
                if a.abs() > half {
                    return false;
                }
            } else {
                let (u, v) = ((a - half) / d, (a + half) / d);
                lo = lo.max(u.min(v));
                hi = hi.min(u.max(v));
            }
        }
        lo <= hi
    }
}

// East-west channels use the same two openings for Avian, navigation,
// surface drawing and the limits of each bank's encounters.
#[derive(Clone, Copy)]
struct Channel {
    north: f32,
    south: f32,
    bridge: (f32, f32),
    ford: (f32, f32),
}

fn channel(region: Region) -> Option<Channel> {
    match region {
        Region::Chama => Some(Channel {
            north: 145.,
            south: 155.,
            bridge: (-25., 9.),
            ford: (65., 6.),
        }),
        Region::Reed => Some(reed::RIVER),
        Region::Lake => Some(north::MELT),
        Region::Skyway | Region::Stars | Region::Empyrean => Some(plateau::GAP),
        _ => None,
    }
}

pub(crate) fn water(region: Region, local: Vec2) -> bool {
    region
        .geometry()
        .waters
        .iter()
        .any(|lot| lot.contains(local, 0.))
}

pub(crate) fn crossing(region: Region, local: Vec2) -> bool {
    channel(region).is_some_and(|river| {
        (river.north..=river.south).contains(&local.y)
            && [river.bridge, river.ford]
                .iter()
                .any(|&(x, width)| (local.x - x).abs() < width * 0.5)
    })
}

pub(crate) fn same_bank(region: Region, home: Vec2, local: Vec2) -> bool {
    let Some(river) = channel(region) else {
        return true;
    };
    (home.y < river.north && local.y < river.north - 1.)
        || (home.y > river.south && local.y > river.south + 1.)
}

pub(crate) fn perch(region: Region, local: Vec2) -> bool {
    region == Region::Canyon && canyon::perch(local)
}

// Leave the boss courts and the two sentry sight lines unobstructed.
fn clearing(region: Region, p: Vec2) -> bool {
    match region {
        Region::Gorge => gorge::clearing(p),
        Region::Sun => sun::clearing(p),
        Region::Palace => p.distance_squared(crate::wild::PALACE_HOME) < 24. * 24.,
        Region::Empyrean => p.distance_squared(crate::wild::BALANCE_HOME) < 24. * 24.,
        Region::Canyon => canyon::firing_lane(p),
        _ => false,
    }
}

fn landmarks(region: Region) -> Vec<Lot> {
    let mut lots = Vec::new();
    let mut add = |kind, x, z, w, d, height| {
        lots.push(Lot {
            kind,
            center: vec2(x, z),
            size: vec2(w, d),
            height,
        });
    };
    for side in [-1., 1.] {
        add(Pillar, 4.8 * side, 2., 0.62, 0.62, 3.8);
        add(Flag, 5.7 * side, 10., 0.28, 0.28, 3.);
    }
    if let Some(river) = channel(region) {
        let (bridge, span) = river.bridge;
        let (ford, width) = river.ford;
        for (west, east) in [
            (-105., bridge - span * 0.5),
            (bridge + span * 0.5, ford - width * 0.5),
            (ford + width * 0.5, 105.),
        ] {
            add(
                Water,
                (west + east) * 0.5,
                (river.north + river.south) * 0.5,
                east - west,
                river.south - river.north,
                10.,
            );
        }
    }
    match region {
        Region::Chama => {
            add(Cart, -14.4, 49., 2.2, 3.1, 1.8);
            add(Gold, -12.7, 47.8, 0.72, 0.72, 4.8);
            add(Stone, -25.7, 45.8, 1.5, 1.2, 0.9);
            add(Arch, -29., 42.2, 4.8, 0.66, 3.7);
            add(Cargo, -15.7, 51., 0.9, 0.9, 0.85);
            add(Cargo, -30., 136., 1.5, 1.5, 1.3);
            for i in 0..3 {
                add(
                    Tea,
                    -30. - i as f32 * 0.5,
                    51. + i as f32 * 1.9,
                    7.,
                    1.4,
                    0.8,
                );
            }
            for i in 0..3 {
                for x in [-57., -46.] {
                    add(Tea, x, 63. + i as f32 * 6., 8., 2.2, 0.8);
                }
            }
            add(Terrace, -81., 72., 9., 7., 2.1);
            add(Steps, -81., 65., 3., 7., 2.1);
            add(Shed, 22., 92., 4.8, 4., 3.);
            add(Horse, 21., 96., 1., 2.1, 1.7);
            add(Cargo, 18.5, 94., 1.5, 1.5, 1.3);
            add(Flag, -20., 141., 0.25, 0.25, 3.1);
            add(Cart, 69.5, 137., 2.2, 3.1, 1.8);
            for sign in [-1., 1.] {
                add(Shed, 5. + 17. * sign, 199., 5.5, 13., 3.7);
                for z in [186., 212.] {
                    add(Wall, 5. + 10.5 * sign, z, 12., 0.55, 1.75);
                    add(Flag, 5. + 4.7 * sign, z - 0.8, 0.28, 0.28, 3.6);
                }
                add(Horse, 5. + 3.6 * sign, 219., 1., 2.1, 1.7);
            }
            add(Shed, -4.5, 218., 7., 5., 3.3);
        }
        Region::Pine => pine::landmarks(&mut add),
        Region::Reed => reed::landmarks(&mut add),
        Region::Gorge => gorge::landmarks(&mut add),
        Region::Canyon => canyon::landmarks(&mut add),
        Region::Dunes => dunes::landmarks(&mut add),
        Region::Sun => sun::landmarks(&mut add),
        Region::Skyway | Region::Stars | Region::Tombs | Region::Citadel | Region::Empyrean => {
            plateau::landmarks(region, &mut add);
            return lots;
        }
        Region::Frost | Region::Lake | Region::Mine | Region::Ridge | Region::Palace => {
            north::landmarks(region, &mut add)
        }
    }
    // A reproducible field layout shared by graphics and headless worlds.
    // Keep adjoining clearings and the forks themselves open for combat.
    let mut seed = 19421_u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    for row in 0..22 {
        for col in 0..19 {
            let center = vec2(
                -99. + col as f32 * 11. + rand() * 6.,
                2. + row as f32 * 11. + rand() * 6.,
            );
            if road_distance(region, center) < 3.6
                || lots.iter().any(|p| p.contains(center, 3.5))
                || clearing(region, center)
                || region == Region::Chama
                    && ((center.y - 150.).abs() < 10.
                        || (center - vec2(5., 201.)).abs().cmplt(vec2(21., 26.)).all())
            {
                continue;
            }
            let r = rand();
            let (kind, span, height) = match region {
                Region::Pine if r < 0.82 => (Pine, 0.65, 4. + rand() * 3.),
                Region::Reed if r < 0.55 => (Reeds, 1.7, 0.85),
                Region::Gorge if r < 0.64 => (Rock, 3.4, 4. + rand() * 4.),
                Region::Canyon if r < 0.79 => (Cliff, 3.1, 2.3 + rand() * 4.8),
                Region::Canyon => (Gold, 0.59, 3.9 + rand()),
                Region::Dunes if r < 0.18 => (Cliff, 4.8, 1.3 + rand() * 1.6),
                Region::Dunes if r < 0.41 => (Cliff, 2.9, 0.82 + rand() * 0.54),
                Region::Dunes => continue,
                Region::Sun if r < 0.22 => (SunColumn, 1.64, 1.4 + rand() * 4.2),
                Region::Sun if r < 0.74 => (Cliff, mm(3140), 1.2 + rand() * 2.2),
                Region::Sun => continue,
                Region::Frost if r < 0.70 => (SnowFir, 0.76, 4.4 + rand() * 3.),
                Region::Frost if r < 0.88 => (Cliff, 2.1, 0.9 + rand() * 1.7),
                Region::Lake if r < 0.12 => (Reeds, 1.2, 0.85),
                Region::Lake if r < 0.29 => (IceShard, 1.5, 1.3 + rand() * 1.7),
                Region::Lake if r < 0.41 => (SnowFir, 0.63, 4.2 + rand() * 1.1),
                Region::Mine if r < 0.52 => (Cliff, 3.4, 2.3 + rand() * 4.),
                Region::Mine if r < 0.65 => (IceShard, 1.6, 1.2 + rand()),
                Region::Ridge if r < 0.45 => (Cliff, 3.5, 2.7 + rand() * 4.),
                Region::Ridge if r < 0.58 => (SnowFir, 0.8, 4.2 + rand()),
                Region::Palace if r < 0.26 => (IceShard, 1.6, 2.1 + rand() * 1.7),
                Region::Frost | Region::Lake | Region::Mine | Region::Ridge | Region::Palace => {
                    continue;
                }
                _ if r < 0.4 => (Rock, 2.8, 1.1 + rand() * 2.),
                _ if r > 0.88 => (Gold, 0.52, 4.2 + rand()),
                _ => (Pine, 0.62, 3.8 + rand() * 2.3),
            };
            lots.push(Lot {
                kind,
                center,
                size: Vec2::splat(span),
                height,
            });
        }
    }
    lots
}

struct Geometry {
    index: index::Index,
    lots: Vec<Lot>,
    surfaces: Vec<Lot>,
    waters: Vec<Lot>,
}

// Foot shadows and ground telegraphs only need the handful of elevated
// surfaces. Do not scan every tree in the region for each marker.
pub(crate) fn height(region: Region, local: Vec2) -> f32 {
    for surface in &region.geometry().surfaces {
        if surface.contains(local, 0.) {
            let along = (local.y - surface.center.y) / surface.size.y;
            return surface.height
                * match surface.kind {
                    Steps | RampUp => 0.5 + along,
                    RampDown => 0.5 - along,
                    _ => 1.,
                };
        }
    }
    0.
}

impl Region {
    fn geometry(self) -> &'static Geometry {
        static MAPS: [OnceLock<Geometry>; Region::ALL.len()] =
            [const { OnceLock::new() }; Region::ALL.len()];
        // Region::ALL is in travel order, which need not be enum order.
        MAPS[self as usize].get_or_init(|| {
            let lots = landmarks(self);
            let surfaces = lots
                .iter()
                .copied()
                .filter(|lot| lot.raised_path() || matches!(lot.kind, Steps | Terrace))
                .collect();
            let waters = lots
                .iter()
                .copied()
                .filter(|lot| lot.kind == Water)
                .collect();
            Geometry {
                index: index::Index::new(&lots),
                lots,
                surfaces,
                waters,
            }
        })
    }

    fn lots(self) -> &'static [Lot] {
        &self.geometry().lots
    }

    fn open(self, local: Vec2, on_ground: bool) -> bool {
        local.x.abs() <= 104.5
            && (0.5..=239.5).contains(&local.y)
            && !self.geometry().occupied(local, on_ground)
    }

    pub fn walkable(self, local: Vec2) -> bool {
        self.open(local, false)
    }

    // The sentries stand on level stone. No spawns on inclines or bridges.
    pub(crate) fn spawnable(self, local: Vec2) -> bool {
        self.open(local, !perch(self, local))
    }

    pub fn clear_line(self, from: Vec2, to: Vec2) -> bool {
        // Ignore the shooter's own platform. A player on level ground cannot
        // shoot through a platform, or through the canyon walls on either side.
        let raised = perch(self, from) || perch(self, to);
        !self.geometry().blocked(from, to, raised)
    }
}

pub fn colliders(mut cmd: Commands) {
    for region in Region::ALL {
        let mut parts = vec![(
            vec3(0., -0.5, 120.),
            Quat::IDENTITY,
            Collider::cuboid(210., 1., 240.),
        )];
        for sign in [-1., 1.] {
            parts.push((
                vec3(sign * 105.5, 4., 120.),
                Quat::IDENTITY,
                Collider::cuboid(1., 10., 242.),
            ));
            parts.push((
                vec3(0., 4., 120. + sign * 120.5),
                Quat::IDENTITY,
                Collider::cuboid(210., 10., 1.),
            ));
        }
        for l in region.lots().iter().filter(|l| l.height > 0.) {
            let p = at(l.center.x, l.center.y) + y(l.height * 0.5);
            let (w, d) = (l.size.x, l.size.y);
            if matches!(l.kind, Steps | RampUp | RampDown) {
                // A continuous incline under the planks or stair treads.
                let sign = if l.kind == RampDown { 1. } else { -1. };
                let rot = Quat::from_rotation_x(sign * (l.height / d).atan());
                // Fill the tall ramp down to the ground so a side approach
                // cannot slide the capsule underneath the sloping surface.
                let depth = if l.kind == Steps { 0.2 } else { l.height + 0.2 };
                parts.push((
                    p - rot * y(depth * 0.5),
                    rot,
                    Collider::cuboid(w, depth, d.hypot(l.height)),
                ));
            } else {
                parts.push((p, Quat::IDENTITY, Collider::cuboid(w, l.height, d)));
            }
        }
        cmd.spawn((
            RigidBody::Static,
            Collider::compound(parts),
            Transform::from_translation(region.origin()),
        ));
    }
}

#[cfg(all(test, not(headless)))]
mod tests {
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
        let [bridge, ford, channel, steps] = runners.map(|entity| {
            app.world().get::<Hero>(entity).unwrap().feet(1.) - Region::Chama.origin()
        });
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
}
