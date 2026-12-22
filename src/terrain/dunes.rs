//! Liúshā. Water, palms and ridgelines break the charges across the open
//! sands. The short caravan loop stays clear of the roving camp at the end.
use super::{Camp, Kind, Kind::*, Plan, Stonework, at, polar, y};
use crate::wild::Kind::{Blowgun, DuneChief, SandRam};
use bevy::prelude::*;

const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 14.),
    vec2(-6., 38.),
    vec2(18., 62.),
    vec2(18., 89.),
    vec2(-7., 114.),
    vec2(-37., 114.),
    vec2(-53., 130.),
    vec2(-53., 154.),
    vec2(-28., 179.),
    vec2(6., 179.),
    vec2(6., 201.),
    vec2(6., 222.),
    vec2(6., 240.),
];
const EAST: &[Vec2] = &[
    MAIN[3],
    vec2(51., 62.),
    vec2(72., 83.),
    vec2(72., 110.),
    vec2(44., 138.),
    vec2(44., 163.),
    vec2(28., 179.),
    MAIN[10],
];
const WEST: &[Vec2] = &[
    MAIN[2],
    vec2(-42., 38.),
    vec2(-68., 64.),
    vec2(-68., 94.),
    vec2(-48., 114.),
    MAIN[6],
];
const SUPPLY: &[Vec2] = &[MAIN[5], vec2(-7., 137.), vec2(6., 150.), MAIN[10]];
const OASES: [Vec2; 2] = [vec2(43., 96.), vec2(-34., 80.)];
// Five shelves share their outlines with the colliders and the map.
const SHELVES: [(f32, f32, f32); 5] = [
    (-11., -2., 20.),
    (-5.5, 0., 29.),
    (0., 0., 33.),
    (5.5, 1., 31.),
    (11., 2., 20.),
];

pub(super) const PLAN: Plan = Plan {
    roads: &[(MAIN, 8.), (EAST, 5.8), (WEST, 5.8), (SUPPLY, 5.)],
    stops: &[
        ("赤霞城", vec2(0., 9.)),
        ("沙图驿", MAIN[2]),
        ("骆铃坡", MAIN[3]),
        ("流沙脊", WEST[2]),
        ("东绿洲", MAIN[4]),
        ("西绿洲", MAIN[6]),
        ("井绳道", SUPPLY[2]),
        ("避风湾", MAIN[9]),
        ("流沙营", MAIN[11]),
        (DuneChief.name(), MAIN[12]),
    ],
    camps: &[
        Camp::new(MAIN[2], 65, 3, &[SandRam]),
        Camp::new(WEST[1], 66, 4, &[SandRam, Blowgun]),
        Camp::new(MAIN[3], 67, 4, &[SandRam, SandRam, Blowgun]),
        Camp::new(EAST[1], 68, 4, &[Blowgun, SandRam]),
        Camp::new(WEST[2], 69, 4, &[SandRam]),
        Camp::new(MAIN[4], 70, 5, &[Blowgun, SandRam, Blowgun]),
        Camp::new(EAST[2], 71, 5, &[Blowgun, SandRam]),
        Camp::new(MAIN[5], 72, 5, &[SandRam, Blowgun]),
        Camp::new(WEST[3], 73, 5, &[SandRam, Blowgun, SandRam]),
        Camp::new(MAIN[6], 74, 5, &[Blowgun, SandRam, Blowgun]),
        Camp::new(EAST[3], 75, 5, &[Blowgun, SandRam]),
        Camp::new(MAIN[7], 76, 5, &[SandRam, SandRam, Blowgun]),
        Camp::new(EAST[4], 77, 5, &[SandRam, Blowgun]),
        Camp::new(MAIN[8], 78, 5, &[SandRam, SandRam, Blowgun]),
        Camp::new(MAIN[9], 79, 5, &[Blowgun, SandRam, Blowgun]),
        Camp::new(EAST[5], 80, 5, &[Blowgun, SandRam]),
        Camp::new(MAIN[10], 81, 5, &[SandRam, Blowgun]),
        Camp::new(MAIN[11], 83, 6, &[SandRam, Blowgun, Blowgun]),
        Camp::new(MAIN[12], 85, 1, &[DuneChief]),
    ],
};

