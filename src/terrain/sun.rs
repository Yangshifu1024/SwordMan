//! The old aqueduct ends at two bronze sluices. The final court has one
//! uninterrupted floor; the gear housings stand beyond the boss's leash.
use super::{Camp, Kind, Kind::*, Plan, Stonework, TAU, at, polar, y};
use crate::wild::{
    Kind::{BronzeGuard, SealKeeper, SunLord, SunMirror},
    SUN_HOME,
};
use bevy::prelude::*;

const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 14.),
    vec2(-6., 38.),
    vec2(-28., 60.),
    vec2(-28., 84.),
    vec2(0., 112.),
    vec2(28., 112.),
    vec2(45., 129.),
    vec2(45., 158.),
    vec2(23., 180.),
    vec2(0., 180.),
    vec2(0., 199.),
    SUN_HOME,
    vec2(SUN_HOME.x, 240.),
];
const WEST: &[Vec2] = &[
    MAIN[3],
    vec2(-54., 60.),
    vec2(-72., 78.),
    vec2(-72., 102.),
    vec2(-58., 116.),
    vec2(-28., 116.),
    MAIN[4],
];
const CANAL: &[Vec2] = &[
    MAIN[5],
    vec2(-34., 146.),
    vec2(-34., 162.),
    vec2(-16., 180.),
    MAIN[10],
];
const EAST: &[Vec2] = &[
    MAIN[2],
    vec2(24., 38.),
    vec2(57., 71.),
    vec2(57., 83.),
    MAIN[6],
];
pub(super) const PLAN: Plan = Plan {
    roads: &[(MAIN, 8.2), (WEST, 5.6), (CANAL, 5.8), (EAST, 5.6)],
    stops: &[
        ("赤霞城", vec2(0., 9.)),
        ("残渠", MAIN[2]),
        ("列柱场", WEST[2]),
        ("石盘廊", MAIN[4]),
        ("日轮坛", MAIN[5]),
        ("引水塔", MAIN[8]),
        ("闸机", vec2(0., 172.)),
        (SealKeeper.name(), MAIN[10]),
        ("铜枢门", MAIN[11]),
        (SunLord.name(), SUN_HOME),
    ],
    camps: &[
        Camp::new(MAIN[2], 80, 3, &[BronzeGuard]),
        Camp::new(EAST[1], 81, 4, &[BronzeGuard, SunMirror]),
        Camp::new(MAIN[3], 82, 4, &[BronzeGuard, BronzeGuard, SunMirror]),
        Camp::new(WEST[1], 83, 4, &[BronzeGuard, SunMirror]),
        Camp::new(WEST[2], 84, 4, &[BronzeGuard, BronzeGuard, SunMirror]),
        Camp::new(MAIN[4], 85, 5, &[SunMirror, BronzeGuard]),
        Camp::new(EAST[2], 86, 5, &[BronzeGuard, SunMirror]),
        Camp::new(MAIN[5], 87, 5, &[SunMirror, BronzeGuard, BronzeGuard]),
        Camp::new(WEST[3], 88, 5, &[SunMirror, BronzeGuard]),
        Camp::new(WEST[5], 89, 5, &[SunMirror, BronzeGuard, SunMirror]),
        Camp::new(MAIN[6], 90, 6, &[BronzeGuard, SunMirror, BronzeGuard]),
        Camp::new(CANAL[1], 91, 5, &[SunMirror, BronzeGuard]),
        Camp::new(MAIN[7], 92, 5, &[BronzeGuard, SunMirror, BronzeGuard]),
        Camp::new(CANAL[2], 93, 5, &[BronzeGuard, SunMirror]),
        Camp::new(MAIN[8], 94, 6, &[SunMirror, BronzeGuard]),
        Camp::new(MAIN[9], 96, 7, &[BronzeGuard, SunMirror, BronzeGuard]),
        Camp::new(MAIN[10], 98, 1, &[SealKeeper]),
        Camp::new(SUN_HOME, 100, 1, &[SunLord]),
    ],
};

pub(super) fn clearing(p: Vec2) -> bool {
    (p - SUN_HOME).abs().cmple(vec2(22., 27.)).all()
}

