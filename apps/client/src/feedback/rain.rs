//! Translucent Oriental ink-wash VFX for Raincaller in the shared AlphaMode::Blend batch.
//! Palette strictly avoids enemy red/orange telegraphs (#C51131 / #FF9144).
use super::{Paint, Tint, fade, flat};
use crate::{character::CharacterId, combat::Strike, movement::Hero, progression::Progress};
use bevy::prelude::*;
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
};

const INK: Tint = [0.06, 0.09, 0.16, 1.];
const JADE: Tint = [0.08, 0.52, 0.54, 1.];
const MINT: Tint = [0.39, 0.89, 0.74, 1.];
const PAPER: Tint = [0.92, 0.91, 0.87, 1.];

fn glow_tint(glow: u8) -> Tint {
    match glow {
        0 => JADE,
        1..=4 => MINT,
        5..=8 => [0.39, 0.79, 1.0, 1.],
        9..=12 => [0.84, 0.98, 0.96, 1.],
        13..=16 => [0.72, 0.63, 1.0, 1.],
        _ => [1.0, 0.90, 0.62, 1.],
    }
}

#[derive(Default)]
struct RainTrail {
    start: u64,
    samples: Vec<Vec3>,
    seen: bool,
}

#[derive(Default)]
pub(super) struct RainTrails {
    entries: HashMap<Option<CharacterId>, RainTrail>,
}

impl RainTrails {
    pub(super) fn begin_frame(&mut self) {
        for trail in self.entries.values_mut() {
            trail.seen = false;
        }
    }

    pub(super) fn end_frame(&mut self) {
        self.entries.retain(|_, t| t.seen);
    }

    fn push(&mut self, key: Option<CharacterId>, start: u64, pos: Vec3) -> &[Vec3] {
        let entry = self.entries.entry(key).or_default();
        if entry.start != start {
            entry.start = start;
            entry.samples.clear();
        }
        entry.seen = true;
        if entry
            .samples
            .last()
            .is_none_or(|p| p.distance_squared(pos) > 0.0025)
        {
            entry.samples.push(pos);
            if entry.samples.len() > 10 {
                entry.samples.remove(0);
            }
        }
        &entry.samples
    }
}

