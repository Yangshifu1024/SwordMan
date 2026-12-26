//! 21-tier additive glow for Raincaller's parasol (Umbrella local +Y shaft space).
//! Follows docs/classes/umbrella/design.md §4.2 (5 color bands).
use super::*;

const LIGHT: [u32; 20] = [
    // +5..+20 淡竹青
    0x8deed0, 0x63e3bc, 0x4bd8ad, 0x78f5cf, // +25..+40 湖蓝
    0x76d6ff, 0x42beff, 0x289fff, 0x6ae5ff, // +45..+60 宣纸玉白
    0xeae8df, 0xd6f4f0, 0xf4f7ff, 0xc7fff4, // +65..+80 青紫
    0xb394ff, 0x9370ff, 0xc88fff, 0x8c9dff, // +85..+100 白金墨韵
    0xffe7a8, 0xffd775, 0xfff5d1, 0xffffff,
];

pub(super) fn color(glow: u8) -> u32 {
    if glow == 0 {
        0x157a7e
    } else {
        LIGHT[usize::from(glow.min(20) - 1)]
    }
}

pub(crate) fn light(glow: u8) -> [Mesh; 2] {
    let mut filaments = Stonework::default();
    let mut orbit = Stonework::default();
    let col = color(glow);
    let w = 0.009 + f32::from(glow) * 0.0009;
    let bands = usize::from(glow.div_ceil(4));

    // Static double-sided slender ribbons along the parasol shaft (y in [-0.14, 1.18]).
    for i in 0..4 {
        let ang = i as f32 * TAU / 4.;
        let dir = vec3(ang.cos(), 0., ang.sin());
        let side = vec3(-ang.sin(), 0., ang.cos()) * w;
        let r_low = 0.032;
        let r_high = 0.025;
        let a = dir * r_low + Vec3::Y * 0.10;
        let b = dir * r_high + Vec3::Y * 1.07;
        filaments.quad([a - side, b - side, b + side, a + side], 1., col);
    }
    // Crown tip spire halo
    for i in 0..4 {
        let ang = i as f32 * TAU / 4.;
        let dir = vec3(ang.cos(), 0., ang.sin());
        let p = dir * 0.045 + Vec3::Y * 1.11;
        filaments.quad(
            [
                p - dir * 0.014,
                Vec3::Y * (1.18 + f32::from(glow) * 0.003),
                p + dir * 0.014,
                Vec3::Y * 1.04,
            ],
            1.,
            col,
        );
    }
    // Tier rings along the upper shaft
    for b in 0..bands {
        let y = 0.98 - b as f32 * 0.068;
        let r = 0.056 + b as f32 * 0.006;
        for s in 0..12 {
            let a0 = s as f32 * TAU / 12.;
            let a1 = (s + 1) as f32 * TAU / 12.;
            let p0 = vec3(a0.cos() * r, y, a0.sin() * r);
            let p1 = vec3(a1.cos() * r, y, a1.sin() * r);
            let h = Vec3::Y * (w * 0.9);
            filaments.quad([p0 - h, p0 + h, p1 + h, p1 - h], 1., col);
        }
    }

    // Dynamic orbiting layer (glow >= 3) — rotates gently around Y and breathes along Y.
    if glow >= 3 {
        let count = 2 + (glow as usize) / 4;
        let radius = 0.115 + f32::from(glow) * 0.003;
        let y_mid = 0.72 + f32::from(glow % 3) * 0.07;
        for i in 0..count {
            let ang = i as f32 * TAU / count as f32;
            let dir = vec3(ang.cos(), 0., ang.sin());
            let tan = vec3(-dir.z, 0., dir.x);
            let p = dir * radius + Vec3::Y * (y_mid + (ang * 2.).sin() * 0.10);
            let len = 0.055 + f32::from(glow) * 0.0035;
            orbit.quad(
                [
                    p - Vec3::Y * len,
                    p + tan * w * 1.4,
                    p + Vec3::Y * len,
                    p - tan * w * 1.4,
                ],
                1.,
                col,
            );
            if glow >= 10 {
                let q = dir * (radius + 0.04) + Vec3::Y * 1.04;
                orbit.quad(
                    [
                        q - tan * 0.03,
                        q + Vec3::Y * 0.025,
                        q + tan * 0.03,
                        q - Vec3::Y * 0.025,
                    ],
                    1.,
                    if glow >= 17 { 0xfff8dc } else { col },
                );
            }
        }
        if glow >= 6 {
            let tilt_y = 0.96;
            let ring_r = 0.14 + f32::from(glow) * 0.002;
            for s in 0..16 {
                if s % 2 == 1 && glow < 14 {
                    continue;
                }
                let a0 = s as f32 * TAU / 16.;
                let a1 = (s as f32 + 0.75) * TAU / 16.;
                let p0 = vec3(
                    a0.cos() * ring_r,
                    tilt_y + a0.sin() * 0.035,
                    a0.sin() * ring_r,
                );
                let p1 = vec3(
                    a1.cos() * ring_r,
                    tilt_y + a1.sin() * 0.035,
                    a1.sin() * ring_r,
                );
                let h = Vec3::Y * w;
                orbit.quad([p0 - h, p0 + h, p1 + h, p1 - h], 1., col);
            }
        }
    }

    [filaments.finish(), orbit.finish()]
}