pub(super) fn landmarks(mut add: impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    // Open only the sections of the aqueduct with a crossing. The northeast
    // branch leads back to the main road without entering the machinery.
    for (x, z, w, d, h) in [
        (-13., 19., 11., 15., 5.8),
        (12., 21., 13., 16., 6.1),
        (-31., 37., 15., 13., 6.1),
        (5., 54., 15., 13., 5.3),
        (39., 35., 9., 17., 4.9),
        (53., 50., 15., 10., 6.1),
        (-63., 49., 22., 8., 6.3),
        (-84., 89., 10., 29., 5.8),
        (-49., 84., 15., 22., 7.1),
        (-68., 129., 20., 10., 6.5),
        (-12., 72., 9., 23., 6.2),
        (25., 65., 14., 12., 6.8),
        (69., 79., 12., 28., 7.3),
        (51., 106., 14., 11., 5.3),
        (74., 128., 20., 10., 5.8),
        (-1., 89., 13., 9., 5.3),
        (-18., 114., 7., 12., 6.4),
        (-51., 144., 13., 23., 7.6),
        (-23., 155., 8., 14., 6.9),
        (7., 132., 14., 10., 6.2),
        (-8., 149., 9., 13., 5.7),
        (25., 148., 9., 12., 6.4),
        (60., 159., 11., 24., 7.2),
        (42., 184., 13., 11., 6.1),
        (-33., 185., 12., 9., 6.6),
        (-17., 194., 15., 9., 6.4),
        (19., 195., 17., 9., 6.4),
        (-26., 221., 7., 31., 7.4),
        (26., 221., 7., 31., 7.9),
    ] {
        add(Cliff, x, z, w, d, h);
    }
    for (x, z, h) in [
        (-12., 36., 3.2),
        (1., 32., 4.1),
        (-63., 83., 4.4),
        (-65., 103., 2.9),
        (-38., 111., 3.6),
        (-5., 47., 3.9),
        (30., 37., 3.7),
        (48., 79., 4.),
        (45., 86., 3.6),
        (-36., 141., 2.4),
        (-40., 163., 3.8),
        (37., 133., 4.2),
        (21., 103., 3.2),
        (26., 104., 4.4),
        (38., 114., 2.3),
        (51., 139., 4.),
        (51., 154., 5.6),
        (38., 153., 4.3),
        (8., 170., 5.1),
        (-9., 169., 4.4),
        (-12., 186., 4.1),
    ] {
        add(SunColumn, x, z, 1.55, 1.55, h);
    }
    for side in [-1., 1.] {
        for j in 0..4 {
            add(
                SunColumn,
                -28. + side * 6.2,
                65. + j as f32 * 5.8,
                1.76,
                1.76,
                5.8 - j as f32 * 0.52,
            );
            add(
                SunColumn,
                -72. + side * 5.,
                81. + j as f32 * 5.7,
                1.6,
                1.6,
                3.4 + j as f32 * 0.62,
            );
        }
        add(SunColumn, side * 5.5, 195., 2.1, 2.1, 6.3);
        add(SunColumn, side * 5.5, 199., 1.8, 1.8, 4.7);
        add(Flag, side * 5.1, 193., 0.36, 0.36, 4.6);
        for (dx, dz, h) in [
            (8., -14., 4.7),
            (14., -8., 3.6),
            (16., 2., 4.),
            (13., 10., 3.2),
            (8., 14., 2.7),
        ] {
            let p = SUN_HOME + vec2(dx * side, dz);
            add(SunColumn, p.x, p.y, 1.7, 1.7, h);
        }
        // Freestanding counterweights are separate covers, so a pillar on
        // the far side of the arena never fades with one on the near side.
        add(
            Sluice,
            SUN_HOME.x + side * 18.6,
            SUN_HOME.y - 5.,
            5.6,
            3.4,
            6.9,
        );
        add(Sluice, side * 8.6, 174., 6.1, 3.8, 5.6);
    }
    for (x, z, w, h) in [
        (-15., 29., 5.1, 4.2),
        (-38., 91., 5.4, 4.7),
        (3., 104., 6.1, 5.4),
        (7., 121., 4.9, 3.6),
        (-40., 152., 4.5, 4.4),
        (20., 120., 5.2, 4.9),
        (53., 145., 6., 5.),
        (34., 155., 6., 7.6),
    ] {
        add(Sluice, x, z, w, 3.4, h);
    }
}

