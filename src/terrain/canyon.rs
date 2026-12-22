//! Chixia's west road. Two stone ramps give the caravan ambushers a firing
//! position above the dry channel. Both positions have a low bypass.
use super::{Camp, Kind, Kind::*, Lot, Plan, Stonework, TAU, at, polar, y};
use crate::wild::Kind::{CliffBlade, CliffChief, CliffDart};
use bevy::prelude::*;

const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 14.),
    vec2(-6., 38.),
    vec2(-32., 64.),
    vec2(-32., 88.),
    vec2(-32., 107.),
    vec2(-11., 128.),
    vec2(12., 128.),
    vec2(34., 128.),
    vec2(34., 151.),
    vec2(34., 174.),
    vec2(6., 202.),
    vec2(6., 222.),
    vec2(6., 240.),
];
const PACK: &[Vec2] = &[
    MAIN[3],
    vec2(-64., 64.),
    vec2(-78., 78.),
    vec2(-78., 101.),
    vec2(-58., 121.),
    vec2(-46., 121.),
    MAIN[5],
];
const CUT: &[Vec2] = &[
    MAIN[2],
    vec2(20., 38.),
    vec2(44., 62.),
    vec2(44., 92.),
    vec2(34., 102.),
    MAIN[8],
];
const WASH: &[Vec2] = &[
    MAIN[8],
    vec2(67., 128.),
    vec2(78., 139.),
    vec2(78., 163.),
    vec2(67., 174.),
    MAIN[10],
];

const TOWERS: [Vec2; 2] = [MAIN[4], MAIN[9]];
const TOP: f32 = 1.4;
const WIDTH: f32 = 12.;
const RAMP: f32 = 7.;

pub(super) fn perch(p: Vec2) -> bool {
    TOWERS
        .iter()
        .any(|center| (p - *center).abs().max_element() <= WIDTH * 0.5)
}

pub(super) fn firing_lane(p: Vec2) -> bool {
    TOWERS
        .iter()
        .any(|center| (p - *center).abs().cmple(vec2(12., 8.)).all())
}

pub(super) const PLAN: Plan = Plan {
    roads: &[(MAIN, 7.2), (PACK, 5.), (CUT, 5.), (WASH, 5.4)],
    stops: &[
        ("赤霞城", vec2(0., 9.)),
        ("覆车坡", MAIN[2]),
        ("驮队货场", PACK[1]),
        ("断水渠", CUT[2]),
        ("西崖哨", TOWERS[0]),
        ("砂壁隘", MAIN[6]),
        ("东崖哨", TOWERS[1]),
        ("枯河滩", WASH[3]),
        ("断辕寨", MAIN[11]),
        (CliffChief.name(), MAIN[12]),
    ],
    camps: &[
        Camp::new(MAIN[2], 51, 3, &[CliffBlade]),
        Camp::new(CUT[1], 52, 4, &[CliffBlade]),
        Camp::new(MAIN[3], 53, 4, &[CliffBlade]),
        Camp::new(PACK[1], 54, 4, &[CliffBlade]),
        Camp::new(CUT[2], 55, 5, &[CliffBlade]),
        Camp::new(TOWERS[0], 56, 3, &[CliffDart]),
        Camp::new(PACK[3], 57, 5, &[CliffBlade]),
        Camp::new(MAIN[5], 58, 5, &[CliffBlade]),
        Camp::new(CUT[3], 59, 5, &[CliffBlade]),
        Camp::new(MAIN[6], 60, 6, &[CliffBlade]),
        Camp::new(MAIN[7], 61, 5, &[CliffBlade]),
        Camp::new(MAIN[8], 62, 5, &[CliffBlade]),
        Camp::new(WASH[1], 63, 5, &[CliffBlade]),
        Camp::new(TOWERS[1], 64, 4, &[CliffDart]),
        Camp::new(WASH[3], 65, 6, &[CliffBlade]),
        Camp::new(MAIN[10], 66, 6, &[CliffBlade]),
        Camp::new(MAIN[11], 68, 7, &[CliffBlade]),
        Camp::new(MAIN[12], 70, 1, &[CliffChief]),
    ],
};

