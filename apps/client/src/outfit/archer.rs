//! 41-tier socket-mounted outfits, bow tassel, and endgame honor trophies for Moonchaser.
//! Follows docs/classes/archer/design.md §4.1 (10 themes × 4 phases A/B/C/D).
use super::{ArcherSlot, band, gem, plate};
use crate::{court::geometry::Stonework, endgame::Honor};
use bevy::prelude::*;
use std::f32::consts::TAU;

const MOON: u32 = 0xebf2f7;
const INK: u32 = 0x161b2e;
const BRASS: u32 = 0xe8a838;
const CRIMSON: u32 = 0xb82b27;
const CYAN: u32 = 0x62e6d6;

const MAIN_COLORS: [u32; 10] = [
    0x274068, // 0 青墨猎户
    0x5d4a3a, // 1 茶道游哨
    0x2b6e6d, // 2 芦渡飞羽
    0x8e332f, // 3 赤霞斥候
    0x1e2c44, // 4 峡关鸣镝
    0xd0dfea, // 5 北溟雪哨
    0x336f96, // 6 寒川巡狩
    0xe6e8e4, // 7 天阙云骑
    0x43357c, // 8 九霄引星
    0xedeff6, // 9 望舒逐月
];

const TRIM_COLORS: [u32; 10] = [
    0xd4a45a, // 0 兽骨铜
    0xc48b48, // 1 赤铜
    0x7ee0c6, // 2 碧玉
    0xeb9846, // 3 赤金
    0xc9a056, // 4 鎏铜
    0xe3f4ff, // 5 霜银
    0x78dcf0, // 6 冰玉
    0xf2c86b, // 7 鎏金
    0xc19ef5, // 8 星银
    0xfbe6a0, // 9 白金
];

const ACCENT_COLORS: [u32; 10] = [
    0x62c6c2, 0x99b88a, 0xe8f3ec, 0xd85542, 0x86c8e0, 0x8ab8dc, 0x9beeff, 0x3b8698, 0x9e82f8,
    0x20324e,
];

fn theme_of(step: u16) -> (usize, usize) {
    let idx = usize::from(step.saturating_sub(1));
    ((idx / 4).min(9), idx % 4)
}

pub(crate) fn gear(slot: ArcherSlot, step: u16, tassel: bool) -> Mesh {
    let mut m = Stonework::default();
    if slot == ArcherSlot::ATassel {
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
        ArcherSlot::AHead => head(&mut m, theme, phase, main, trim, accent, t),
        ArcherSlot::AChest => chest(&mut m, step, theme, phase, main, trim, accent),
        ArcherSlot::ABracer(side) => bracer(&mut m, step, side, theme, phase, main, trim, accent),
        ArcherSlot::AQuiver => quiver(&mut m, step, theme, phase, main, trim, accent),
        ArcherSlot::ACoat(side) => coat(&mut m, step, side, theme, phase, main, trim, accent, t),
        ArcherSlot::ABowRiser => bow_riser(&mut m, step, theme, phase, main, trim, accent),
        ArcherSlot::ABowLimb(side) => {
            bow_limb(&mut m, step, side, theme, phase, main, trim, accent)
        }
        ArcherSlot::ATassel | ArcherSlot::AAura => {}
    }
    m.finish()
}