pub(super) fn landmarks(mut add: impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    for center in OASES {
        for (z, x, w) in SHELVES {
            add(Water, center.x + x, center.y + z, w, 5.5, 10.);
        }
        for (x, z, h) in [
            (-18.5, -2.2, 4.7),
            (-18., 4., 6.3),
            (-13., 11., 5.3),
            (-4., 16., 4.2),
            (7., 16., 5.8),
            (16., 9., 5.4),
            (19., -3., 6.2),
            (14., -10., 5.2),
            (8., -16., 4.3),
            (-6., -17., 5.8),
        ] {
            add(Palm, center.x + x, center.y + z, 0.82, 0.82, h);
        }
    }
    for (x, z, w, d, h) in [
        (-13., 19., 8., 16., 2.5),
        (14., 23., 18., 12., 3.1),
        (-37., 25., 24., 10., 3.4),
        (23., 43., 15., 14., 3.2),
        (-64., 39., 9., 17., 2.2),
        (-35., 51., 23., 8., 1.5),
        (60., 43., 21., 14., 3.8),
        (80., 64., 16., 10., 2.4),
        (-78., 80., 8., 40., 4.4),
        (-5., 74., 18., 12., 3.5),
        (-4., 93., 15., 8., 1.9),
        (0., 60., 8., 8., 1.6),
        (85., 95., 10., 38., 3.9),
        (-25., 129., 19., 10., 3.8),
        (37., 123., 21., 9., 2.9),
        (59., 148., 12., 20., 3.8),
        (-67., 148., 15., 32., 3.3),
        (-39., 145., 13., 7., 2.4),
        (-16., 154., 20., 16., 2.8),
        (21., 151., 13., 26., 2.7),
        (34., 194., 26., 10., 3.5),
        (-27., 198., 26., 10., 3.9),
        (-11., 216., 10., 22., 3.4),
        (23., 220., 10., 28., 3.6),
    ] {
        add(Cliff, x, z, w, d, h);
    }
    // Blue canopies mark both inns and the stopping place at the wells.
    for (x, z) in [
        (-15., 31.),
        (28., 54.),
        (-35., 105.),
        (-22., 169.),
        (14., 202.),
        (-2., 225.),
        (14., 225.),
    ] {
        add(Shed, x, z, 5.6, 4.3, 3.54);
        add(WaterJar, x + 1.8, z + 3.15, 1.21, 1.21, 1.5);
        add(WaterJar, x + 0.31, z + 3.38, 1.08, 1.08, 1.26);
    }
    for (x, z) in [
        (1., 31.),
        (10., 64.),
        (8., 88.),
        (-27., 109.),
        (-13., 141.),
        (12., 157.),
        (-3., 199.),
    ] {
        add(Flag, x, z, 0.33, 0.33, 3.6);
        add(Pillar, x + 1.36, z, 0.72, 0.72, 3.);
    }
    for (x, z) in [
        (-4., 146.),
        (11., 138.),
        (0., 161.),
        (13., 164.),
        (-35., 179.),
        (-2., 205.),
        (12., 213.),
    ] {
        add(Palm, x, z, 0.84, 0.84, 5.4);
    }
}

pub(super) fn ridge(s: &mut Stonework, p: Vec3, w: f32, d: f32, h: f32) {
    // A steep slip face and a longer lee skirt. The crest bends with the
    // prevailing wind; no neighbouring dune reuses the same straight edge.
    let section = |u: f32| {
        let x = u * w * 0.5;
        let crest = (1. - u * u * 0.98) * (0.89 + 0.11 * (u * 7. + p.z).sin());
        let v = (p.x * 0.5 + p.z * 0.33 + u * 3.5).sin() * 0.06;
        [
            (-0.5, -0.13),
            (-0.24, 0.24),
            (v + 0.04, 0.83),
            (v + 0.1, 1.),
            (v + 0.15, 0.95),
            (0.38, 0.27),
            (0.5, -0.13),
        ]
        .map(|(z, lift)| {
            p + vec3(
                x,
                lift * crest * h - 0.065,
                d * (z * (1. - u * u * 0.54) + v * 0.49),
            )
        })
    };
    let mut prev = section(-1.);
    for i in 1..=12 {
        let next = section(i as f32 / 6. - 1.);
        for (j, c) in [0xd39c50, 0xe0a45a, 0xefbe71, 0xf9d58a, 0xc1854a, 0xce9553]
            .into_iter()
            .enumerate()
        {
            s.quad([prev[j], prev[j + 1], next[j + 1], next[j]], 1., c);
        }
        prev = next;
    }
}