pub(super) fn landmarks(mut add: impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    for p in TOWERS {
        add(Deck, p.x, p.y, WIDTH, WIDTH, TOP);
        for sign in [-1., 1.] {
            add(
                if sign < 0. { RampUp } else { RampDown },
                p.x,
                p.y + sign * (WIDTH + RAMP) * 0.5,
                WIDTH,
                RAMP,
                TOP,
            );
            for end in [-1., 1.] {
                add(Flag, p.x + sign * 6.65, p.y + end * 5.8, 0.26, 0.26, 3.7);
            }
        }
    }
    // Deliberate gaps at the foot of each sentry post. The stone faces
    // frame the shots without blocking either of the horizontal sight lines.
    for (x, z, w, d, h) in [
        (-13., 16., 10., 15., 6.3),
        (10., 19., 10., 20., 8.1),
        (-21., 32., 9., 15., 8.1),
        (-5., 52., 9., 9., 4.8),
        (-32., 43., 11., 14., 6.9),
        (-50., 50., 19., 9., 8.2),
        (-68., 83., 9., 13., 5.8),
        (-89., 91., 10., 28., 8.5),
        (-59., 104., 11., 13., 6.2),
        (-46., 88., 8., 34., 8.3),
        (-19., 90., 7., 29., 6.6),
        (7., 98., 25., 26., 7.2),
        (-35., 136., 12., 13., 8.),
        (-11., 141., 18., 12., 6.),
        (12., 140., 23., 10., 6.4),
        (7., 117., 28., 10., 5.6),
        (22., 64., 13., 23., 6.1),
        (50., 47., 13., 8., 8.6),
        (56., 78., 11., 23., 8.1),
        (51., 110., 18., 13., 5.7),
        (20., 154., 8., 17., 6.2),
        (48., 151., 8., 33., 7.9),
        (62., 151., 14., 14., 6.4),
        (88., 150., 8., 24., 5.8),
        (44., 187., 23., 9., 9.3),
        (2., 178., 18., 19., 6.6),
        (-11., 203., 10., 22., 8.6),
        (23., 209., 9., 22., 8.1),
        (-11., 225., 12., 19., 6.6),
        (23., 228., 12., 15., 7.4),
    ] {
        add(Cliff, x, z, w, d, h);
    }
    for (x, z) in [
        (-12., 36.),
        (-16., 41.),
        (-60., 59.),
        (-69., 59.),
        (27., 122.),
        (13., 205.),
    ] {
        add(Cart, x, z, 2.2, 3.1, 1.8);
        add(Cargo, x + 1.7, z - 1., 1., 1., 0.94);
        add(WaterJar, x + 1.83, z + 0.72, 1.1, 1.1, 1.3);
    }
    for (x, z) in [(-62., 70.), (-58., 70.), (39., 65.), (38., 69.), (0., 205.)] {
        add(WaterJar, x, z, 1.25, 1.25, 1.64);
        add(Cargo, x - 1.4, z + 0.1, 1.1, 1.1, 0.95);
    }
    for (x, z) in [
        (-65., 54.),
        (-54., 72.),
        (54., 97.),
        (72., 159.),
        (-2., 222.),
        (14., 222.),
    ] {
        add(Shed, x, z, 5., 5., 3.5);
    }
    for side in [-1., 1.] {
        add(Wall, 6. + side * 9., 212., 8., 0.72, 2.4);
        add(Pillar, 6. + side * 4.6, 212., 0.85, 0.85, 4.9);
        add(Flag, 6. + side * 5.1, 210., 0.32, 0.32, 3.8);
        add(Flag, 6. + side * 5.1, 230., 0.32, 0.32, 3.8);
        add(Pillar, 6. + side * 6., 227., 0.8, 0.8, 4.5);
    }
}