fn head(m: &mut Stonework, theme: usize, phase: usize, main: u32, trim: u32, accent: u32, t: f32) {
    let band_y = 0.268;
    let p_off = phase as f32 * 0.008;
    // Slight headband crest accent so A/B/C/D transitions stay readable at battle distance.
    if phase > 0 {
        gem(
            m,
            vec3(0.185, band_y + 0.015 + p_off, 0.),
            Vec3::Y * (0.025 + p_off),
            Vec3::Z * (0.028 + p_off * 0.6),
            trim,
        );
    }
    match theme {
        0 => {
            // 青墨猎户：白羽发扣
            band(
                m,
                vec3(-0.08, 0.315, -0.04),
                vec2(0.085, 0.08),
                0.045,
                0.9,
                trim,
            );
            plate(
                m,
                [
                    vec3(-0.09, 0.33, -0.05),
                    vec3(-0.18, 0.56 + p_off, -0.06),
                    vec3(-0.12, 0.54 + p_off, -0.03),
                    vec3(-0.05, 0.35, -0.03),
                ],
                Vec3::Z * 0.008,
                MOON,
            );
        }
        1 => {
            // 茶道游哨：折巾
            band(
                m,
                vec3(-0.01, band_y, 0.),
                vec2(0.205, 0.195),
                0.068,
                0.92,
                main,
            );
            band(
                m,
                vec3(-0.01, band_y + 0.042, 0.),
                vec2(0.21, 0.20),
                0.018,
                1.04,
                trim,
            );
        }
        2 => {
            // 芦渡飞羽：芦叶冠
            band(
                m,
                vec3(-0.01, band_y + 0.02, 0.),
                vec2(0.20, 0.19),
                0.055,
                0.95,
                main,
            );
            for side in [-1., 1.] {
                plate(
                    m,
                    [
                        vec3(0.02, band_y + 0.03, side * 0.15),
                        vec3(-0.10, 0.46 + p_off, side * 0.24),
                        vec3(-0.02, 0.48 + p_off, side * 0.19),
                        vec3(0.06, band_y + 0.06, side * 0.12),
                    ],
                    Vec3::Z * side * 0.008,
                    accent,
                );
            }
        }
        3 => {
            // 赤霞斥候：赤带
            band(
                m,
                vec3(-0.01, band_y, 0.),
                vec2(0.208, 0.198),
                0.065,
                0.98,
                CRIMSON,
            );
            gem(
                m,
                vec3(0.19, band_y + 0.01, 0.),
                Vec3::Y * 0.048,
                Vec3::Z * 0.058,
                trim,
            );
            plate(
                m,
                [
                    vec3(-0.18, band_y + 0.01, 0.04),
                    vec3(-0.34 - p_off, 0.18, 0.10),
                    vec3(-0.30 - p_off, 0.12, 0.07),
                    vec3(-0.17, band_y - 0.02, 0.02),
                ],
                Vec3::Z * 0.009,
                accent,
            );
        }
        4 => {
            // 峡关鸣镝：雁翎簪
            band(
                m,
                vec3(-0.01, band_y + 0.02, 0.),
                vec2(0.202, 0.194),
                0.06,
                0.9,
                INK,
            );
            m.block(vec3(-0.08, 0.34, 0.), vec3(0.025, 0.025, 0.36), trim);
            for side in [-1., 1.] {
                gem(
                    m,
                    vec3(-0.11, 0.42 + p_off, side * 0.17),
                    Vec3::Y * 0.095,
                    Vec3::X * 0.045,
                    accent,
                );
            }
        }
        5 => {
            // 北溟雪哨：白绒额带
            band(
                m,
                vec3(-0.01, band_y + 0.01, 0.),
                vec2(0.218, 0.210),
                0.072,
                0.96,
                0xf2f7fb,
            );
            band(
                m,
                vec3(-0.01, band_y + 0.055, 0.),
                vec2(0.205, 0.198),
                0.022,
                1.02,
                trim,
            );
        }
        6 => {
            // 寒川巡狩：冰玉冠
            band(
                m,
                vec3(-0.04, 0.31, 0.),
                vec2(0.155, 0.150),
                0.095,
                0.82,
                main,
            );
            for i in 0..3 {
                let a = (i as f32 - 1.) * 0.5;
                gem(
                    m,
                    vec3(-0.01 + a.cos() * 0.08, 0.43 + p_off, a * 0.22),
                    Vec3::Y * 0.085,
                    Vec3::Z * 0.036,
                    accent,
                );
            }
        }
        7 => {
            // 天阙云骑：云纹束冠
            band(
                m,
                vec3(-0.03, 0.31, 0.),
                vec2(0.165, 0.160),
                0.105,
                0.88,
                trim,
            );
            for side in [-1., 1.] {
                plate(
                    m,
                    [
                        vec3(-0.02, 0.32, side * 0.14),
                        vec3(-0.12, 0.44 + p_off, side * 0.28),
                        vec3(-0.02, 0.49 + p_off, side * 0.24),
                        vec3(0.06, 0.36, side * 0.13),
                    ],
                    Vec3::Z * side * 0.010,
                    MOON,
                );
            }
        }
        8 => {
            // 九霄引星：星冠
            band(
                m,
                vec3(-0.02, 0.30, 0.),
                vec2(0.185, 0.178),
                0.10,
                0.84,
                main,
            );
            for i in 0..5 {
                let ang = (i as f32 - 2.) * 0.55;
                let dir = vec3(ang.cos(), 0., ang.sin());
                gem(
                    m,
                    vec3(-0.02, 0.43 + p_off + (i == 2) as u8 as f32 * 0.04, 0.) + dir * 0.14,
                    Vec3::Y * 0.09,
                    vec3(-dir.z, 0., dir.x) * 0.032,
                    if i % 2 == 0 { trim } else { accent },
                );
            }
        }
        _ => {
            // 望舒逐月：弦月冠（两段断开弦月）
            band(
                m,
                vec3(-0.02, 0.30, 0.),
                vec2(0.19, 0.182),
                0.092,
                0.86,
                MOON,
            );
            for side in [-1., 1.] {
                let z0 = side * (0.08 + 0.02 * t);
                plate(
                    m,
                    [
                        vec3(-0.02, 0.36, z0),
                        vec3(-0.05, 0.52 + p_off, side * 0.26),
                        vec3(-0.09, 0.58 + p_off, side * 0.18),
                        vec3(-0.04, 0.42, z0 * 0.9),
                    ],
                    Vec3::Z * side * 0.012,
                    trim,
                );
            }
            gem(
                m,
                vec3(0.06, 0.46 + p_off, 0.),
                Vec3::Y * 0.065,
                Vec3::Z * 0.045,
                CYAN,
            );
        }
    }
}