impl Paint {
    pub(super) fn rain(
        &mut self,
        key: Option<CharacterId>,
        hero: &Hero,
        feet: Vec3,
        progress: &Progress,
        trails: &mut RainTrails,
    ) {
        let Some(r) = hero.display_rain() else {
            return;
        };
        let accent = glow_tint(progress.glow());
        let hand = feet + Vec3::Y * 0.95;

        // 1. Lv.150 lingering ink mist
        if let Some((point, ttl)) = r.mist {
            let alpha = (ttl / 24.).clamp(0., 1.);
            let floor = point - Vec3::Y * 0.78;
            self.arc(floor, Vec2::X, 360., 2.0, 0., fade(INK, 0.14 * alpha));
            self.arc(
                floor + Vec3::Y * 0.015,
                Vec2::X,
                360.,
                2.0,
                1.82,
                fade(JADE, 0.45 * alpha),
            );
            if self.detail {
                let wave = ttl.rem_euclid(20.) / 20.;
                self.arc(
                    floor + Vec3::Y * 0.03,
                    Vec2::from_angle(ttl * 0.08),
                    240.,
                    0.35 + 1.55 * wave,
                    0.22 + 1.48 * wave,
                    fade(PAPER, 0.28 * (1. - wave) * alpha),
                );
            }
        }

        // 2. Lv.180 waist wind guard
        if r.guard > 0 {
            let a = (r.guard as f32 / 90.).clamp(0.35, 1.);
            let phase = hero.display_tick() as f32 * 0.12;
            for i in 0..2 {
                let dir = Vec2::from_angle(phase + i as f32 * PI);
                self.arc(
                    feet + Vec3::Y * (0.42 + i as f32 * 0.22),
                    dir,
                    125.,
                    0.62,
                    0.50,
                    fade(if i == 0 { MINT } else { PAPER }, 0.58 * a),
                );
            }
        }

        // 3. Airborne glide cloud wisps
        if r.glide && self.detail {
            let t = (hero.display_tick() as f32 * 0.14).rem_euclid(TAU);
            for i in 0..2 {
                let dir = Vec2::from_angle(t + i as f32 * PI);
                self.arc(
                    feet + Vec3::Y * (0.18 + 0.12 * (t + i as f32).sin().abs()),
                    dir,
                    95.,
                    0.78,
                    0.64,
                    fade(PAPER, 0.30),
                );
            }
        }

        // 4. Flying parasol vortex wind field & curved return ribbon trail
        if let Some(f) = r.flight {
            let back = f.age >= f.returning();
            let center = f.pos;
            let samples = trails.push(key, f.start, center);
            if f.age >= 22. && !back {
                let floor = center - Vec3::Y * 0.83;
                // Subtle dark ink floor tint + crisp outer radius matching exact hitbox
                self.arc(floor, Vec2::X, 360., f.radius, 0., fade(INK, 0.16));
                self.arc(
                    floor + Vec3::Y * 0.015,
                    Vec2::X,
                    360.,
                    f.radius,
                    f.radius - 0.08,
                    fade(JADE, 0.88),
                );
                // Three inward-spiraling wind ribbons communicating pull vortex
                let spin = (f.age - 22.) * 0.13;
                for s in 0..3 {
                    let base_ang = spin + s as f32 * TAU / 3.;
                    let pts: [Vec3; 9] = std::array::from_fn(|k| {
                        let u = k as f32 / 8.;
                        let rad = f.radius * (0.96 - 0.68 * u);
                        let ang = base_ang + u * 1.45;
                        floor + vec3(ang.cos() * rad, 0.04 + 0.18 * u, ang.sin() * rad)
                    });
                    self.ink_ribbon(&pts, 0.16, Vec3::Y, fade(JADE, 0.65));
                    self.ink_ribbon(&pts, 0.09, Vec3::Y, fade(accent, 0.85));
                }
                // Crisp cutting pulse wave every 18 ticks
                let pulse = (f.age - 22.).rem_euclid(18.) / 18.;
                let ring_r = f.radius * (1. - pulse * 0.85);
                self.arc(
                    floor + Vec3::Y * 0.05,
                    Vec2::X,
                    360.,
                    ring_r,
                    (ring_r - 0.11).max(0.),
                    fade(
                        if pulse < 0.2 { PAPER } else { accent },
                        0.68 * (1. - pulse),
                    ),
                );
            } else if back {
                // Multi-sample curved ink return ribbon trail
                let mut buf = [Vec3::ZERO; 12];
                let mut len;
                if samples.is_empty() {
                    let tail = (center - hand).normalize_or_zero();
                    buf[0] = center + tail * 1.0;
                    buf[1] = center;
                    len = 2;
                } else {
                    let take = samples.len().min(buf.len() - 1);
                    buf[..take].copy_from_slice(&samples[samples.len() - take..]);
                    len = take;
                    if buf[len - 1].distance_squared(center) > 0.0001 {
                        buf[len] = center;
                        len += 1;
                    }
                }
                let path = &buf[..len];
                self.ink_ribbon(path, 0.42, Vec3::Y, fade(INK, 0.48));
                self.ink_ribbon(path, 0.24, Vec3::Y, fade(JADE, 0.78));
                self.ink_ribbon(path, 0.09, Vec3::Y, fade(accent, 0.96));
            } else {
                // Fast outgoing throw streak
                let tail = (hand - center).normalize_or_zero();
                let seg = [center + tail * 1.15, center + tail * 0.55, center];
                self.ink_ribbon(&seg, 0.22, Vec3::Y, fade(JADE, 0.62));
                self.ink_ribbon(&seg, 0.085, Vec3::Y, fade(accent, 0.92));
            }
        }

        // 5. Active action VFX: Ink1/2/3 & Finger1/2/3 arcs, Slide wind ribbons
        if let Some(a) = r.action {
            let t = (a.age / f32::from(a.duration).max(1.)).clamp(0., 1.);
            let forward = a.dir.normalize_or(Vec2::X);
            if a.slot == 0 {
                let skill = Strike::Ink.skill(progress);
                let reach = skill.reach + if a.index == 2 { 0.2 } else { 0. };
                let r_out = reach * (0.28 + 0.72 * t.min(0.65) / 0.65);
                let fade_out = (1. - (t - 0.35).max(0.) / 0.65).clamp(0., 1.);
                let tilt = match a.index {
                    0 => 0.16,
                    1 => -0.16,
                    _ => 0.0,
                };
                let center = feet + Vec3::Y * 0.92;
                let away = r.flight.is_some();
                self.ink_crescent(
                    center,
                    forward,
                    skill.degrees,
                    r_out,
                    if away { 0.52 } else { 0.84 },
                    tilt,
                    fade(INK, 0.52 * fade_out),
                );
                self.ink_crescent(
                    center + Vec3::Y * 0.03,
                    forward,
                    skill.degrees * 0.94,
                    r_out * 0.98,
                    if away { 0.34 } else { 0.52 },
                    tilt,
                    fade(JADE, 0.82 * fade_out),
                );
                self.ink_crescent(
                    center + Vec3::Y * 0.055,
                    forward,
                    skill.degrees * 0.88,
                    r_out * 0.96,
                    0.18,
                    tilt,
                    fade(if away { PAPER } else { accent }, 0.98 * fade_out),
                );
                if a.index == 2 && t >= 0.35 {
                    let burst = ((t - 0.35) / 0.65).clamp(0., 1.);
                    let rad = 0.55 + 2.25 * burst;
                    self.arc(
                        feet + Vec3::Y * 0.30,
                        Vec2::X,
                        360.,
                        rad,
                        (rad - 0.26).max(0.),
                        fade(INK, 0.24 * (1. - burst)),
                    );
                    self.arc(
                        feet + Vec3::Y * 0.32,
                        Vec2::X,
                        360.,
                        rad,
                        (rad - 0.09).max(0.),
                        fade(accent, 0.78 * (1. - burst)),
                    );
                }
                if self.detail {
                    // Scattered ink-feather shards riding the arc rim
                    for k in 0..5 {
                        let ang = (k as f32 - 2.) * skill.degrees.to_radians() * 0.22;
                        let dir = Vec2::from_angle(ang).rotate(forward);
                        let tip = center
                            + flat(dir) * (r_out + 0.16 * t)
                            + Vec3::Y * (tilt * (k as f32 - 2.) * 0.4);
                        let side = flat(dir.perp()) * 0.055 * fade_out;
                        let back_v = flat(dir) * 0.24 * fade_out;
                        self.tri(
                            [tip, tip - back_v + side, tip - back_v - side],
                            fade(accent, 0.85 * fade_out),
                        );
                    }
                }
            } else if a.slot == 2 {
                // Slide wind ribbons + knockback wind ring matching Breeze reach
                let fade_out = (1. - t * 0.7).clamp(0., 1.);
                let reach = Strike::Breeze.skill(progress).reach;
                let back_dir = -flat(forward);
                let perp = flat(forward.perp());
                for lane in [-0.45_f32, 0.0, 0.45] {
                    let base = feet + Vec3::Y * (0.28 + lane.abs() * 0.55) + perp * lane;
                    let pts = [
                        base + back_dir * (1.9 + 0.4 * t),
                        base + back_dir * 0.9 + Vec3::Y * 0.08,
                        base + flat(forward) * 0.25,
                    ];
                    self.ink_ribbon(
                        &pts,
                        if lane == 0. { 0.13 } else { 0.075 },
                        Vec3::Y,
                        fade(if lane == 0. { accent } else { PAPER }, 0.62 * fade_out),
                    );
                }
                self.arc(
                    feet + Vec3::Y * 0.18,
                    Vec2::X,
                    360.,
                    reach * (0.55 + 0.45 * t),
                    (reach * (0.55 + 0.45 * t) - 0.14).max(0.),
                    fade(accent, 0.55 * fade_out),
                );
            }
        }
    }

