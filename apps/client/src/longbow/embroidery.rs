//! 千丝引。所有局部挂点以脚底为原点，+X 为面向，+Z 为右侧。
//! 角色页、战场、八向检查图与出针特效共用这一套姿势。
use super::*;
use crate::enemy::Demon;
use std::f32::consts::{PI, TAU};

const SKIN: u32 = 0xf8bc87;
const HAIR: u32 = 0x1d1d36;
const PEARL: u32 = 0xe5dccb;
const BLUE: u32 = 0x0d5263;
const ROSE: u32 = 0x88374e;
const SILVER: u32 = 0xddffff;
const BRASS: u32 = 0xd5ae64;
const JADE: u32 = 0x8fddd4;
const FILAMENT: u32 = 0xf3d89a;

fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

struct Rig {
    hips: Vec3,
    neck: Vec3,
    twist: Quat,
    needle_grip: Vec3,
    needle_tip: Vec3,
    hoop_grip: Vec3,
    hoop: Quat,
    swing: f32,
    lean: f32,
    sway: f32,
    wave: f32,
    cast: f32,
    pull: f32,
}

impl Rig {
    fn sample(h: &Hero) -> Self {
        let phase = h.stride_at(1.) * 4.;
        let swing = if h.running() { phase.sin() } else { 0. };
        let tick = h.combat.tick;
        let time = (tick % 360) as f32 * TAU / 180.;
        let breath = time.sin();
        let mut cast = 0.;
        let mut pull = 0.;
        let mut lean = 0.;
        let mut wave = 0.;
        let mut prep = 0.;
        let mut stroke = 0.;
        let mut open = 0.;
        let mut drift = 0.;
        if let Some(a) = h.combat.silk.as_ref().and_then(|s| s.action) {
            let t = f32::from(a.age);
            let end = f32::from(a.duration);
            match a.slot {
                0 => {
                    // 三针分别平弹、低扫、高挑。伸展峰值严格跟随攻速后的命中步。
                    let hit = (end * 0.5).floor();
                    stroke = [0., -1., 1.][a.index as usize];
                    prep = ease(t / (hit * 0.56)) * (1. - ease((t / hit - 0.56) / 0.44));
                    cast = ease((t / hit - 0.54) / 0.46) * (1. - ease((t - hit) / (end - hit)));
                    drift = ((t - hit).max(0.) * PI / (end - hit)).sin();
                }
                1 => {
                    // 第三步蹬地，肩先走，绷与衣摆各晚两步跟上。
                    lean = ease(t / 4.) * (1. - ease((t - 11.) / 5.));
                    wave = ease((t - 2.) / 5.) * (1. - ease((t - 12.) / 4.));
                    prep = (PI * (t / 4.).min(1.)).sin();
                    drift = ease((t - 4.) / 5.) * (1. - ease((t - 13.) / 3.));
                }
                _ => {
                    open = ease(t / 4.) * (1. - ease((t - 4.) / 3.));
                    pull = ease((t - 4.) / 3.) * (1. - ease((t - 9.) / 13.));
                    drift = (PI * ((t - 7.) / 15.).max(0.)).sin();
                }
            }
        }
        let hips = vec3(
            0.,
            0.765 + swing.abs() * 0.038 - 0.13 * lean - 0.055 * prep - 0.05 * pull + 0.009 * breath,
            0.,
        );
        let neck = hips
            + vec3(
                0.035 + 0.175 * lean + 0.085 * cast - 0.06 * pull,
                0.495 - 0.042 * lean,
                0.038 * wave - 0.02 * stroke * cast,
            );
        let twist = Quat::from_rotation_y(
            -0.19 + 0.18 * swing - 0.33 * prep + 0.56 * cast + 0.44 * lean - 0.3 * open
                + 0.39 * pull,
        );
        let shoulder = neck - Vec3::Y * 0.052;
        let right = shoulder + twist * Vec3::Z * 0.212;
        let left = shoulder - twist * Vec3::Z * 0.212;
        let guard = right
            + vec3(
                0.265 - 0.16 * swing,
                0.08 + 0.026 * breath - 0.18 * swing.abs(),
                0.145,
            );
        let needle_grip = (guard
            + vec3(-0.19, 0.16, 0.1) * prep
            + vec3(0.09, -0.23, 0.14) * lean
            + vec3(0.08, 0.14, 0.16) * open)
            .lerp(
                right + vec3(0.59, -0.032 + stroke * 0.169, -0.11 + stroke * 0.085),
                cast,
            )
            .lerp(neck + vec3(0.297, -0.111, -0.023), pull);
        let angle =
            1.05 - cast * 1.15 + cast * stroke * 0.25 - drift * 0.52 + prep * 0.33 + pull * 0.46;
        let needle_tip = needle_grip + vec3(angle.cos(), angle.sin(), -0.19).normalize() * 0.22;
        let hoop_grip = (left
            + vec3(0.287 + 0.14 * swing, -0.20 + 0.019 * breath, -0.119)
            + vec3(-0.108, 0.12, -0.11) * cast
            + vec3(0.12, 0.18, -0.07) * open)
            .lerp(left + vec3(-0.43, -0.195, -0.185), wave)
            .lerp(neck + vec3(0.26, -0.195, -0.134), pull);
        let hoop = Quat::from_rotation_y(-0.42 + 0.8 * wave - 0.6 * open + 0.57 * pull)
            * Quat::from_rotation_x(-0.91 + 0.17 * swing + 0.21 * cast - 0.35 * open + 0.83 * pull)
            * Quat::from_rotation_z(0.42 + 0.13 * breath + 0.47 * cast - 0.8 * wave + 0.77 * pull);
        let sway = 0.05 * (time - 0.4).sin() + swing * 0.14 + 0.17 * drift;
        Self {
            hips,
            neck,
            twist,
            needle_grip,
            needle_tip,
            hoop_grip,
            hoop,
            swing,
            lean,
            sway,
            wave,
            cast,
            pull,
        }
    }
    fn rim(&self, angle: f32, radius: f32) -> Vec3 {
        self.hoop_grip + self.hoop * vec3(radius * angle.cos(), radius * angle.sin(), -0.12)
    }
    fn thread_eye(&self) -> Vec3 {
        self.rim(0.36, 0.19)
    }
}