fn chest(
    m: &mut Stonework,
    step: u16,
    theme: usize,
    phase: usize,
    main: u32,
    trim: u32,
    accent: u32,
) {
    if step < 2 {
        return;
    }
    let scale = 1.0 + f32::from(step) * 0.002 + phase as f32 * 0.006;
    // Narrow left/right shoulder guards keeping archer silhouette sleeker than Swordsman.
    if step >= 6 {
        // B phase starts introducing single left-shoulder armor, higher tiers balance both.
        let both = theme >= 2 || phase >= 2;
        for side in [-1., 1.] {
            if !both && side > 0. {
                continue;
            }
            let h = if theme >= 7 { 0.075 } else { 0.048 };
            let r = 0.095 * scale;
            band(
                m,
                vec3(0.0, 0.445, side * 0.195),
                vec2(r, r * 0.88),
                h,
                0.78,
                main,
            );
            band(
                m,
                vec3(0.0, 0.420, side * 0.205),
                vec2(r * 1.05, r * 0.92),
                0.018,
                1.0,
                trim,
            );
            if theme >= 6 {
                plate(
                    m,
                    [
                        vec3(-0.04, 0.47, side * 0.21),
                        vec3(-0.02, 0.56, side * 0.30),
                        vec3(0.06, 0.50, side * 0.27),
                        vec3(0.05, 0.44, side * 0.21),
                    ],
                    Vec3::Z * side * 0.009,
                    if theme == 9 { MOON } else { accent },
                );
            }
        }
    }
    // Chest clasp / fur collar / flowing mantle upgrade
    if theme >= 4 || phase >= 1 {
        band(
            m,
            vec3(0.01, 0.468, 0.0),
            vec2(0.185 * scale, 0.210 * scale),
            if theme == 5 { 0.078 } else { 0.042 },
            0.94,
            if theme == 5 { 0xf4f8fc } else { trim },
        );
    }
    if theme >= 7 {
        gem(
            m,
            vec3(0.155, 0.335, 0.0),
            Vec3::Y * 0.048,
            Vec3::Z * 0.056,
            accent,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn bracer(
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
    let s = side as f32;
    let is_bow_arm = side < 0; // Left arm holds bow & wears heavier string guard!
    let rad = (if is_bow_arm { 0.088 } else { 0.074 }) + phase as f32 * 0.0025;
    let h = if is_bow_arm { 0.165 } else { 0.115 };
    band(m, vec3(0.0, -0.17, 0.0), vec2(rad, rad), h, 0.90, main);
    band(
        m,
        vec3(0.0, -0.17 + h * 0.46, 0.0),
        vec2(rad * 1.06, rad * 1.06),
        0.020,
        1.0,
        trim,
    );
    if is_bow_arm && step >= 10 {
        plate(
            m,
            [
                vec3(0.055, -0.09, -0.04),
                vec3(0.072, -0.11, 0.0),
                vec3(0.068, -0.25, 0.0),
                vec3(0.055, -0.24, -0.04),
            ],
            Vec3::X * 0.009,
            accent,
        );
    } else if !is_bow_arm && theme >= 8 {
        gem(
            m,
            vec3(0.0, -0.16, s * rad),
            Vec3::Y * 0.045,
            Vec3::X * 0.032,
            accent,
        );
    }
}

fn tilted_band(
    m: &mut Stonework,
    center: Vec3,
    rot: Quat,
    r: Vec2,
    height: f32,
    taper: f32,
    color: u32,
) {
    let ring = |s: f32, y: f32| -> [Vec3; 8] {
        std::array::from_fn(|i| {
            let a = (i as f32 + 0.5) * TAU / 8.;
            let local = vec3(a.cos() * r.x * s, y, a.sin() * r.y * s);
            center + rot * local
        })
    };
    let b = ring(1., -height * 0.5);
    let t = ring(taper, height * 0.5);
    for i in 0..8 {
        let j = (i + 1) % 8;
        m.quad([b[i], t[i], t[j], b[j]], 1., color);
    }
    for i in [1, 3, 5] {
        m.quad([b[0], b[i], b[i + 1], b[i + 2]], 1., color);
        m.quad([t[0], t[i], t[i + 1], t[i + 2]], -1., color);
    }
}

fn quiver(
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
    let q_rot = Quat::from_rotation_arc(Vec3::Y, vec3(-0.2823, 0.8688, 0.4067).normalize());
    let r = 0.112 + f32::from(step) * 0.0005 + phase as f32 * 0.003;
    let rim_p = q_rot * vec3(0., 0.275, 0.);
    tilted_band(m, rim_p, q_rot, vec2(r, r * 0.94), 0.062, 1.0, trim);
    if theme >= 2 {
        // Fanning white/accent plumes coaxially out of the quiver mouth (C phase+)
        let normal = q_rot * (Vec3::Z * 0.008);
        for i in 0..3 {
            let a = (i as f32 - 1.) * 0.36;
            let base = q_rot * vec3(a * 0.075, 0.29, 0.02);
            let tip = q_rot * vec3(a * 0.16, 0.51 + phase as f32 * 0.015, 0.05);
            let w_dir = q_rot * Vec3::X;
            plate(
                m,
                [
                    base,
                    base + w_dir * 0.032,
                    tip + w_dir * 0.024,
                    tip - w_dir * 0.018,
                ],
                normal,
                if i == 1 { accent } else { MOON },
            );
        }
    }
    if theme >= 6 {
        // Coaxial twin quiver sleeve / crescent casing
        let sec = q_rot * vec3(-0.078, 0.02, 0.055);
        tilted_band(m, sec, q_rot, vec2(0.064, 0.064), 0.42, 0.86, main);
    }
    if theme == 9 {
        // Disjoint crescent moon halo arcs framing the quiver mouth (never closed shield)
        for sign in [-1., 1.] {
            for s in 0..5 {
                let a0 = sign * (0.28 + s as f32 * 0.20);
                let a1 = sign * (0.28 + (s + 1) as f32 * 0.20);
                let p0 = rim_p + q_rot * vec3(a0.sin() * 0.19, a0.cos() * 0.14, -0.05);
                let p1 = rim_p + q_rot * vec3(a1.sin() * 0.19, a1.cos() * 0.14, -0.05);
                let h = q_rot * (Vec3::Y * 0.016);
                m.quad([p0 - h, p0 + h, p1 + h, p1 - h], 1., trim);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn coat(
    m: &mut Stonework,
    step: u16,
    side: i8,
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
    let s = side as f32;
    let flare = 0.03 + 0.10 * t + phase as f32 * 0.01;
    let len = 0.34 + 0.14 * t + phase as f32 * 0.012;
    let w = 0.12 + 0.04 * t;
    // Outer swallow-tail overlay panel mounted onto CoatR (+1) / CoatL (-1)
    plate(
        m,
        [
            vec3(-0.02, -0.01, s * -0.03),
            vec3(0.06, -0.02, s * -0.02),
            vec3(0.04, -len * 0.85, s * (w + flare * 0.4)),
            vec3(-0.20 - flare, -len, s * (w * 0.55)),
        ],
        Vec3::Z * (s * 0.012),
        main,
    );
    plate(
        m,
        [
            vec3(-0.16 - flare, -len + 0.03, s * (w * 0.55)),
            vec3(0.03, -len * 0.83, s * (w + flare * 0.38)),
            vec3(0.03, -len * 0.78, s * (w + flare * 0.34)),
            vec3(-0.15 - flare, -len + 0.07, s * (w * 0.50)),
        ],
        Vec3::Z * (s * 0.014),
        if theme == 9 { trim } else { accent },
    );
}

fn bow_riser(
    m: &mut Stonework,
    step: u16,
    theme: usize,
    phase: usize,
    main: u32,
    trim: u32,
    accent: u32,
) {
    if step < 2 {
        return;
    }
    let p_off = phase as f32 * 0.005;
    // Outer riser sleeve & sculpted arrow shelf shell
    band(
        m,
        vec3(0.0, 0.0, 0.0),
        vec2(0.038 + p_off, 0.029 + p_off * 0.5),
        0.16,
        0.95,
        main,
    );
    for sign in [-1., 1.] {
        band(
            m,
            vec3(0.004, sign * 0.095, 0.0),
            vec2(0.044 + p_off, 0.033),
            0.030,
            1.02,
            trim,
        );
    }
    if theme >= 3 {
        // Ornate riser front crest guard
        plate(
            m,
            [
                vec3(0.032, 0.08, 0.01),
                vec3(0.075 + p_off, 0.03, 0.01),
                vec3(0.075 + p_off, -0.05, 0.01),
                vec3(0.032, -0.08, 0.01),
            ],
            Vec3::Z * 0.010,
            if theme == 9 { MOON } else { trim },
        );
    }
    if theme >= 8 {
        gem(
            m,
            vec3(0.078, 0.02, 0.0),
            Vec3::Y * 0.042,
            Vec3::X * 0.030,
            accent,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn bow_limb(
    m: &mut Stonework,
    step: u16,
    side: i8,
    theme: usize,
    phase: usize,
    main: u32,
    trim: u32,
    accent: u32,
) {
    let s = side as f32;
    let p_off = phase as f32 * 0.006;
    // Spine backing plates riding directly along BowLimbU (+Y) or BowLimbL (-Y) so they bend cleanly.
    let spread = 0.010 + f32::from(step) * 0.0008 + p_off;
    let spine_col = if theme >= 5 { main } else { trim };
    plate(
        m,
        [
            vec3(0.020, s * 0.02, 0.0),
            vec3(0.050 + spread, s * 0.21, 0.0),
            vec3(0.008, s * 0.19, 0.0),
            vec3(-0.014, s * 0.02, 0.0),
        ],
        Vec3::Z * 0.020,
        spine_col,
    );
    plate(
        m,
        [
            vec3(0.008, s * 0.19, 0.0),
            vec3(0.050 + spread, s * 0.21, 0.0),
            vec3(-0.002 + spread, s * 0.43, 0.0),
            vec3(-0.042, s * 0.41, 0.0),
        ],
        Vec3::Z * 0.020,
        spine_col,
    );
    // Siyah tip cap upgrade (A phase+)
    plate(
        m,
        [
            vec3(-0.105, s * 0.56, 0.0),
            vec3(-0.178 - p_off, s * 0.655, 0.0),
            vec3(-0.145 - p_off, s * 0.680, 0.0),
            vec3(-0.078, s * 0.585, 0.0),
        ],
        Vec3::Z * 0.016,
        trim,
    );
    if theme >= 2 {
        // Winged feather fin / recurve vane at mid-limb
        plate(
            m,
            [
                vec3(0.022, s * 0.28, 0.0),
                vec3(0.088 + spread, s * 0.42, 0.0),
                vec3(0.036 + spread * 0.5, s * 0.48, 0.0),
                vec3(-0.015, s * 0.36, 0.0),
            ],
            Vec3::Z * 0.012,
            accent,
        );
    }
    if theme == 9 {
        // Disjoint outer lunar crescent arc (two open segments, never a shield)
        for seg in 0..5 {
            let u0 = seg as f32 / 5.;
            let u1 = (seg + 1) as f32 / 5.;
            let a0 = 0.25 + u0 * 1.1;
            let a1 = 0.25 + u1 * 1.1;
            let p0 = vec3(0.015 + a0.sin() * 0.078, s * (0.14 + u0 * 0.44), 0.);
            let p1 = vec3(0.015 + a1.sin() * 0.078, s * (0.14 + u1 * 0.44), 0.);
            m.quad(
                [
                    p0 - Vec3::X * 0.015,
                    p0 + Vec3::X * 0.015,
                    p1 + Vec3::X * 0.015,
                    p1 - Vec3::X * 0.015,
                ],
                1.,
                trim,
            );
        }
    }
}

fn tassel_mesh(m: &mut Stonework) {
    // Crimson bow tassel hanging from BowTassel socket under lower riser collar.
    m.block(vec3(0., -0.045, 0.), vec3(0.018, 0.09, 0.018), BRASS);
    gem(
        m,
        vec3(0., -0.105, 0.),
        Vec3::Y * 0.036,
        Vec3::X * 0.034,
        BRASS,
    );
    for i in 0..5 {
        let a = i as f32 * TAU / 5.;
        let p = vec3(a.cos() * 0.014, -0.18, a.sin() * 0.014);
        m.block(p, vec3(0.016, 0.12, 0.016), CRIMSON);
    }
}

pub(super) fn trophy(slot: ArcherSlot, h: Honor) -> Option<Mesh> {
    let mut m = Stonework::default();
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    match (slot, h) {
        (ArcherSlot::ATassel, Honor::Ink) => {
            m.block(vec3(0., -0.05, 0.), vec3(0.018, 0.10, 0.018), BRASS);
            gem(&mut m, vec3(0., -0.12, 0.), y * 0.048, x * 0.040, INK);
            gem(&mut m, vec3(0., -0.12, 0.), y * 0.030, z * 0.030, CYAN);
            band(
                &mut m,
                vec3(0., -0.21, 0.),
                vec2(0.040, 0.040),
                0.12,
                0.42,
                0x0cb6ae,
            );
        }
        (ArcherSlot::ACoat(side), Honor::Flood) => {
            let s = side as f32;
            let p = vec3(-0.08, -0.12, s * 0.11);
            gem(&mut m, p, x * 0.09, y * 0.15, 0xdb6331);
            gem(&mut m, p + z * (s * 0.016), x * 0.05, y * 0.075, BRASS);
            gem(&mut m, p - y * 0.18, x * 0.038, y * 0.095, 0xb63824);
        }
        (ArcherSlot::AChest, Honor::Snow | Honor::Summit) => {
            for side in [-1., 1.] {
                let p = vec3(-0.14, 0.39, side * 0.18);
                for i in 0..4 {
                    let d = vec3(
                        -0.11,
                        0.14 - i as f32 * 0.06,
                        side * if h == Honor::Snow { 0.10 } else { 0.21 },
                    );
                    gem(
                        &mut m,
                        p + d,
                        d,
                        y * 0.052,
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
        (ArcherSlot::AChest, Honor::Sword) => {
            for i in 0..10 {
                let p = vec3(-0.22, 0.62 - i as f32 * 0.09, -0.32 + i as f32 * 0.066);
                m.block(
                    p,
                    vec3(0.078, 0.078, 0.13),
                    if i % 4 == 0 { BRASS } else { 0x539be8 },
                );
                gem(&mut m, p - x * 0.044, y * 0.034, z * 0.038, 0xe1f6ff);
            }
        }
        _ => return None,
    }
    Some(m.finish())
}
