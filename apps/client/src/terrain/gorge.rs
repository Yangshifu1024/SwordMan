//! Shenyan Gorge. The three hunting loops all close before the sealed court.
use super::{Camp, Kind, Kind::*, Plan, Stonework, TAU, at, polar, y};
use crate::wild::{
    BOSS_HOME,
    Kind::{Boss, InkHound, InkSpirit, Stele, Warden},
};
use bevy::prelude::*;

const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 14.),
    vec2(-6., 38.),
    vec2(-31., 63.),
    vec2(-31., 91.),
    vec2(-15., 107.),
    vec2(0., 122.),
    vec2(34., 122.),
    vec2(34., 136.),
    vec2(34., 151.),
    vec2(19., 166.),
    vec2(6., 179.),
    vec2(BOSS_HOME.x, BOSS_HOME.y - 26.),
    BOSS_HOME,
    vec2(BOSS_HOME.x, 240.),
];
const LEDGE: &[Vec2] = &[MAIN[3], vec2(-63., 63.), vec2(-63., 91.), MAIN[4]];
const QUARRY: &[Vec2] = &[
    MAIN[4],
    vec2(-31., 134.),
    vec2(-17., 148.),
    vec2(-17., 179.),
    MAIN[11],
];
const TOMB: &[Vec2] = &[MAIN[7], vec2(63., 122.), vec2(63., 151.), MAIN[9]];

pub(super) const PLAN: Plan = Plan {
    roads: &[(MAIN, 8.), (LEDGE, 5.6), (QUARRY, 6.6), (TOMB, 5.6)],
    stops: &[
        ("青墨镇", vec2(0., 9.)),
        ("峡口", MAIN[2]),
        ("断崖", LEDGE[1]),
        ("西隘", MAIN[4]),
        ("墨化石阵", MAIN[6]),
        ("残碑", MAIN[9]),
        ("关隘", MAIN[11]),
        ("封印台", MAIN[12]),
        ("沉砚妖王", BOSS_HOME),
        ("镇碑卫", MAIN[5]),
        ("镇碑卫", MAIN[8]),
        ("镇碑卫", MAIN[10]),
    ],
    camps: &[
        Camp::new(MAIN[2], 30, 3, &[InkHound, InkSpirit, InkSpirit]),
        Camp::new(MAIN[3], 32, 4, &[InkSpirit, InkHound]),
        Camp::new(LEDGE[1], 33, 4, &[InkSpirit, Stele, InkHound]),
        Camp::new(LEDGE[2], 34, 5, &[InkHound, InkSpirit, InkHound]),
        Camp::new(MAIN[4], 35, 5, &[Stele, InkSpirit, InkHound]),
        Camp::new(QUARRY[1], 37, 5, &[InkHound, InkSpirit]),
        Camp::new(MAIN[6], 38, 6, &[InkSpirit, InkHound, InkSpirit, Stele]),
        Camp::new(QUARRY[2], 39, 6, &[InkSpirit, Stele, InkSpirit]),
        Camp::new(MAIN[7], 40, 6, &[InkSpirit, Stele, InkHound]),
        Camp::new(TOMB[1], 41, 6, &[Stele, InkHound, InkSpirit]),
        Camp::new(MAIN[9], 42, 6, &[InkHound, Stele, InkSpirit, Stele]),
        Camp::new(TOMB[2], 44, 7, &[InkSpirit, Stele, InkSpirit]),
        Camp::new(QUARRY[3], 46, 7, &[InkHound, InkSpirit, Stele]),
        Camp::new(MAIN[11], 48, 8, &[Stele, InkSpirit, Stele, InkHound]),
        Camp::new(MAIN[5], 36, 1, &[Warden]),
        Camp::new(MAIN[8], 41, 1, &[Warden]),
        Camp::new(MAIN[10], 46, 1, &[Warden]),
        Camp::new(BOSS_HOME, 50, 1, &[Boss]),
    ],
};

// No random rocks or roadside vegetation on the court or its approaches.
// The deliberate border of short pillars is outside the combat circle.
pub(super) fn clearing(p: Vec2) -> bool {
    (p - BOSS_HOME).abs().cmple(vec2(19., 25.)).all()
}

