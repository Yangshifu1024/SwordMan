//! 21-tier additive glow for Moonchaser's recurve bow (BowGrip local space).
//! Follows docs/classes/archer/design.md §4.2 (5 color bands).
use super::*;

const LIGHT: [u32; 20] = [
    // +5..+20 淡青
    0x8df2e0, 0x60ead0, 0x3de0c4, 0x7af5e4, // +25..+40 湖蓝
    0x76d6ff, 0x42beff, 0x289fff, 0x6ae5ff, // +45..+60 月白
    0xe8f6ff, 0xd6f4f0, 0xf4f9ff, 0xc7fff4, // +65..+80 蓝紫
    0x9ea8ff, 0x8c7cff, 0xb68eff, 0x7e9fff, // +85..+100 白金
    0xffe7a8, 0xffd775, 0xfff5d1, 0xffffff,
];

pub(super) fn color(glow: u8) -> u32 {
    if glow == 0 {
        0x2b6e6d
    } else {
        LIGHT[usize::from(glow.min(20) - 1)]
    }
}

pub(crate) fn light(glow: u8) -> [Mesh; 2] {
    let mut filaments = Stonework::default();
    let mut orbit = Stonework::default();
    let col = color(glow);
    let w = 0.009 + f32::from(glow) * 0.0008;
    let bands = usize::from(glow.div_ceil(4));

    // Static double-sided luminous riser ribs & arrow-rest edge
    for sign in [-1., 1.] {
        let a = vec3(0.032, sign * 0.04, 0.015 * sign);
        let b = vec3(0.038, sign * (0.14 + f32::from(glow) * 0.004), 0.0);
        filaments.quad(
            [
                a - Vec3::Z * w,
                b - Vec3::Z * w,
                b + Vec3::Z * w,
                a + Vec3::Z * w,
            ],
            1.,
            col,
        );
    }
    // Luminous front crescent notch arcs mirroring bow silhouette (never obscuring aim)
    let span = 0.16 + f32::from(glow) * 0.006;
    for b in 0..bands {
        let r = 0.075 + b as f32 * 0.018;
        for s in 0..8 {
            let a0 = -0.8 + s as f32 * 0.2;
            let a1 = a0 + 0.16;
            let p0 = vec3(a0.cos() * r, a0.sin() * span * 0.55, 0.);
            let p1 = vec3(a1.cos() * r, a1.sin() * span * 0.55, 0.);
            let h = Vec3::Z * w;
            filaments.quad([p0 - h, p0 + h, p1 + h, p1 - h], 1., col);
        }
    }

    // Dynamic orbiting star-motes & crescent wisps (glow >= 3)
    if glow >= 3 {
        let count = 2 + (glow as usize) / 4;
        let radius = 0.12 + f32::from(glow) * 0.004;
        for i in 0..count {
            let ang = i as f32 * TAU / count as f32;
            let dir = vec3(0., ang.cos(), ang.sin());
            let tan = vec3(0., -dir.z, dir.y);
            let p = dir * radius + Vec3::X * ((ang * 2.).sin() * 0.05);
            let len = 0.032 + f32::from(glow) * 0.0022;
            orbit.quad(
                [
                    p - Vec3::X * len,
                    p + tan * w * 1.3,
                    p + Vec3::X * len,
                    p - tan * w * 1.3,
                ],
                1.,
                if glow >= 17 { 0xfff8dc } else { col },
            );
        }
        if glow >= 10 {
            for sign in [-1., 1.] {
                let p = vec3(0.05, sign * (0.28 + f32::from(glow) * 0.005), 0.);
                orbit.quad(
                    [
                        p - Vec3::Y * 0.05,
                        p + Vec3::Z * 0.024,
                        p + Vec3::Y * 0.05,
                        p - Vec3::Z * 0.024,
                    ],
                    1.,
                    if glow >= 17 { 0xfff8dc } else { col },
                );
            }
        }
    }

    [filaments.finish(), orbit.finish()]
}