const IRON: u32 = 0x463b3a;
const STONE: u32 = 0x735747;
const COPPER: u32 = 0xa46735;
const BRASS: u32 = 0xd59444;
const VERDIGRIS: u32 = 0x317974;
const LIGHT: u32 = 0xe9bb66;

pub(super) fn column(s: &mut Stonework, p: Vec3, w: f32, h: f32) {
    for (a, b, r, t, c) in [
        (-0.18, 0.28, 0.69, 0.62, STONE),
        (0.28, 0.39, 0.62, 0.51, BRASS),
        (0.39, 0.62, 0.49, 0.44, IRON),
        (0.62, h - 0.52, 0.42, 0.39, VERDIGRIS),
        (h - 0.52, h - 0.36, 0.44, 0.51, COPPER),
        (h - 0.36, h - 0.15, 0.51, 0.54, IRON),
        (h - 0.15, h, 0.57, 0.49, LIGHT),
    ] {
        s.taper(p + y(a), p + y(b), w * r, w * t, 8, c);
    }
    for i in 0..8 {
        let n = polar((i as f32 + 0.5) * TAU / 8.);
        s.taper(
            p + y(0.57) + n * (w * 0.38),
            p + y(h - 0.45) + n * (w * 0.36),
            w * 0.044,
            w * 0.036,
            5,
            BRASS,
        );
    }
}

// A thick bronze wheel in the local XY plane, with an open centre, eight
// braces and a cast rim. Teeth alternate with green oxidised recesses.
fn wheel(s: &mut Stonework, p: Vec3, r: f32) {
    let part = |i: usize| {
        let a = TAU * i as f32 / 64.;
        vec3(a.cos(), a.sin(), 0.) * r
    };
    let dz = Vec3::Z * (r * 0.1);
    for i in 0..64 {
        let edge = |j| part(j) * if (j + 1) % 4 < 2 { 1. } else { 0.84 };
        let [a, b, c, d] = [part(i) * 0.62, edge(i), edge(i + 1), part(i + 1) * 0.62];
        s.quad([p + b - dz, p + c - dz, p + c + dz, p + b + dz], 1., COPPER);
        s.quad([p + a - dz, p + d - dz, p + d + dz, p + a + dz], -1., IRON);
        for sign in [-1., 1.] {
            let q = p + dz * sign;
            s.quad(
                [q + a, q + b, q + c, q + d],
                sign,
                if i % 4 == 0 { LIGHT } else { BRASS },
            );
            if i % 8 == 0 || i % 8 == 1 {
                s.up(
                    if sign > 0. {
                        [q, q + a, q + d]
                    } else {
                        [q, q + d, q + a]
                    },
                    COPPER,
                );
            }
        }
    }
    for (radius, depth, c) in [
        (0.29, 0.24, VERDIGRIS),
        (0.19, 0.33, LIGHT),
        (0.11, 0.41, IRON),
    ] {
        let offset = Vec3::Z * r * depth;
        for i in 0..16 {
            let (u, v) = (part(i * 4) * radius, part((i + 1) * 4) * radius);
            s.quad(
                [
                    p + u - offset,
                    p + v - offset,
                    p + v + offset,
                    p + u + offset,
                ],
                1.,
                c,
            );
            for side in [-1., 1.] {
                let q = p + offset * side;
                s.up(
                    if side > 0. {
                        [q, q + u, q + v]
                    } else {
                        [q, q + v, q + u]
                    },
                    c,
                );
            }
        }
    }
}