// Low-poly lathe with variable aspect. A small flat at each pole avoids zero-area faces.
fn gem(s: &mut Stonework, center: Vec3, extent: Vec3, color: u32) {
    for i in 0..8 {
        let ring = |j: i32, y: f32, r: f32| {
            let (z, x) = (TAU * j as f32 / 8.).sin_cos();
            center + extent * vec3(x * r, y, z * r)
        };
        for (a, b, r, q) in [
            (-1., -0.76, 0.05, 0.58),
            (-0.76, -0.4, 0.58, 0.91),
            (-0.4, 0.38, 0.91, 1.),
            (0.38, 0.74, 1., 0.76),
            (0.74, 1., 0.76, 0.05),
        ] {
            s.quad(
                [
                    ring(i, a, r),
                    ring(i, b, q),
                    ring(i + 1, b, q),
                    ring(i + 1, a, r),
                ],
                1.,
                color,
            );
        }
    }
}

// Folded petals share the same design on the hairpin, pauldron and knot.
fn petals(s: &mut Stonework, center: Vec3, normal: Vec3, size: f32, n: usize, color: u32) {
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    for i in 0..n {
        let (a, b) = (i as f32 * TAU / n as f32).sin_cos();
        let radial = (a * u + b * v) * size;
        let across = normal.cross(radial) * 0.33;
        let mid = center + radial * 0.61 + normal * size * 0.19;
        let tip = center + radial + normal * size * 0.28;
        s.quad(
            [center, mid - across, tip, mid - normal * size * 0.14],
            1.,
            color,
        );
        s.quad(
            [center, mid - normal * size * 0.14, tip, mid + across],
            1.,
            color,
        );
    }
    limb(
        s,
        center,
        center + normal * size * 0.34,
        size * 0.23,
        size * 0.07,
        FILAMENT,
    );
}

mod tailoring;
use tailoring::{costume, hairpin};
pub(crate) fn write_body(s: &mut Stonework, h: &Hero, p: &Progress, tassel: bool) {
    s.clear();
    let rig = Rig::sample(h);
    costume(s, &rig, h, p, tassel);
    hairpin(s, &rig, p.look());
    tools(s, &rig, p, h.combat.tick);
}
pub(crate) fn body(h: &Hero, p: &Progress, tassel: bool) -> Mesh {
    let mut s = Stonework::default();
    write_body(&mut s, h, p, tassel);
    s.finish()
}