pub(super) fn landmarks(mut add: impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    // Paired faults at the entrance, then offset strata along the bends.
    for (x, z, w, d, h) in [
        (-15., 19., 11., 20., 7.3),
        (12., 24., 13., 25., 9.),
        (-18., 34., 9., 9., 5.8),
        (5., 45., 11., 16., 6.2),
        (-32., 42., 12., 15., 8.7),
        (-53., 52., 23., 9., 6.5),
        (-73., 70., 8., 23., 8.4),
        (-47., 77., 16., 13., 8.),
        (-16., 73., 10., 27., 6.),
        (-54., 105., 22., 10., 7.7),
        (-20., 124., 8., 21., 6.7),
        (-42., 128., 9., 32., 7.),
        (-5., 95., 10., 18., 8.8),
        (14., 111., 17., 9., 5.4),
        (23., 135., 9., 10., 6.4),
        (46., 137., 14., 14., 7.3),
        (59., 110., 22., 10., 5.1),
        (75., 133., 10., 34., 8.2),
        (56., 165., 17., 12., 8.),
        (-5., 159., 9., 20., 6.),
        (-31., 173., 13., 21., 6.8),
        (33., 175., 11., 21., 6.5),
        (-13., 191., 19., 10., 6.),
        (25., 191., 19., 10., 7.),
        (-16., 213., 8., 27., 8.9),
        (28., 216., 8., 28., 7.6),
    ] {
        add(Cliff, x, z, w, d, h);
    }
    // The array is broken at the NW entry and east exit.
    for (x, z, h) in [
        (-10., 27., 3.8),
        (0.8, 36., 3.1),
        (-6., 47., 2.8),
        (-56., 58., 4.8),
        (-37.5, 86., 3.6),
        (-24., 88., 2.7),
        (-38., 132., 4.),
        (-7.5, 123.5, 4.1),
        (-4.7, 127., 2.1),
        (0., 129., 3.8),
        (5., 128., 3.2),
        (5., 116., 4.6),
        (0.5, 113., 3.2),
        (39., 117., 3.6),
        (41., 156., 2.8),
        (55., 156., 3.7),
        (-23., 179., 3.1),
        (-2., 193., 4.7),
        (14., 193., 3.9),
    ] {
        add(Crystal, x, z, 2.5, 2.5, h);
    }
    for (x, z, h) in [
        (-37., 95., 2.2),
        (-23., 152., 3.2),
        (28., 148., 4.8),
        (40., 147., 3.1),
        (27., 150., 1.7),
        (58., 146., 3.7),
        (68., 148., 2.3),
        (0., 198., 3.8),
        (12., 198., 3.8),
    ] {
        add(Tablet, x, z, 2.4, 1.35, h);
    }
    for sign in [-1., 1.] {
        for (x, z, h) in [(-31., 85., 4.3), (6., 184., 5.3), (6., 195., 4.)] {
            add(Pillar, x + sign * 5.5, z, 1.3, 1.3, h);
            add(Flag, x + sign * 5.1, z - 1.5, 0.32, 0.32, h * 0.88);
        }
        add(Wall, 6. + sign * 10.4, 184., 8.6, 0.8, 1.9);
        for (dx, dz, h) in [
            (7., -14., 4.8),
            (14., -7., 4.),
            (15.6, 0., 3.6),
            (14., 7., 3.),
            (7., 14., 2.4),
        ] {
            let p = BOSS_HOME + vec2(sign * dx, dz);
            add(Pillar, p.x, p.y, 1.4, 1.4, h);
        }
    }
}

// A broken stone tablet with a stepped plinth, chipped top and inlaid seal.
// It is a separate cover like the cliffs, so only the obstruction fades.
pub(super) fn tablet(s: &mut Stonework, p: Vec3, w: f32, d: f32, h: f32) {
    for (height, depth, span, color) in [
        (0.13, 0.43, 1., 0x39445b),
        (0.39, 0.11, 0.89, 0x8d97a4),
        (0.54, 0.19, 0.78, 0x525974),
        (0.65, 0.05, 0.8, 0xb69d68),
    ] {
        s.block(p + y(height), vec3(w * span, depth, d * span), color);
    }
    let mut prev = None;
    let face = d * 0.232;
    for (i, height) in [0.81, 0.92, 0.85, 1., 0.93].into_iter().enumerate() {
        let x = (i as f32 - 2.) * w * 0.165;
        let low = p + vec3(x, 0.64, 0.);
        let high = p + vec3(x, h * height, 0.);
        if let Some((a, b)) = prev {
            for side in [-1., 1.] {
                let n = Vec3::Z * (side * face);
                s.quad([a + n, low + n, high + n, b + n], side, 0x676c7f);
            }
            let n = Vec3::Z * face;
            if i == 1 || i == 4 {
                let (c, e, sign) = if i == 1 { (a, b, -1.) } else { (low, high, 1.) };
                s.quad([c - n, e - n, e + n, c + n], sign, 0x464658);
            }
            s.quad([b + n, high + n, high - n, b - n], 1., 0x9c9daa);
        }
        prev = Some((low, high));
    }
    let span = h * 0.78 - 0.72;
    let face_center = p + vec3(0., 0.72 + span * 0.5, face);
    s.block(face_center, vec3(w * 0.51, span, 0.03), 0x333549);
    for side in [-1., 1.] {
        s.block(
            face_center + at(w * 0.24 * side, 0.02),
            vec3(0.034, span * 0.95, 0.03),
            0xb09760,
        );
    }
    // The antique bronze seal starts to turn the colour of the ore at its base.
    for (i, (offset, width)) in [
        (0., 0.27),
        (0.04, 0.12),
        (-0.03, 0.22),
        (0., 0.23),
        (0.06, 0.10),
        (-0.03, 0.16),
        (0., 0.25),
    ]
    .into_iter()
    .enumerate()
    {
        s.block(
            face_center + vec3(w * offset, (3. - i as f32) * span * 0.12, 0.023),
            vec3(w * width, span * 0.039, 0.02),
            if i < 4 { 0xd3b97d } else { 0x7dbebe },
        );
    }
}