pub(super) fn palm(s: &mut Stonework, p: Vec3, h: f32) {
    let lean = polar(p.x * 1.3 + p.z * 1.6);
    let trunk = |u: f32| p + y(h * u * 0.83 - 0.12) + lean * 0.28 * (u * 3.).sin();
    for i in 0..13 {
        let (a, b) = (i as f32 / 13., (i + 1) as f32 / 13.);
        let r = 0.34 - 0.15 * a;
        s.taper(
            trunk(a),
            trunk(b),
            r,
            r + 0.052,
            7,
            [0x87532b, 0x935b2a, 0x83502d][i % 3],
        );
    }
    let q = trunk(1.);
    for i in 0..13 {
        let dir = polar(i as f32 * 2.4 + p.x);
        let reach = h * (0.37 - 0.015 * i as f32);
        let right = at(dir.z, -dir.x);
        let blade =
            |t: f32| q + dir * (reach * t) + y(h * t * (0.53 + 0.024 * i as f32 - 0.64 * t));
        for j in 0..6 {
            let a = j as f32 / 6.;
            let b = (j + 1) as f32 / 6.;
            let (start, end) = (blade(a), blade(b));
            let wing = right * ((a * std::f32::consts::PI).sin() * 0.28 + 0.09);
            for sign in [-1., 1.] {
                let k = start + wing * sign - y(0.14);
                let l = end + wing * sign * 0.72 - y(0.17);
                s.up([start, end, k], [0x3c6d45, 0x548048, 0x739847][i % 3]);
                s.up([k, end, l], [0x628346, 0x72964a, 0x99ab4c][j % 3]);
            }
        }
        if i % 3 == 0 {
            s.crown(
                q - y(0.35) + dir * 0.29,
                0.28,
                [0x733826, 0x974727, 0xcc7933],
            );
        }
    }
}

pub(super) fn pool(s: &mut Stonework, p: Vec3, w: f32, d: f32) {
    let (u, v) = (at(w * 0.5, 0.), at(0., d * 0.5));
    let p = p - y(0.071);
    s.quad([p - u - v, p - u + v, p + u + v, p + u - v], 1., 0x55b69f);
    // The centre shelf carries the deeper water. Taper both contours inside
    // the collision outline instead of changing hue at every straight seam.
    if w == SHELVES[2].2 {
        let q = p + y(0.006);
        let edge = |i: usize, scale: f32| {
            let a = std::f32::consts::TAU * i as f32 / 48.;
            let k = scale * (0.94 + 0.04 * (5. * a + p.z).sin() + 0.02 * (8. * a).cos());
            q + at(
                15.2 * a.cos() * (1. - 0.51 * a.sin().powi(2)) + 2.1 * a.sin(),
                11.94 * a.sin(),
            ) * k
        };
        for i in 0..48 {
            let next = (i + 1) % 48;
            for (inner, outer, c) in [
                (0.85, 1., 0x3aa790),
                (0.67, 0.85, 0x2f968b),
                (0.48, 0.67, 0x238c87),
            ] {
                s.quad(
                    [
                        edge(i, inner),
                        edge(next, inner),
                        edge(next, outer),
                        edge(i, outer),
                    ],
                    1.,
                    c,
                );
            }
            s.up([q, edge(i, 0.48), edge(next, 0.48)], 0x218388);
        }
    }
    for i in 0..60 {
        let q =
            p + at(
                (s.random() - 0.5) * (w - 1.8),
                (s.random() - 0.5) * (d - 0.19),
            ) + y(0.013);
        let tip = q + at(0.32 + s.random() * 0.47, 0.);
        s.up(
            [q, q + at(0.18, 0.076), tip],
            if i % 3 == 0 { 0xc3ead6 } else { 0x7ec6ae },
        );
    }
}

