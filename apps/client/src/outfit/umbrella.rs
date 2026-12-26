//! 41-tier socket-mounted outfits, tassel, and endgame honor trophies for Raincaller.
//! Follows docs/classes/umbrella/design.md §4.1 (10 themes × 4 phases A/B/C/D).
use super::{UmbrellaSlot, band, gem, plate};
use crate::{court::geometry::Stonework, endgame::Honor};
use bevy::prelude::*;
use std::f32::consts::TAU;

const PAPER: u32 = 0xeae8df;
const INK: u32 = 0x1a2234;
const JADE: u32 = 0x157a7e;
const BRASS: u32 = 0xe8a838;
const MINT: u32 = 0x63e3bc;

const MAIN_COLORS: [u32; 10] = [
    0x157a7e, // 0 青墨伞客
    0x397c95, // 1 芦渡烟雨
    0x2f5f61, // 2 松烟墨匠
    0x9a4858, // 3 赤霞绯云
    0x2c3c4f, // 4 沉砚隐士
    0x6b92a8, // 5 北溟寒竹
    0x4ba5bc, // 6 冰镜流云
    0xdfe6ea, // 7 天阙机巧
    0x68509a, // 8 九霄紫岚
    0xedeae0, // 9 听雨墨仙
];

const TRIM_COLORS: [u32; 10] = [
    0xe8a838, // 0 铜
    0x74d8bf, // 1 玉珠
    0xc49547, // 2 铜齿
    0xe59c4d, // 3 赤金
    0xb5bcc7, // 4 玄铁暗金
    0xdaf2ff, // 5 霜银
    0x7de6d2, // 6 碧玉
    0xf2c86b, // 7 鎏金
    0xc5a1ef, // 8 紫金
    0xfbe6a0, // 9 白金
];

const ACCENT_COLORS: [u32; 10] = [
    0x63e3bc, 0x8bd8d2, 0xb84336, 0xc75c6e, 0x528090, 0xbfeaff, 0x84d8f2, 0x3b8698, 0x9b70e0,
    0x1e283b,
];

fn theme_of(step: u16) -> (usize, usize) {
    let idx = usize::from(step.saturating_sub(1));
    ((idx / 4).min(9), idx % 4)
}

pub(crate) fn gear(slot: UmbrellaSlot, step: u16, tassel: bool) -> Mesh {
    let mut m = Stonework::default();
    if slot == UmbrellaSlot::UTassel {
        if tassel {
            tassel_mesh(&mut m);
        }
        return m.finish();
    }
    if step == 0 {
        return m.finish();
    }
    let (theme, phase) = theme_of(step);
    let main = MAIN_COLORS[theme];
    let trim = TRIM_COLORS[theme];
    let accent = ACCENT_COLORS[theme];
    let t = f32::from(step) / 40.;
    match slot {
        UmbrellaSlot::UHead => head(&mut m, theme, phase, main, trim, accent, t),
        UmbrellaSlot::UChest => chest(&mut m, step, theme, main, trim, accent),
        UmbrellaSlot::USleeve(side) => sleeve(&mut m, step, side, theme, phase, main, trim, accent),
        UmbrellaSlot::UWaist => waist(&mut m, step, theme, phase, main, trim, accent),
        UmbrellaSlot::UCoat => coat(&mut m, step, theme, phase, main, trim, accent, t),
        UmbrellaSlot::UShaft => shaft(&mut m, step, theme, phase, main, trim, accent),
        UmbrellaSlot::UCanopy => canopy(&mut m, step, theme, phase, trim, accent),
        UmbrellaSlot::UTassel | UmbrellaSlot::UAura => {}
    }
    m.finish()
}