fn tools(s: &mut Stonework, r: &Rig, p: &Progress, tick: u64) {
    let glow = p.glow();
    let bright = if glow >= 5 { FILAMENT } else { BRASS };
    let start = r.needle_grip - (r.needle_tip - r.needle_grip) * (0.06 / 0.22);
    limb(
        s,
        start,
        r.needle_tip,
        0.017 + 0.00025 * f32::from(glow),
        0.004,
        SILVER,
    );
    let axis = (r.needle_tip - start).normalize();
    limb(s, start, start + axis * 0.037, 0.026, 0.021, bright);
    if glow >= 5 {
        limb(s, start, start - axis * 0.05, 0.013, 0.002, JADE);
    }
    let color = match p.look() {
        0..=19 => 0xb77b46,
        20..=29 => BRASS,
        _ => JADE,
    };
    // The gap between the two ferrules is always open, including at +100.
    let arc = |i: i32| 0.36 + i as f32 * (TAU - 0.72) / 18.;
    for i in 0..18 {
        let a = r.rim(arc(i), 0.19);
        let b = r.rim(arc(i + 1), 0.19);
        if i < i32::from(glow.min(18)) {
            let point = r.rim(arc(i), 0.19);
            let normal = r.hoop * Vec3::Z;
            limb(
                s,
                point - normal * 0.029,
                point + normal * 0.029,
                0.015,
                0.015,
                bright,
            );
        }
        let flash = glow >= 15 && (tick / 3) % 18 == i as u64;
        limb(
            s,
            a,
            b,
            0.023,
            0.023,
            if flash {
                SILVER
            } else if glow >= 10 && i % 3 == 1 {
                FILAMENT
            } else {
                color
            },
        );
        if p.look() == 40 {
            limb(
                s,
                r.rim(arc(i), 0.145),
                r.rim(arc(i + 1), 0.145),
                0.009,
                0.009,
                BRASS,
            );
        }
    }
    for i in [0, 18] {
        let bead = r.rim(arc(i), 0.19);
        gem(s, bead, Vec3::splat(0.031), bright);
        limb(
            s,
            r.hoop_grip,
            r.rim(arc(if i == 0 { 7 } else { 11 }), 0.19),
            0.016,
            0.013,
            BRASS,
        );
    }
    for d in [0., 0.116] {
        limb(
            s,
            r.rim(arc(5) + d, 0.19),
            r.rim(arc(13) - d, 0.19),
            0.008,
            0.008,
            FILAMENT,
        );
    }
    if glow == 20 && r.pull > 0. {
        petals(
            s,
            r.rim(0., 0.),
            r.hoop * Vec3::Z,
            0.13 * r.pull,
            8,
            FILAMENT,
        );
    }
}

fn thread(s: &mut Stonework, a: Vec3, b: Vec3, ghost: bool, pulse: f32) {
    let len = a.distance(b);
    if len < 0.001 {
        return;
    }
    if ghost {
        let n = (len * 3.5).ceil();
        for i in 0..n as usize {
            limb(
                s,
                a.lerp(b, i as f32 / n),
                a.lerp(b, (i as f32 + 0.58) / n),
                0.015,
                0.012,
                JADE,
            );
        }
        return;
    }
    // Two narrow rails instead of nested opaque cylinders, which would hide the core.
    let edge = (a - b).cross(Vec3::Y).normalize_or(Vec3::Z) * 0.017;
    for offset in [edge, -edge] {
        limb(s, a + offset, b + offset, 0.012, 0.012, BLUE);
    }
    limb(s, a, b, 0.018, 0.018, JADE);
    limb(
        s,
        a.lerp(b, pulse),
        a.lerp(b, (pulse + 0.52 / len).min(1.)),
        0.027,
        0.017,
        FILAMENT,
    );
}