pub(super) fn ground(s: &mut Stonework) {
    // Follow the stepped water collision edge exactly. Wet sand and uneven
    // rushes hide the joins between shelves without extending the water.
    for center in OASES {
        for (i, (z, x, w)) in SHELVES.into_iter().enumerate() {
            for sign in [-1., 1.] {
                let at_edge = |j: usize| {
                    let (_, x, w) = SHELVES[j];
                    x + sign * w * 0.5
                };
                let rim = x + sign * w * 0.5;
                let mut bank = |a: Vec2, b: Vec2| {
                    let steps = (a.distance(b) * 2.).ceil() as usize;
                    for j in 0..steps {
                        let t = (j as f32 + s.random()) / steps as f32;
                        let v = center + a.lerp(b, t);
                        let q = at(v.x, v.y) - y(0.083);
                        let r = 0.26 + s.random() * 0.48;
                        s.crown(q - y(r * 0.35), r, [0x977550, 0xba9c6f, 0xd7c490]);
                        let reed = 0.16 + 0.18 * (v.x * 0.7 + v.y * 0.9).sin();
                        if s.random() < reed {
                            super::scenery::reeds(s, q);
                        } else if j % 3 == 0 {
                            let to_pool = (center - v).normalize_or_zero();
                            let toward = at(to_pool.x, to_pool.y);
                            let q = q + toward * (0.36 + s.random() * 0.7) + y(0.038);
                            for k in 0..4 {
                                let t = q + polar(k as f32 * 2.4) * (0.16 + s.random() * 0.35);
                                let radius = 0.095 + s.random() * 0.116;
                                s.taper(
                                    t,
                                    t + y(0.008),
                                    radius,
                                    radius,
                                    7,
                                    if k % 2 == 0 { 0x608849 } else { 0x829e4c },
                                );
                            }
                        }
                    }
                };
                bank(vec2(rim, z - 2.75), vec2(rim, z + 2.75));
                let right = if i + 1 < SHELVES.len() {
                    at_edge(i + 1)
                } else {
                    x
                };
                bank(vec2(rim, z + 2.75), vec2(right, z + 2.75));
                if i == 0 {
                    bank(vec2(rim, z - 2.75), vec2(x, z - 2.75));
                }
            }
        }
    }
    for _ in 0..730 {
        let p = at(s.random() * 207. - 103., s.random() * 237. + 1.) - y(0.074);
        let len = s.random() * 2.4 + 0.76;
        for j in 0..3 {
            let a = p + at(0.21 * j as f32, 0.31 * j as f32);
            s.up(
                [a, a + at(len, -0.25), a + at(0.56 * len, -0.031)],
                if j == 0 { 0xdca656 } else { 0xf0c36f },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::Region, terrain};

    #[test]
    fn fresh_water_stays_off_the_trails_and_both_oases_have_banks() {
        let r = Region::Dunes;
        for center in OASES {
            assert!(terrain::water(r, center) && !r.walkable(center));
            for (z, x, w) in SHELVES {
                for side in [-1., 1.] {
                    let edge = center + vec2(x + w * 0.5 * side, z);
                    assert!(terrain::water(r, edge - Vec2::X * side));
                    assert!(!terrain::water(r, edge + Vec2::X * side));
                }
            }
        }
        assert_eq!(SUPPLY.first(), Some(&MAIN[5]));
        assert_eq!(SUPPLY.last(), Some(&MAIN[10]));
        let elite = PLAN.camps.last().unwrap();
        assert!(elite.kinds.contains(&DuneChief));
        for p in SUPPLY {
            assert!(p.distance(elite.center) > 40. && r.walkable(*p));
        }
        assert!(
            PLAN.camps
                .iter()
                .any(|c| c.kinds.contains(&SandRam) && c.kinds.contains(&Blowgun))
        );
    }
}