fn head(m: &mut Stonework, theme: usize, phase: usize, main: u32, trim: u32, accent: u32, t: f32) {
    // Base bamboo/jade hairpin collar that upgrades smoothly into tall crowns and gauze weimao.
    let bun = Vec3::new(-0.048, 0.365, 0.);
    match theme {
        0 => {
            // 青墨伞客：竹簪
            m.block(bun + vec3(0., 0.05, 0.), vec3(0.03, 0.03, 0.36), accent);
            gem(
                m,
                bun + vec3(0., 0.05, 0.20),
                Vec3::X * 0.03,
                Vec3::Y * 0.035,
                trim,
            );
        }
        1 => {
            // 芦渡烟雨：轻纱短檐帽
            band(m, vec3(0., 0.295, 0.), vec2(0.30, 0.30), 0.025, 0.90, PAPER);
            band(m, vec3(0., 0.32, 0.), vec2(0.24, 0.24), 0.04, 0.72, main);
            for side in [-1., 1.] {
                plate(
                    m,
                    [
                        vec3(-0.06, 0.285, side * 0.24),
                        vec3(0.08, 0.285, side * 0.24),
                        vec3(0.06, 0.08, side * 0.28),
                        vec3(-0.09, 0.08, side * 0.28),
                    ],
                    Vec3::Z * side * 0.008,
                    PAPER,
                );
            }
        }
        2 => {
            // 松烟墨匠：墨玉束冠
            band(
                m,
                bun + vec3(0., 0.01, 0.),
                vec2(0.145, 0.135),
                0.09,
                0.85,
                INK,
            );
            band(
                m,
                bun + vec3(0., 0.055, 0.),
                vec2(0.13, 0.12),
                0.025,
                1.05,
                trim,
            );
            gem(
                m,
                bun + vec3(0.12, 0.02, 0.),
                Vec3::Y * 0.05,
                Vec3::Z * 0.04,
                accent,
            );
        }
        3 => {
            // 赤霞绯云：赤金步摇
            band(
                m,
                bun + vec3(0., 0.02, 0.),
                vec2(0.14, 0.14),
                0.06,
                0.9,
                trim,
            );
            for side in [-1., 1.] {
                let p = bun + vec3(-0.02, 0.08, side * 0.20);
                gem(m, p, Vec3::Y * 0.06, Vec3::X * 0.05, accent);
                m.block(p - Vec3::Y * 0.12, vec3(0.02, 0.14, 0.02), trim);
            }
        }
        4 => {
            // 沉砚隐士：宽纱帷帽
            band(m, vec3(0., 0.30, 0.), vec2(0.39, 0.39), 0.028, 0.88, INK);
            band(m, vec3(0., 0.33, 0.), vec2(0.34, 0.34), 0.032, 0.65, main);
            band(m, vec3(0., 0.21, 0.), vec2(0.38, 0.38), 0.15, 1.04, PAPER);
            gem(
                m,
                vec3(0.02, 0.355, 0.),
                Vec3::X * 0.045,
                Vec3::Z * 0.045,
                trim,
            );
        }
        5 => {
            // 北溟寒竹：白绒簪冠
            band(
                m,
                vec3(0., 0.295, 0.),
                vec2(0.22, 0.21),
                0.055,
                0.98,
                0xf2f8ff,
            );
            band(
                m,
                bun + vec3(0., 0.05, 0.),
                vec2(0.15, 0.15),
                0.08,
                0.8,
                trim,
            );
            for i in 0..3 {
                let a = (i as f32 - 1.) * 0.55;
                gem(
                    m,
                    bun + vec3(-0.03, 0.12 + 0.02 * (i == 1) as u8 as f32, a * 0.18),
                    Vec3::Y * 0.075,
                    Vec3::Z * 0.032,
                    accent,
                );
            }
        }
        6 => {
            // 冰镜流云：冰玉垂冠
            band(
                m,
                bun + vec3(0., 0.03, 0.),
                vec2(0.16, 0.16),
                0.10,
                0.82,
                accent,
            );
            band(
                m,
                bun + vec3(0., 0.09, 0.),
                vec2(0.135, 0.135),
                0.024,
                1.12,
                PAPER,
            );
            for side in [-1., 1.] {
                for k in 0..2 {
                    m.block(
                        bun + vec3(0.02, -0.02 - k as f32 * 0.08, side * 0.21),
                        vec3(0.022, 0.055, 0.022),
                        if k == 0 { trim } else { accent },
                    );
                }
            }
        }
        7 => {
            // 天阙机巧：云纹金冠
            band(
                m,
                bun + vec3(0., 0.02, 0.),
                vec2(0.17, 0.165),
                0.11,
                0.9,
                trim,
            );
            for i in 0..5 {
                let ang = (i as f32 - 2.) * 0.52;
                let dir = vec3(ang.cos(), 0., ang.sin());
                gem(
                    m,
                    bun + dir * 0.15 + Vec3::Y * 0.09,
                    Vec3::Y * 0.08,
                    vec3(-dir.z, 0., dir.x) * 0.035,
                    PAPER,
                );
            }
        }
        8 => {
            // 九霄紫岚：星纱高冠
            band(
                m,
                bun + vec3(0., 0.06, 0.),
                vec2(0.165, 0.16),
                0.17,
                0.72,
                main,
            );
            band(
                m,
                bun + vec3(0., 0.15, 0.),
                vec2(0.125, 0.125),
                0.03,
                1.2,
                trim,
            );
            for side in [-1., 1.] {
                gem(
                    m,
                    bun + vec3(-0.04, 0.11, side * 0.22),
                    Vec3::Y * 0.11,
                    Vec3::X * 0.045,
                    accent,
                );
            }
        }
        _ => {
            // 听雨墨仙：玉莲仙冠 + 悬浮后光环
            band(
                m,
                bun + vec3(0., 0.06, 0.),
                vec2(0.175, 0.17),
                0.16,
                0.75,
                PAPER,
            );
            for i in 0..6 {
                let ang = i as f32 * TAU / 6.;
                let dir = vec3(ang.cos(), 0., ang.sin());
                gem(
                    m,
                    bun + dir * 0.18 + Vec3::Y * 0.09,
                    Vec3::Y * 0.10 + dir * 0.04,
                    vec3(-dir.z, 0., dir.x) * 0.04,
                    if i % 2 == 0 { trim } else { accent },
                );
            }
            // Delicate halo arc behind bun (stays well below overhead nameplate)
            for i in 0..8 {
                let a = (i as f32 - 3.5) * 0.42;
                m.block(
                    bun + vec3(-0.14, 0.12 + a.cos() * 0.14, a.sin() * 0.20),
                    vec3(0.016, 0.045, 0.045),
                    trim,
                );
            }
        }
    }
    // Small phase accent bead so every single step within a theme is visually distinct.
    m.block(
        bun + vec3(0., 0.11 + t * 0.03, -0.11 + phase as f32 * 0.07),
        vec3(0.022, 0.026, 0.022),
        trim,
    );
}

