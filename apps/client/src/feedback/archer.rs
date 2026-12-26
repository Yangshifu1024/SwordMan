//! Translucent moon-wash combat VFX for Moonchaser in the shared AlphaMode::Blend batch.
//! Palette strictly avoids enemy red/orange telegraphs (#C51131 / #FF9144).
use super::{Paint, Tint, fade, flat};
use crate::{movement::Hero, progression::Progress};
use bevy::prelude::*;
use std::f32::consts::PI;

const TEAL: Tint = [0.11, 0.56, 0.60, 1.];
const CYAN: Tint = [0.38, 0.96, 0.92, 1.];
const MOON: Tint = [0.92, 0.97, 0.99, 1.];
const PALE_GOLD: Tint = [1.0, 0.89, 0.56, 1.];

fn glow_tint(glow: u8) -> Tint {
    match glow {
        0 => TEAL,
        1..=4 => [0.38, 0.92, 0.82, 1.],
        5..=8 => [0.36, 0.78, 1.0, 1.],
        9..=12 => [0.86, 0.97, 0.98, 1.],
        13..=16 => [0.64, 0.58, 1.0, 1.],
        _ => PALE_GOLD,
    }
}

#[allow(clippy::too_many_arguments)]
fn ribbon_arc(
    paint: &mut Paint,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    radius_x: f32,
    radius_y: f32,
    span: f32,
    half_w: f32,
    tint: Tint,
) {
    const SEG: usize = 8;
    let pts: [Vec3; SEG + 1] = std::array::from_fn(|i| {
        let a = -span + (2. * span) * i as f32 / SEG as f32;
        center + right * (a.cos() * radius_x) + up * (a.sin() * radius_y)
    });
    for i in 0..SEG {
        let a = pts[i];
        let b = pts[i + 1];
        let dir = (b - a).normalize_or(up);
        let out = right.cross(up).normalize_or(Vec3::X);
        let perp = dir.cross(out).normalize_or(right) * half_w;
        let taper = ((i as f32 + 0.5) / SEG as f32 * PI).sin().max(0.);
        let c = fade(tint, taper);
        paint.quad([a - perp, b - perp, b + perp, a + perp], c);
    }
}

fn star_glint(paint: &mut Paint, center: Vec3, axis_a: Vec3, axis_b: Vec3, tint: Tint) {
    paint.quad(
        [
            center - axis_a,
            center + axis_b,
            center + axis_a,
            center - axis_b,
        ],
        tint,
    );
}

fn feather_vane(paint: &mut Paint, base: Vec3, tip: Vec3, side: Vec3, tint: Tint) {
    let mid = base.lerp(tip, 0.42);
    paint.quad([base, mid + side, tip, mid - side], tint);
}