    fn ink_ribbon(&mut self, pts: &[Vec3], half_width: f32, up: Vec3, tint: Tint) {
        if pts.len() < 2 {
            return;
        }
        let n = (pts.len() - 1) as f32;
        for i in 0..pts.len() - 1 {
            let t0 = i as f32 / n;
            let t1 = (i + 1) as f32 / n;
            let seg = (pts[i + 1] - pts[i]).normalize_or(Vec3::X);
            let side = seg.cross(up).normalize_or(Vec3::Z);
            let w0 = half_width * t0;
            let w1 = half_width * t1;
            let c0 = fade(tint, t0);
            let c1 = fade(tint, t1);
            self.colored_quad(
                [
                    pts[i] - side * w0,
                    pts[i] + side * w0,
                    pts[i + 1] + side * w1,
                    pts[i + 1] - side * w1,
                ],
                [c0, c0, c1, c1],
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ink_crescent(
        &mut self,
        center: Vec3,
        dir: Vec2,
        degrees: f32,
        outer: f32,
        width: f32,
        tilt: f32,
        tint: Tint,
    ) {
        let steps = 16usize;
        let span = degrees.to_radians();
        for i in 0..steps {
            let u0 = i as f32 / steps as f32;
            let u1 = (i + 1) as f32 / steps as f32;
            let bell = |u: f32| (u * PI).sin().max(0.);
            let a0 = (u0 - 0.5) * span;
            let a1 = (u1 - 0.5) * span;
            let d0 = flat(Vec2::from_angle(a0).rotate(dir));
            let d1 = flat(Vec2::from_angle(a1).rotate(dir));
            let y0 = (u0 - 0.5) * tilt;
            let y1 = (u1 - 0.5) * tilt;
            let r_in0 = (outer - width * bell(u0)).max(0.08);
            let r_in1 = (outer - width * bell(u1)).max(0.08);
            let c0 = fade(tint, bell(u0).powf(0.7));
            let c1 = fade(tint, bell(u1).powf(0.7));
            self.colored_quad(
                [
                    center + d0 * r_in0 + Vec3::Y * y0,
                    center + d0 * outer + Vec3::Y * y0,
                    center + d1 * outer + Vec3::Y * y1,
                    center + d1 * r_in1 + Vec3::Y * y1,
                ],
                [fade(c0, 0.25), c0, c1, fade(c1, 0.25)],
            );
        }
    }
}