fn chest(m: &mut Stonework, step: u16, theme: usize, main: u32, trim: u32, accent: u32) {
    if step < 6 {
        return;
    }
    let layer = (step - 6) / 6;
    let w = 0.215 + layer as f32 * 0.008;
    band(m, vec3(0., 0.455, 0.), vec2(w * 0.82, w), 0.055, 0.88, main);
    band(
        m,
        vec3(0., 0.428, 0.),
        vec2(w * 0.84, w * 1.03),
        0.018,
        1.0,
        trim,
    );
    if theme >= 4 {
        for side in [-1., 1.] {
            let p = vec3(0.0, 0.46, side * (0.21 + layer as f32 * 0.008));
            gem(
                m,
                p,
                Vec3::X * 0.11,
                Vec3::Z * side * 0.075,
                if theme >= 7 { PAPER } else { main },
            );
            gem(
                m,
                p + Vec3::Y * 0.02,
                Vec3::X * 0.06,
                Vec3::Z * side * 0.045,
                accent,
            );
        }
    }
    if step >= 28 {
        gem(
            m,
            vec3(0.148, 0.37, 0.),
            Vec3::Y * 0.065,
            Vec3::Z * 0.055,
            trim,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn sleeve(
    m: &mut Stonework,
    step: u16,
    side: i8,
    theme: usize,
    phase: usize,
    main: u32,
    trim: u32,
    accent: u32,
) {
    if step < 2 {
        return;
    }
    let s = f32::from(side);
    let r = 0.155 + (theme as f32) * 0.003 + if phase >= 1 { 0.004 } else { 0. };
    band(
        m,
        vec3(0., -0.245, 0.),
        vec2(r, r * 0.92),
        0.038,
        1.06,
        trim,
    );
    if step >= 6 {
        band(
            m,
            vec3(0., -0.145, 0.),
            vec2(r * 0.88, r * 0.82),
            0.075,
            0.92,
            main,
        );
    }
    if step >= 14 {
        gem(
            m,
            vec3(0.02, -0.18, s * (r + 0.012)),
            Vec3::Y * 0.065,
            Vec3::X * 0.042,
            accent,
        );
    }
    if step >= 26 {
        // Layered flowing silk flange on outer wrist
        plate(
            m,
            [
                vec3(-0.06, -0.10, s * r),
                vec3(-0.06, -0.29, s * (r + 0.06)),
                vec3(0.05, -0.29, s * (r + 0.06)),
                vec3(0.04, -0.10, s * r),
            ],
            Vec3::Z * s * 0.010,
            if theme == 9 { PAPER } else { trim },
        );
    }
}

fn waist(
    m: &mut Stonework,
    step: u16,
    theme: usize,
    phase: usize,
    main: u32,
    trim: u32,
    accent: u32,
) {
    if step < 4 {
        return;
    }
    // Waist ink pouch / folding fan / bi-jade pendant depending on theme
    let r = 0.215 + if phase == 3 { 0.008 } else { 0. };
    band(
        m,
        vec3(0., 0.068, 0.),
        vec2(r * 0.90, r * 1.08),
        0.032,
        1.02,
        trim,
    );
    let pouch = vec3(-0.04, -0.05, -0.235);
    match theme {
        0 | 2 => {
            m.block(pouch, vec3(0.09, 0.12, 0.055), INK);
            m.block(
                pouch + vec3(0., 0.04, -0.025),
                vec3(0.05, 0.03, 0.02),
                accent,
            );
        }
        1 | 3 | 6 => {
            // Folding fan clasp / jade pendant
            gem(
                m,
                pouch + vec3(0., -0.04, -0.01),
                Vec3::Y * 0.10,
                Vec3::X * 0.06,
                accent,
            );
            m.block(pouch + vec3(0., 0.05, 0.), vec3(0.04, 0.035, 0.04), trim);
        }
        _ => {
            // Long embroidered waist sash ribbons on both hips
            for side in [-1., 1.] {
                plate(
                    m,
                    [
                        vec3(-0.03, 0.06, side * 0.215),
                        vec3(0.05, 0.06, side * 0.215),
                        vec3(-0.08, -0.34 - (theme as f32) * 0.012, side * 0.275),
                        vec3(-0.15, -0.32 - (theme as f32) * 0.012, side * 0.265),
                    ],
                    Vec3::Z * side * 0.010,
                    if side > 0. { main } else { accent },
                );
                gem(
                    m,
                    vec3(-0.10, -0.16, side * 0.26),
                    Vec3::Y * 0.045,
                    Vec3::X * 0.032,
                    trim,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn coat(
    m: &mut Stonework,
    step: u16,
    theme: usize,
    phase: usize,
    main: u32,
    trim: u32,
    accent: u32,
    t: f32,
) {
    if step < 4 {
        return;
    }
    let flare = 0.03 + 0.07 * t + if phase == 3 { 0.015 } else { 0. };
    let body_col = if theme == 9 { 0xd6e6e2 } else { main };
    plate(
        m,
        [
            vec3(-0.14, -0.06, -0.14),
            vec3(-0.14, -0.06, 0.14),
            vec3(
                -0.29 - flare * 0.55,
                -0.44 - flare * 0.5,
                0.18 + flare * 0.25,
            ),
            vec3(
                -0.29 - flare * 0.55,
                -0.44 - flare * 0.5,
                -0.18 - flare * 0.25,
            ),
        ],
        vec3(0.010, 0.008, 0.),
        body_col,
    );
    plate(
        m,
        [
            vec3(
                -0.29 - flare * 0.55,
                -0.44 - flare * 0.5,
                0.185 + flare * 0.25,
            ),
            vec3(
                -0.29 - flare * 0.55,
                -0.44 - flare * 0.5,
                -0.185 - flare * 0.25,
            ),
            vec3(
                -0.25 - flare * 0.55,
                -0.39 - flare * 0.5,
                -0.175 - flare * 0.25,
            ),
            vec3(
                -0.25 - flare * 0.55,
                -0.39 - flare * 0.5,
                0.175 + flare * 0.25,
            ),
        ],
        vec3(0.012, 0.010, 0.),
        if theme.is_multiple_of(2) {
            trim
        } else {
            accent
        },
    );
}

fn shaft(
    m: &mut Stonework,
    step: u16,
    theme: usize,
    phase: usize,
    main: u32,
    trim: u32,
    accent: u32,
) {
    if step < 3 {
        return;
    }
    // Mechanical collar upgrade at runner (y=0.585) and decorative pommel guard (-0.17)
    let r = 0.040 + (theme as f32) * 0.002 + if phase >= 2 { 0.004 } else { 0. };
    band(m, vec3(0., 0.59, 0.), vec2(r, r), 0.042, 0.85, trim);
    band(
        m,
        vec3(0., 0.635, 0.),
        vec2(r * 0.82, r * 0.82),
        0.022,
        1.0,
        accent,
    );
    // Upgraded finial cap crown (y=1.08..1.20)
    band(
        m,
        vec3(0., 1.11, 0.),
        vec2(0.048 + 0.003 * theme as f32, 0.048 + 0.003 * theme as f32),
        0.046,
        0.66,
        trim,
    );
    if step >= 11 {
        // Bronze gear / carved jade pommel extension
        band(
            m,
            vec3(0., -0.155, 0.),
            vec2(0.040, 0.040),
            0.036,
            0.78,
            main,
        );
        for i in 0..4 {
            let a = i as f32 * TAU / 4. + if theme >= 7 { 0.4 } else { 0. };
            let d = vec3(a.cos(), 0., a.sin());
            m.block(
                d * (r + 0.009) + Vec3::Y * 0.59,
                vec3(0.018, 0.028, 0.018),
                trim,
            );
        }
    }
    if step >= 27 {
        // Floating collar halo / double tail rings on shaft
        band(
            m,
            vec3(0., -0.095, 0.),
            vec2(0.046, 0.046),
            0.018,
            1.0,
            accent,
        );
        band(m, vec3(0., 0.90, 0.), vec2(0.038, 0.038), 0.026, 0.88, trim);
    }
    if step >= 35 {
        gem(
            m,
            vec3(0., 1.21, 0.),
            Vec3::Y * 0.05,
            Vec3::X * 0.035,
            accent,
        );
    }
}

fn canopy(m: &mut Stonework, step: u16, theme: usize, phase: usize, trim: u32, accent: u32) {
    if step < 3 {
        return;
    }
    // Compact ornamental hub petals sitting cleanly inside closed radius (<= 0.095 m)
    // and crowning the center of the open parasol.
    let count = 4 + (theme / 2) * 2;
    let radius = 0.078 + if phase == 2 { 0.009 } else { 0. };
    for i in 0..count {
        let a = i as f32 * TAU / count as f32;
        let dir = vec3(a.cos(), 0., a.sin());
        gem(
            m,
            dir * radius + Vec3::Y * 0.022,
            dir * 0.024 + Vec3::Y * 0.014,
            vec3(-dir.z, 0., dir.x) * 0.016,
            if i % 2 == 0 { trim } else { accent },
        );
    }
    if theme >= 5 {
        band(
            m,
            vec3(0., 0.035, 0.),
            vec2(0.072, 0.072),
            0.018,
            0.72,
            trim,
        );
    }
}

fn tassel_mesh(m: &mut Stonework) {
    m.block(vec3(0., -0.055, 0.), vec3(0.014, 0.11, 0.014), BRASS);
    gem(
        m,
        vec3(0., -0.125, 0.),
        Vec3::Y * 0.038,
        Vec3::X * 0.034,
        MINT,
    );
    band(m, vec3(0., -0.21, 0.), vec2(0.036, 0.036), 0.12, 0.45, JADE);
    band(
        m,
        vec3(0., -0.155, 0.),
        vec2(0.026, 0.026),
        0.022,
        1.0,
        BRASS,
    );
}

pub(super) fn trophy(slot: UmbrellaSlot, h: Honor) -> Option<Mesh> {
    let mut m = Stonework::default();
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    match (slot, h) {
        (UmbrellaSlot::UTassel, Honor::Ink) => {
            m.block(vec3(0., -0.06, 0.), vec3(0.018, 0.12, 0.018), BRASS);
            gem(&mut m, vec3(0., -0.145, 0.), y * 0.052, x * 0.044, INK);
            gem(&mut m, vec3(0., -0.145, 0.), y * 0.032, z * 0.032, MINT);
            band(
                &mut m,
                vec3(0., -0.24, 0.),
                vec2(0.044, 0.044),
                0.13,
                0.42,
                0x0cb6ae,
            );
        }
        (UmbrellaSlot::UWaist, Honor::Flood) => {
            for side in [-1., 1.] {
                let p = vec3(-0.08, -0.14, 0.285 * side);
                gem(&mut m, p, x * 0.10, y * 0.16, 0xdb6331);
                gem(&mut m, p + z * side * 0.016, x * 0.055, y * 0.082, BRASS);
                gem(&mut m, p - y * 0.20, x * 0.04, y * 0.10, 0xb63824);
            }
        }
        (UmbrellaSlot::UChest, Honor::Snow | Honor::Summit) => {
            for side in [-1., 1.] {
                let p = vec3(-0.15, 0.39, side * 0.19);
                for i in 0..4 {
                    let d = vec3(
                        -0.11,
                        0.15 - i as f32 * 0.062,
                        side * if h == Honor::Snow { 0.10 } else { 0.22 },
                    );
                    gem(
                        &mut m,
                        p + d,
                        d,
                        y * 0.055,
                        if h == Honor::Summit {
                            BRASS
                        } else if i % 2 == 0 {
                            0xefffff
                        } else {
                            0x7bcaf4
                        },
                    );
                }
            }
        }
        (UmbrellaSlot::UChest, Honor::Sword) => {
            for i in 0..12 {
                let p = vec3(-0.24, 0.66 - i as f32 * 0.085, -0.34 + i as f32 * 0.062);
                m.block(
                    p,
                    vec3(0.085, 0.082, 0.14),
                    if i % 4 == 0 { BRASS } else { 0x539be8 },
                );
                gem(&mut m, p - x * 0.048, y * 0.038, z * 0.042, 0xe1f6ff);
            }
        }
        _ => return None,
    }
    Some(m.finish())
}
