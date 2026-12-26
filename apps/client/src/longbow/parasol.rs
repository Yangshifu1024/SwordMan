//! 听雨的程序化骨架。开合由同一组辐条驱动，手柄与手掌共用握点。
use super::*;
use std::f32::consts::{PI, TAU};
const PAPER: u32 = 0xeae8df;
const JADE: u32 = 0x157a7e;
const DARK: u32 = 0x1a2234;
const BRASS: u32 = 0xe8a838;

fn glow(p: &Progress) -> u32 {
    [JADE, 0x63e3bc, 0x63caff, 0xc6fff9, 0xb9a1ff, 0xffe298][usize::from(p.glow().div_ceil(4))]
}
struct Canopy {
    grip: Vec3,
    axis: Vec3,
    open: f32,
    spin: f32,
}
impl Canopy {
    fn draw(&self, s: &mut Stonework, p: &Progress, tassel: bool) {
        let Self {
            grip,
            axis,
            open,
            spin,
        } = *self;
        let tail = grip - axis * 0.18;
        let crown = grip + axis * (1.12 - 0.28 * open);
        let n = match p.look() {
            0..=6 => 8,
            7..=14 => 10,
            15..=26 => 12,
            _ => 16,
        };
        let u = axis.any_orthonormal_vector();
        let v = axis.cross(u);
        let rim = |i: i32| {
            let (a, b) = (TAU * i as f32 / n as f32 + spin).sin_cos();
            crown + (u * a + v * b) * (0.105 + 0.485 * open) - axis * (0.88 - 0.68 * open)
        };
        let accent = glow(p);
        limb(s, tail, crown, 0.029, 0.022, DARK);
        limb(s, tail, tail + axis * 0.08, 0.046, 0.04, BRASS);
        limb(
            s,
            crown - axis * 0.04,
            crown + axis * 0.06,
            0.067,
            0.026,
            accent,
        );
        for i in 0..n {
            let a = rim(i);
            let b = rim(i + 1);
            let l = crown.lerp(a, 0.84);
            let r = crown.lerp(b, 0.84);
            let shade = if (i + i32::from(p.look() / 4)) % 3 == 0 {
                0xb0d5cb
            } else {
                PAPER
            };
            s.quad([crown.lerp(a, 0.02), l, r, crown.lerp(b, 0.02)], 1., shade);
            s.quad([l, a, b, r], 1., if i % 2 == 0 { JADE } else { DARK });
            limb(
                s,
                crown,
                a,
                0.009,
                0.013,
                if i % 2 == 0 { BRASS } else { DARK },
            );
            limb(s, a, b, 0.009 + f32::from(p.glow()) * 0.0006, 0.009, accent);
            if p.look() >= 4 {
                let mid = (l + r) * 0.5;
                s.quad(
                    [
                        l,
                        mid.lerp(crown, 0.18 + 0.13 * (i % 3) as f32) + axis * 0.006,
                        r,
                        mid + axis * 0.007,
                    ],
                    1.,
                    JADE,
                );
            }
        }
        if p.glow() > 0 {
            let bands = usize::from(p.glow().div_ceil(4));
            for j in 0..bands {
                let base = crown - axis * (0.10 + j as f32 * 0.045);
                limb(s, base, base + axis * 0.021, 0.079, 0.078, accent);
            }
        }
        if tassel {
            let knot = tail - Vec3::Y * 0.17;
            limb(s, tail, knot, 0.012, 0.012, BRASS);
            limb(s, knot, knot - Vec3::Y * 0.11, 0.052, 0.024, 0x5fe4bd);
        }
    }
}