pub(super) fn sluice(s: &mut Stonework, p: Vec3, w: f32, d: f32, h: f32) {
    let r = (w * 0.42).min(h * 0.34);
    let axle = p + y(h * 0.57);
    for (height, depth, width, c) in [
        (0.21, 0.6, 1., STONE),
        (0.6, 0.18, 0.99, BRASS),
        (0.82, 0.27, 0.93, IRON),
    ] {
        s.block(p + y(height), vec3(w * width, depth, d * width), c);
    }
    for side in [-1., 1.] {
        let q = p + at(w * side * 0.39, 0.);
        s.block(q + y(h * 0.45), vec3(w * 0.16, h * 0.93, d * 0.49), STONE);
        for z in [-1., 1.] {
            s.block(
                q + vec3(0., h * 0.52, d * z * 0.27),
                vec3(w * 0.064, h * 0.74, 0.18),
                VERDIGRIS,
            );
        }
        for top in [0.31, 0.79, 0.88] {
            s.block(q + y(h * top), vec3(w * 0.19, h * 0.042, d * 0.66), BRASS);
        }
        for j in 0..5 {
            let h1 = 0.82 + j as f32 * (h - 1.) * 0.17;
            s.block(
                p + vec3(0., h1, d * 0.16 * side),
                vec3(w * 0.68, (h - 1.) * 0.16, 0.14),
                if j % 2 == 0 { 0x535a50 } else { 0x44564c },
            );
        }
        wheel(s, axle + at(0., side * d * 0.355), r);
    }
    s.block(p + y(h - 0.36), vec3(w, 0.46, d * 0.62), IRON);
    s.block(p + y(h - 0.1), vec3(w + 0.11, 0.16, d * 0.72), BRASS);
}

fn sundial(s: &mut Stonework, center: Vec2, r: f32) {
    let p = at(center.x, center.y) - y(0.022);
    for i in 0..48 {
        let axis = |j| polar(j as f32 * TAU / 48.) * r;
        let (a, b) = (axis(i), axis(i + 1));
        for (k, (inner, outer)) in [(0., 0.33), (0.33, 0.58), (0.58, 0.78), (0.78, 1.)]
            .into_iter()
            .enumerate()
        {
            let tint = if k == 3 {
                [0x796858, 0x766253, 0x776755]
            } else {
                [0xab9271, 0xa89275, 0xb19779]
            };
            if k == 0 {
                s.up([p, p + b * outer, p + a * outer], tint[i % 3]);
            } else {
                s.quad(
                    [p + a * inner, p + b * inner, p + b * outer, p + a * outer],
                    1.,
                    tint[(i + k) % 3],
                );
            }
        }
        if i % 2 == 0 {
            let c = p + y(0.005);
            s.up([c + a * 0.35, c + b * 0.35, c + (a + b) * 0.277], 0x9d794c);
        }
    }
    for (radius, width, c) in [
        (1., 0.025, BRASS),
        (0.965, 0.012, VERDIGRIS),
        (0.82, 0.016, LIGHT),
        (0.77, 0.022, IRON),
        (0.59, 0.009, COPPER),
        (0.33, 0.012, BRASS),
    ] {
        s.ring(p + y(0.008), radius * r, width * r, 64, c);
    }
}

pub(super) fn ground(s: &mut Stonework) {
    sundial(s, MAIN[5], 8.);
    sundial(s, MAIN[10], 6.);
    sundial(s, SUN_HOME, 15.2);
    for (x, z, n) in [
        (-14., 14., 11),
        (6., 85., 14),
        (52., 124., 12),
        (-39., 125., 13),
        (-9., 173., 12),
        (9., 173., 12),
    ] {
        for j in 0..n {
            let p = at(x, z + j as f32 * 1.55) - y(0.08);
            s.block(p, vec3(2.72, 0.11, 1.54), 0x405951);
            for side in [-1., 1.] {
                s.block(p + at(1.21 * side, 0.), vec3(0.31, 0.16, 1.52), 0xb18756);
            }
            if j % 5 != 0 {
                s.block(
                    p + y(0.056),
                    vec3(1.98, 0.013, 1.49),
                    if j % 2 == 0 { 0x43716b } else { 0x396761 },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::Region, terrain};
    #[test]
    fn sealed_court_keeps_the_boss_leash_free_of_pillars_and_respawns() {
        let r = Region::Sun;
        let (boss, packs) = PLAN.camps.split_last().unwrap();
        assert_eq!(boss.center, SUN_HOME);
        assert_eq!(boss.kinds, &[SunLord]);
        assert!(packs.iter().all(|c| c.center.y < SUN_HOME.y - 26.));
        assert!(packs.iter().any(|c| c.kinds.contains(&SealKeeper)));
        for i in 0..144 {
            let a = Vec2::from_angle(i as f32 * TAU / 144.);
            for radius in 0..=14 {
                let p = SUN_HOME + a * radius as f32;
                assert!(r.walkable(p) && r.clear_line(SUN_HOME, p), "blocked at {p}");
                assert_eq!(terrain::height(r, p), 0.);
            }
        }
    }
}