impl Paint {
    pub(super) fn archer(&mut self, hero: &Hero, feet: Vec3, progress: &Progress) {
        let Some(bow) = hero.display_bow() else {
            return;
        };
        let Some(d) = bow.draw else {
            return;
        };
        let tick = hero.display_tick();
        let age = d.age(tick);
        let flash = (tick - bow.last_shot as f64).max(0.) as f32;
        let fwd_xz = bow.direction.xz().normalize_or(hero.combat.face);
        let forward = if bow.direction.length_squared() > 1e-4 {
            bow.direction.normalize()
        } else {
            flat(fwd_xz)
        };
        let side = forward.cross(Vec3::Y).normalize_or(Vec3::Z);
        let up = side.cross(forward).normalize_or(Vec3::Y);
        let grip = feet + Vec3::Y * 1.18 + forward * 0.46;
        let accent = glow_tint(progress.glow());
        let peak = progress.level >= 150 || d.tier >= 6;

        match d.kind.slot() {
            // J Volley: 1 / 2 / 3 segment wind feathers & crisp bowstring pulse
            0 if d.fired && flash < 8. => {
                let t = (flash / 8.).clamp(0., 1.);
                let fade_a = (1. - t).clamp(0., 1.);
                let pulse_w = 0.032 * fade_a;
                // Crisp bowstring snap line across riser
                let s_top = grip + up * (0.48 + t * 0.08);
                let s_bot = grip - up * (0.48 + t * 0.08);
                let str_c = fade(MOON, 0.65 * fade_a);
                self.quad(
                    [
                        s_top - side * pulse_w,
                        s_top + side * pulse_w,
                        s_bot + side * pulse_w,
                        s_bot - side * pulse_w,
                    ],
                    str_c,
                );
                let segs = usize::from(d.segment.min(2)) + 1;
                for j in 0..segs {
                    let spread = j as f32 - (segs - 1) as f32 * 0.5;
                    for sign in [-1., 1.] {
                        let base = grip + forward * (0.08 + 0.68 * t) + side * spread * 0.16;
                        let tip =
                            base + up * sign * (0.20 + t * 0.24) + side * sign * (0.18 + t * 0.22)
                                - forward * (0.18 + 0.05 * spread.abs());
                        let tint = if j == 2 { PALE_GOLD } else { accent };
                        feather_vane(
                            self,
                            base,
                            tip,
                            forward * (0.048 * fade_a),
                            fade(tint, 0.68 * fade_a),
                        );
                    }
                }
            }
            // K Pierce: converging moon arcs -> full crescent + star halo -> booming release wave
            1 if !d.fired || (d.full && flash < 10.) => {
                let t = if d.fired {
                    (flash / 10.).clamp(0., 1.)
                } else {
                    0.
                };
                let q = if d.fired {
                    1.
                } else {
                    d.charge(age).clamp(0., 1.)
                };
                let fade_a = (1. - t).clamp(0., 1.);
                let center = grip + forward * (0.28 + t * 1.15);
                let span_r = if peak {
                    0.56 + q * 0.34
                } else {
                    0.42 + q * 0.22
                };
                let arc_angle = 0.28 + 1.02 * q;
                let primary = if d.full {
                    if peak { PALE_GOLD } else { CYAN }
                } else {
                    accent
                };
                for sign in [-1., 1.] {
                    let r_vec = side * sign;
                    ribbon_arc(
                        self,
                        center,
                        r_vec,
                        up,
                        span_r,
                        span_r * 0.80,
                        arc_angle,
                        (0.022 + 0.036 * q) * fade_a,
                        fade(primary, (0.34 + 0.42 * q) * fade_a),
                    );
                    if d.full {
                        let p = center + r_vec * span_r;
                        star_glint(
                            self,
                            p,
                            r_vec * (0.14 + t * 0.12),
                            up * (0.24 + t * 0.10),
                            fade(MOON, 0.82 * fade_a),
                        );
                        if self.detail && peak {
                            ribbon_arc(
                                self,
                                center - forward * (0.18 + t * 0.24),
                                r_vec,
                                up,
                                span_r * 1.18,
                                span_r * 0.88,
                                arc_angle * 0.72,
                                0.018 * fade_a,
                                fade(CYAN, 0.48 * fade_a),
                            );
                        }
                    }
                }
                // Unmistakable full-draw bowstring halo ring centered on the arrow nock
                if !d.fired && d.full {
                    self.arc(
                        feet + Vec3::Y * 0.06,
                        fwd_xz,
                        360.,
                        0.72,
                        0.63,
                        fade(if peak { PALE_GOLD } else { CYAN }, 0.36),
                    );
                }
            }
            // L Retreat: swallow-tail wind wings flaring outward on backward vault
            2 if (2. ..=18.).contains(&age) => {
                let u = ((age - 2.) / 16.).clamp(0., 1.);
                let spread = (u * PI).sin().max(0.);
                let fade_a = (1. - u).clamp(0., 1.);
                let back = grip - forward * 0.48;
                let layers = if self.detail && peak { 3 } else { 2 };
                for sign in [-1., 1.] {
                    let rail = side * sign;
                    for j in 0..layers {
                        let jf = j as f32;
                        let base = back + rail * (0.20 + jf * 0.09);
                        let tip = base
                            + rail * ((0.36 + spread * 0.54) * (1. - jf * 0.10))
                            + forward * (0.18 + u * 0.86 - jf * 0.14)
                            + up * (0.46 - jf * 0.15);
                        feather_vane(
                            self,
                            base,
                            tip,
                            up * (0.025 + 0.055 * spread),
                            fade(if j == 0 { MOON } else { accent }, 0.62 * fade_a),
                        );
                    }
                }
            }
            _ => {}
        }
    }
}