pub(super) fn body(h: &Hero, p: &Progress, tassel: bool) -> Mesh {
    let mut s = Stonework::default();
    let look = f32::from(p.look());
    let cloth = [
        JADE, 0x397c95, 0x326e70, 0x9a5061, 0x365366, 0x648ba2, 0x4aa4bb, 0x46649e, 0x7054a0,
        0x657390, 0x478e8e,
    ][usize::from(p.look() / 4)];
    let trim = [
        BRASS, 0x74d8bf, 0x305957, 0xdfa349, 0xe6c482, 0xc4edff, 0x88c2e9, 0xf5cf7c, 0xc5a1ef,
        0xe6e9ff, 0xfce9a2,
    ][usize::from(p.look().div_ceil(4))];
    let stride = if h.running() {
        (h.stride_at(1.) * 4.).sin()
    } else {
        0.
    };
    let rain = h.combat.rain.as_deref();
    let act = rain.and_then(|r| r.action);
    let away = rain.is_some_and(|r| r.flight.is_some());
    let glide = rain.is_some_and(|r| r.glide()) && !h.grounded;
    let phase = act.map_or(0., |a| f32::from(a.age) / f32::from(a.duration));
    let force = (phase * PI).sin();
    let slide = act.is_some_and(|a| a.slot == 2);
    let cast = act.is_some_and(|a| a.slot == 1);
    let open = if glide {
        1.
    } else if act.is_some_and(|a| a.slot == 0 && a.index == 2) {
        force
    } else if cast {
        (phase * 3.).min(1.)
    } else {
        0.
    };
    let hips = Vec3::Y * (0.73 + stride.abs() * 0.04);
    let chest = hips + vec3(if slide { 0.19 * force } else { 0. }, 0.43, 0.);
    let face = chest + Vec3::Y * 0.29;
    let grip = if glide {
        chest + vec3(0.17, 0.35, 0.28)
    } else {
        chest
            + vec3(
                0.34 + 0.29 * force,
                -0.15 + force * 0.22,
                0.31 - force * 0.22,
            )
    };
    for side in [-1., 1.] {
        let hip = hips + Vec3::Z * side * 0.11;
        let foot = vec3(
            (0.1 + stride * 0.24) * side,
            if h.grounded {
                0.09 + (side * stride).max(0.) * 0.16
            } else {
                0.22 + side * 0.08
            },
            side * 0.15,
        );
        let knee = hip.lerp(foot, 0.55) + Vec3::X * 0.08;
        limb(&mut s, hip, knee, 0.12, 0.095, cloth);
        limb(&mut s, knee, foot, 0.103, 0.07, DARK);
        s.block(foot + Vec3::X * 0.035, vec3(0.25, 0.14, 0.16), DARK);
        let hem = hip + vec3(-0.22 - stride * side * 0.08, -0.36, side * 0.13);
        limb(&mut s, hip, hem, 0.14, 0.13, cloth);
        limb(&mut s, hem, hem - Vec3::Y * 0.043, 0.13, 0.14, PAPER);
        let shoulder = chest + Vec3::Z * side * 0.21;
        let hand = if side > 0. {
            grip
        } else {
            chest + vec3(0.14 - force * 0.34, -0.24 + force * 0.25, -0.44)
        };
        let elbow = shoulder.lerp(hand, 0.54) + vec3(-0.085, -0.12, side * 0.09);
        limb(&mut s, shoulder, elbow, 0.115, 0.13, cloth);
        limb(&mut s, elbow, hand, 0.14, 0.135 + look * 0.001, PAPER);
        limb(&mut s, hand.lerp(elbow, 0.16), hand, 0.146, 0.127, JADE);
        if p.look() >= 2 {
            limb(
                &mut s,
                hand.lerp(elbow, 0.22),
                hand.lerp(elbow, 0.16),
                0.154,
                0.152,
                trim,
            );
        }
        if p.look() >= 4 {
            let end = hem + vec3(-0.15 - stride * 0.03, -0.12 - look * 0.003, side * 0.055);
            limb(&mut s, hem, end, 0.115, 0.045, trim);
        }
        s.block(hand, Vec3::splat(0.135), SKIN);
        if away && side > 0. {
            for z in [-0.022, 0.022] {
                let point = hand + Vec3::Z * z;
                limb(&mut s, point, point + Vec3::X * 0.175, 0.024, 0.018, SKIN);
            }
        }
    }
    s.taper(hips - Vec3::Y * 0.21, hips, 0.29, 0.17, 8, cloth);
    s.taper(hips, chest, 0.18, 0.25, 8, cloth);
    s.taper(hips, hips + Vec3::Y * 0.082, 0.197, 0.205, 8, DARK);
    s.block(hips + vec3(0.2, 0.045, 0.), vec3(0.05, 0.08, 0.1), BRASS);
    limb(&mut s, chest + Vec3::Y * 0.06, face, 0.157, 0.203, SKIN);
    limb(&mut s, face, face + Vec3::Y * 0.14, 0.24, 0.18, DARK);
    s.block(
        face + vec3(0.185, -0.053, 0.),
        vec3(0.04, 0.027, 0.19),
        DARK,
    );
    limb(
        &mut s,
        face - Vec3::X * 0.15,
        face + vec3(-0.29, -0.51, 0.),
        0.136,
        0.055,
        DARK,
    );
    let bun = face + Vec3::Y * (0.19 + look * 0.001);
    limb(
        &mut s,
        face + Vec3::Y * 0.12,
        bun + Vec3::Y * 0.08,
        0.09,
        0.115,
        DARK,
    );
    limb(
        &mut s,
        bun - Vec3::Z * 0.18,
        bun + vec3(0., 0.04, 0.24),
        0.022,
        0.037,
        BRASS,
    );
    if p.look() >= 9 {
        for side in [-1., 1.] {
            let hairpin = bun + vec3(-0.06, 0.02, side * 0.19);
            limb(
                &mut s,
                hairpin,
                hairpin + vec3(-0.07, 0.1, side * 0.10),
                0.058,
                0.009,
                trim,
            );
            limb(
                &mut s,
                hairpin,
                hairpin - Vec3::Y * (0.12 + look * 0.003),
                0.01,
                0.023,
                trim,
            );
        }
    }
    if p.look() >= 5 {
        s.taper(face + Vec3::Y * 0.09, bun, 0.34, 0.13, 10, PAPER);
    }
    if !away {
        let angle = if glide {
            32_f32.to_radians()
        } else {
            1.05 + force * 0.51
        };
        let axis = Quat::from_rotation_y(if cast { 0. } else { force * 1.25 - 0.36 })
            * vec3(angle.sin(), angle.cos(), 0.);
        Canopy {
            grip,
            axis,
            open,
            spin: phase * PI,
        }
        .draw(&mut s, p, tassel);
    }
    s.finish()
}