// Parallel stone tiers follow the collision plane, including the two joints.
// Horizontal colour bands on the exposed sides mark the height difference.
pub(super) fn platform(s: &mut Stonework, p: Vec3, lot: Lot) {
    let (w, d, h) = (lot.size.x, lot.size.y, lot.height);
    let point = |x: f32, t: f32| {
        let lift = match lot.kind {
            RampUp => t,
            RampDown => 1. - t,
            _ => 1.,
        };
        p + vec3(x, h * lift - 0.005, d * (t - 0.5))
    };
    let rows = d as usize;
    for j in 0..rows {
        let a = j as f32 / rows as f32;
        let b = (j + 1) as f32 / rows as f32;
        for i in 0..8 {
            let left = w * (i as f32 / 8. - 0.5);
            let right = left + w / 8.;
            let shade = if i == 0 || i == 7 {
                [0xd8a058, 0xe4ae69][j % 2]
            } else {
                [0xb96342, 0xc97647, 0xc16b40, 0xca734a][(i * 3 + j * 7 + j / 2) % 4]
            };
            s.quad(
                [
                    point(left, a),
                    point(left, b),
                    point(right, b),
                    point(right, a),
                ],
                1.,
                shade,
            );
        }
    }
    for sign in [-1., 1.] {
        let (a, b) = (point(sign * w * 0.5, 0.), point(sign * w * 0.5, 1.));
        let at_level = |x: Vec3, r: f32| vec3(x.x, -0.17 + (x.y + 0.17) * r, x.z);
        for (low, high, c) in [
            (0., 0.4, 0x823c2d),
            (0.4, 0.47, 0xe19253),
            (0.47, 0.85, 0xa95437),
            (0.85, 1., 0xd58a4c),
        ] {
            s.quad(
                [
                    at_level(a, low),
                    at_level(a, high),
                    at_level(b, high),
                    at_level(b, low),
                ],
                sign,
                c,
            );
        }
        for (x, width, c) in [
            (5.69, 0.11, 0x673125),
            (4.72, 0.08, 0x89452a),
            (4.49, 0.12, 0xeac373),
        ] {
            let tile = |dx: f32, t: f32| point(sign * (x + dx), t) + y(0.004);
            s.quad(
                [tile(0., 0.), tile(0., 1.), tile(width, 1.), tile(width, 0.)],
                sign,
                c,
            );
        }
    }
    if lot.kind == Deck {
        s.ring(p + y(h), 3.92, 0.12, 24, 0x8b3c2d);
        s.ring(p + y(h), 3.69, 0.06, 24, 0xdf9950);
        for i in 0..12 {
            let u = polar(TAU * i as f32 / 12.);
            let v = vec3(-u.z, 0., u.x) * 0.37;
            let q = p + y(h) + u * 3.49;
            s.up([q - v, q + v, q - u * 0.63], 0xe3a963);
        }
    }
}

pub(super) fn vessel(s: &mut Stonework, p: Vec3, h: f32) {
    for (base, top, r, end, c) in [
        (-0.08, 0.19, 0.22, 0.35, 0x784530),
        (0.19, 0.23, 0.37, 0.38, 0xdfa665),
        (0.23, 0.65, 0.37, 0.34, 0x2c546a),
        (0.65, 0.7, 0.35, 0.33, 0xd9984b),
        (0.7, 0.87, 0.31, 0.16, 0x487885),
        (0.87, 0.96, 0.16, 0.17, 0x875333),
        (0.96, 1., 0.2, 0.2, 0xf4b461),
        (1., 1.003, 0.15, 0.15, 0x192835),
    ] {
        s.taper(p + y(h * base), p + y(h * top), h * r, h * end, 10, c);
    }
}

pub(super) fn ground(s: &mut Stonework) {
    // Splinters lead from the overturned cart to the transport yard.
    for center in [at(-12., 36.), at(-60., 59.), at(13., 205.)] {
        for i in 0..42 {
            let dir = polar(TAU * s.random());
            let p = center + dir * (1.1 + 3.8 * s.random()) - y(0.019);
            let t = polar(TAU * s.random()) * (0.12 + 0.64 * s.random());
            let n = at(t.z, -t.x) * 0.15;
            s.up(
                [p - t - n, p + t, p - t + n],
                [0x80402a, 0xbf7c47, 0xedba78][i % 3],
            );
        }
    }
    // A pair of dry aqueduct gutters, their blue glaze cracked by the sun.
    for j in 0..12 {
        let base = at(35., 59. + j as f32 * 1.6) - y(0.057);
        s.block(base, vec3(2.3, 0.093, 1.57), 0x805140);
        for side in [-1., 1.] {
            s.block(base + at(1.05 * side, 0.), vec3(0.25, 0.22, 1.56), 0xe8a867);
        }
        if j % 4 != 0 {
            s.block(
                base + y(0.052),
                vec3(1.81, 0.01, 1.51),
                [0x407f83, 0x466a64][j % 2],
            );
        }
    }
}

#[cfg(test)]
mod tests {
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
}