pub(super) fn effects(
    s: &mut Stonework,
    h: &Hero,
    root: &Transform,
    mobs: &[Demon],
    pitch: f32,
    detail: bool,
    position: impl Fn(&Demon) -> Vec3,
) -> bool {
    let Some(silk) = h.combat.silk.as_deref() else {
        return false;
    };
    let r = Rig::sample(h);
    let mut active = false;
    // Move the markers toward the orthographic camera along the view ray. This
    // preserves the projected knot while pulled enemies close over its center.
    let toward_camera = Quat::from_rotation_x(-pitch) * Vec3::Z;
    let eye = root.transform_point(r.thread_eye());
    let tip = root.transform_point(r.needle_tip);
    if !silk.pins.is_empty() {
        let mut ends = Vec::with_capacity(4);
        for (i, &(id, _)) in silk.pins.iter().enumerate() {
            if silk.pins[..i].iter().any(|p| p.0 == id) {
                continue;
            }
            let Some(m) = mobs.iter().find(|m| m.id() == id && m.hp > 0) else {
                ends.clear();
                break;
            };
            let count = silk.pins.iter().filter(|p| p.0 == id).count();
            ends.push((position(m) + Vec3::Y * 0.9, count));
        }
        if !ends.is_empty() {
            let mut from = eye;
            for &(to, count) in ends.iter().rev() {
                thread(
                    s,
                    from,
                    to,
                    silk.speculative,
                    (h.combat.tick % 35) as f32 / 35.,
                );
                for i in 0..count {
                    let x = (i as f32 - (count - 1) as f32 * 0.5) * 0.112;
                    let a = to + vec3(x, 0.53, -0.13) + toward_camera * 0.74;
                    let b = a + vec3(0.064, 0.197, -0.045);
                    limb(s, a, b, 0.016, 0.038, BLUE);
                    limb(
                        s,
                        a + Vec3::Y * 0.051,
                        b + Vec3::Y * 0.043,
                        0.026,
                        0.032,
                        FILAMENT,
                    );
                }
                from = to;
            }
            let line = silk.points(h.feet(1.) + Vec3::Y * 0.9, mobs);
            if let Some(knot) = crate::silk::knot(&line) {
                // Verify against logical coordinates first. Draw at the interpolated intersection.
                let rendered = [ends[0].0, ends[1].0, ends[2].0, eye];
                let center = crate::silk::knot(&rendered).unwrap_or(knot);
                let pos = center + toward_camera * 1.25;
                petals(s, pos, toward_camera, 0.257, 4, BLUE);
                petals(
                    s,
                    pos + toward_camera * 0.04,
                    toward_camera,
                    0.21,
                    4,
                    FILAMENT,
                );
            }
            active = true;
        }
    }
    if let Some((target, life)) = silk.needle {
        let time = 1. - f32::from(life) / 7.;
        let a = tip.lerp(target, time);
        limb(s, a, target, 0.006, 0.037 * (1. - time), SILVER);
        if detail {
            petals(s, target, Vec3::Y, 0.154 * (1. - time), 5, SILVER);
        }
        active = true;
    }
    if let Some((center, life)) = silk.flower {
        let t = 1. - f32::from(life) / 12.;
        let radius = 0.412 * (0.37 + 0.63 * (PI * t).sin());
        let pos = center + toward_camera * 1.55 + Vec3::Y * (0.09 + t * 0.41);
        let normal = (toward_camera + Vec3::Y * 0.35).normalize();
        petals(s, pos, normal, radius, if detail { 10 } else { 4 }, JADE);
        if detail {
            petals(s, pos + normal * 0.048, normal, radius * 0.77, 8, FILAMENT);
            petals(s, pos + normal * 0.09, normal, radius * 0.48, 6, SILVER);
            if t > 0.55 {
                for i in 0..5 {
                    let (x, z) = (TAU * i as f32 / 5.).sin_cos();
                    let a = pos + vec3(x, 0.15, z) * radius;
                    limb(
                        s,
                        a.lerp(eye, (t - 0.55) * 2.),
                        a.lerp(eye, (t - 0.5) * 2.),
                        0.014,
                        0.004,
                        JADE,
                    );
                }
            }
        }
        active = true;
    }
    if let Some(a) = silk.action {
        if a.slot == 1 && (3..=14).contains(&a.age) && detail {
            for i in [-1., 1.] {
                let origin = eye + vec3(0., 0.054 * i, 0.);
                let back = root.rotation * vec3(-0.94, 0.09 * i, 0.096 * i);
                limb(s, origin, origin + back * r.wave, 0.019, 0.002, JADE);
            }
            active = true;
        } else if a.slot == 0 && a.age < a.duration / 2 {
            petals(s, tip, Vec3::Y, 0.074, 4, SILVER);
            active = true;
        }
    }
    active
}

#[cfg(test)]
mod tests;