// Concentric paving is flush with the ground. The middle is deliberately
// low-contrast and the colours stay cool so wind-up markers remain legible.
fn seal(s: &mut Stonework, center: Vec2, radius: f32) {
    let p = at(center.x, center.y) - y(0.018);
    for i in 0..32 {
        let a = polar(i as f32 * TAU / 32.);
        let b = polar((i + 1) as f32 * TAU / 32.);
        let inner = radius * 0.61;
        let mid = radius * 0.88;
        s.up(
            [p, p + a * inner, p + b * inner],
            [0x485269, 0x4c556a, 0x4a556c][i % 3],
        );
        for (low, high, colors) in [
            (inner, mid, [0x565c70, 0x5d6277, 0x555d73]),
            (mid, radius, [0x313448, 0x383c54, 0x3d405a]),
        ] {
            s.quad(
                [p + a * high, p + a * low, p + b * low, p + b * high],
                1.,
                colors[i % 3],
            );
        }
        let tip = (a + b).normalize() * radius;
        s.up(
            [
                p + tip * 0.97 + y(0.007),
                p + a * radius * 0.92 + y(0.007),
                p + b * radius * 0.92 + y(0.007),
            ],
            if i % 4 == 0 { 0x9ccaca } else { 0x567182 },
        );
    }
    for (r, width, color) in [
        (0.61, 0.035, 0x777b8d),
        (0.88, 0.091, 0xb5a183),
        (0.99, 0.058, 0x6bb3b1),
    ] {
        s.ring(p + y(0.01), radius * r, width, 64, color);
    }
}

pub(super) fn pavement(s: &mut Stonework) {
    seal(s, MAIN[6], 5.7);
    seal(s, MAIN[12], 4.7);
    seal(s, BOSS_HOME, 12.8);
    // Crossing the pass changes the road to long slate thresholds.
    for i in 0..22 {
        let z = 184. + i as f32 * 1.12;
        for x in -2_i32..=2 {
            s.block(
                vec3(BOSS_HOME.x + x as f32 * 1.64, -0.111, z),
                vec3(1.62, 0.16, 1.094),
                [0x5a6077, 0x575e78, 0x63687e][(i + x + 2) as usize % 3],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{enemy::Arena, scene::Region};

    #[test]
    fn the_entire_sealed_court_is_open_for_dodging_restarts_and_telegraphs() {
        let region = Region::Gorge;
        for &(_, p) in PLAN.stops {
            assert!(region.walkable(p), "inaccessible stop at {p}");
        }
        // Test the entire disc against the capsule-expanded footprint,
        // including diagonal approaches between the pillars.
        for lot in region.lots() {
            let nearest = ((lot.center - BOSS_HOME).abs() - lot.size * 0.5 - Vec2::splat(0.5))
                .max(Vec2::ZERO);
            assert!(nearest.length() > 14., "lot intrudes at {}", lot.center);
        }
        for i in 0..32 {
            let point = BOSS_HOME + polar(TAU * i as f32 / 32.).xz() * 14.;
            assert!(region.walkable(point));
            assert!(region.clear_line(BOSS_HOME, point));
            assert_eq!(crate::terrain::height(region, point), 0.);
        }
        let arena = Arena::wild(region);
        let (king, sentries) = arena.mobs.split_last().unwrap();
        assert_eq!(king.kind, Boss);
        assert_eq!((king.pos - region.origin()).xz(), BOSS_HOME);
        for mob in sentries {
            let point = (mob.pos - region.origin()).xz();
            assert!(region.spawnable(point));
            assert!(point.distance(region.entry()) > 18. + mob.reach());
            let pursuit_limit = (point.y + 18.).min(MAIN[12].y);
            assert!(pursuit_limit + mob.reach() < BOSS_HOME.y - 14.);
        }
    }
}