pub(super) fn effects(
    s: &mut Stonework,
    h: &Hero,
    p: &Progress,
    tassel: bool,
    detail: bool,
) -> bool {
    let Some(r) = &h.combat.rain else {
        return false;
    };
    let mut active = false;
    if let Some((point, ttl)) = r.mist {
        s.ring(point - Vec3::Y * 0.78, 2., 0.025, 20, 0x87badd);
        if detail {
            s.ring(
                point - Vec3::Y * 0.7,
                0.3 + 1.65 * (f32::from(ttl % 20) / 20.),
                0.018,
                16,
                JADE,
            );
        }
        active = true;
    }
    if r.guard > 0 {
        s.ring(h.feet(1.) + Vec3::Y * 0.32, 0.51, 0.035, 12, 0xd1fbf5);
        active = true;
    }
    if let Some(f) = &r.flight {
        let back = f.age >= f.returning();
        let center = f.pos;
        Canopy {
            // 伞面抬至怪群肩线上方，伞柄仍指向地面判定中心。
            grip: center
                + Vec3::Y
                    * (0.46
                        * ((f.age - 8) as f32 / 14.)
                            .min(1.)
                            .min((center - h.feet(1.) - Vec3::Y * 0.9).length() / 1.2)
                        - 0.20),
            axis: Vec3::Y,
            open: 1.,
            spin: f.age as f32 * 0.31,
        }
        .draw(s, p, tassel);
        if f.age >= 22 && !back {
            let foot = center - Vec3::Y * 0.83;
            s.ring(foot, f.radius, 0.039, 40, 0x44bec3);
            if detail {
                let t = f32::from((f.age - 22) % 18) / 18.;
                s.ring(
                    foot + Vec3::Y * 0.04,
                    f.radius * (1. - t),
                    0.025,
                    32,
                    glow(p),
                );
            }
        } else if back {
            let tail = (center - h.feet(1.) - Vec3::Y * 0.9).normalize_or_zero();
            limb(s, center, center + tail * 0.92, 0.083, 0.012, glow(p));
        }
        active = true;
    }
    if let Some(a) = r.action
        && a.slot != 1
    {
        let t = a.age as f32 / a.duration as f32;
        let center = h.feet(1.) + Vec3::Y * 0.85;
        if a.slot == 0 {
            let skill = crate::combat::Strike::Ink.skill(p);
            let radius = (skill.reach + if a.index == 2 { 0.2 } else { 0. }) * t.min(0.5) * 2.;
            if a.index == 2 && t >= 0.4 {
                s.ring(center - Vec3::Y * 0.53, 2.8, 0.037, 24, JADE);
            }
            let dir = vec3(a.dir.x, 0., a.dir.y);
            let point = |i: i32| {
                center
                    + Quat::from_rotation_y((i as f32 - 6.) * skill.degrees.to_radians() / 12.)
                        * dir
                        * radius
            };
            for i in 0..12 {
                limb(s, point(i), point(i + 1), 0.016, 0.035, glow(p));
            }
        } else {
            s.ring(
                center - Vec3::Y * 0.68,
                crate::combat::Strike::Breeze.skill(p).reach,
                0.05,
                18,
                glow(p),
            );
        }
        active = true;
    }
    active
}
