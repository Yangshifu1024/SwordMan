//! Draw in the existing unlit combat batch. Only the camera-facing sparks
//! depend on the view. Every attack boundary and wind mark is in world metres.
use super::{CYAN, GOLD, Paint, Tint, Trail, WHITE, fade, flat};
use crate::{
    combat::{Impact, Strike, Swing},
    enemy::Demon,
    movement::Hero,
    progression::Progress,
    scene::Scene,
    skills::{CENTER_DEGREES, CORE_RATIO, DASH_END, PATH_HALF_WIDTH},
};
use bevy::prelude::*;
use std::f32::consts::TAU;

const JADE: Tint = [0.12, 1., 0.61, 1.];
const INDIGO: Tint = [0.36, 0.39, 1., 1.];
const STEEL: Tint = [0.08, 0.29, 0.36, 1.];

fn color(kind: Strike) -> Tint {
    match kind {
        Strike::Dash => INDIGO,
        Strike::Rising | Strike::Air3 => JADE,
        _ if kind.strong() => GOLD,
        _ => CYAN,
    }
}

impl Paint {
    pub(super) fn contact(&mut self, p: Vec3, m: &Demon, swing: Option<&Swing>) {
        let center = p + Vec3::Y * (1.16 * m.scale()) + Vec3::Z * 0.4;
        let t = 1. - m.flash as f32 / 10.;
        let hit = swing.filter(|s| s.hit(m.id()));
        let tint = hit.map_or(GOLD, |s| color(s.kind));
        self.spark(center, t, if m.critical { WHITE } else { tint });
        if m.hp == 0 || m.elite() || hit.is_none() {
            return;
        }
        // React to the target's resolved state; a resistant target must
        // never show a false launch, armour break or stagger.
        let (sign, tint) = if m.weaken > 0 {
            (-1., JADE)
        } else if m.hang > 0 || m.vel.y > 1. {
            (1., tint)
        } else if m.stagger > 0 {
            (-1., INDIGO)
        } else {
            return;
        };
        for side in [-1., 1.] {
            let x = Vec3::X * side;
            let y = self.up * sign;
            let edge = center + x * (0.49 + 0.11 * t) + y * (0.48 * t - 0.23);
            self.tri(
                [edge, edge + x * 0.112, edge + y * 0.48 + x * 0.13],
                fade(tint, 1. - t),
            );
        }
    }

    pub(super) fn sword(
        &mut self,
        hero: &Hero,
        scene: Scene,
        feet: Vec3,
        trail: &mut Trail,
        grip: Option<&GlobalTransform>,
        progress: &Progress,
    ) {
        let c = &hero.combat;
        // The wave outlives its swing, even if the player cancels into a dash.
        if let Some((impact, age)) = c.wave {
            self.shock(impact, age);
        }
        let attack = c
            .swing
            .as_ref()
            .map(|s| (scene, hero.placement, s.started_at, s.kind));
        if attack != trail.attack || c.face != trail.face || c.tick == 0 {
            trail.samples.clear();
            trail.face = c.face;
            trail.attack = attack;
        }
        let Some(s) = &c.swing else { return };
        let motion = s.kind.data();
        let f = s.frame();
        if f >= motion.end + 6 {
            return;
        }
        if s.kind == Strike::Dash {
            self.slipstream(s.path(), s.skill.tier, f);
        }
        if s.kind != Strike::Plunge && f < motion.end + 4 {
            let center = if s.active(f) { hero.feet(1.) } else { feet };
            self.sector(s, center + Vec3::Y * 0.052, c.face);
        }
        let begin = if s.kind == Strike::Plunge {
            7
        } else {
            motion.start.saturating_sub(3)
        };
        if f < begin {
            return;
        }
        let Some(grip) = grip else { return };
        let tip = crate::outfit::tip(progress.look());
        let axis = grip.affine().transform_vector3(Vec3::X).normalize_or_zero();
        if axis == Vec3::ZERO {
            return;
        }
        // Store each pose's physical blade length, including the old poses
        // when the character changes armour during an attack.
        trail
            .samples
            .retain(|(t, _, _)| *t <= c.tick && c.tick - *t <= 6);
        if trail.samples.last().is_none_or(|(t, _, _)| *t != c.tick) {
            trail.samples.push((c.tick, grip.translation(), axis * tip));
        }
        let tint = color(s.kind);
        let fade_out = 1. - f.saturating_sub(motion.end) as f32 / 6.;
        for (i, pair) in trail.samples.windows(2).enumerate() {
            let [(_, p, u), (_, q, v)] = [pair[0], pair[1]];
            let opacity = (i + 1) as f32 / trail.samples.len() as f32 * fade_out;
            let axis = u.normalize();
            let turn = Quat::from_rotation_arc(axis, v.normalize());
            let (start, end) = (u.length(), v.length());
            let edge = |t: f32| {
                let origin = p.lerp(q, t);
                let dir = Quat::IDENTITY.slerp(turn, t) * axis;
                let tip = start + (end - start) * t;
                [
                    origin + dir * 0.57,
                    origin + dir * (tip - 0.076),
                    origin + dir * tip,
                ]
            };
            let count = if self.detail { 4 } else { 2 };
            for k in 0..count {
                let [a, b, c] = edge(k as f32 / count as f32);
                let [x, y, z] = edge((k + 1) as f32 / count as f32);
                self.ribbon(
                    [a, x, y, b],
                    fade(tint, opacity * 0.04),
                    fade(tint, opacity * 0.68),
                );
                self.quad([b, c, z, y], fade(WHITE, opacity));
                if progress.glow() == 20 {
                    self.quad(
                        [
                            a.lerp(b, 0.81),
                            a.lerp(b, 0.85),
                            x.lerp(y, 0.85),
                            x.lerp(y, 0.81),
                        ],
                        fade(GOLD, opacity),
                    );
                }
            }
        }
    }

    fn ribbon(&mut self, points: [Vec3; 4], from: Tint, to: Tint) {
        self.colored_quad(points, [from, from, to, to]);
    }

    fn sector(&mut self, s: &Swing, p: Vec3, face: Vec2) {
        use Strike::*;
        let skill = s.skill;
        let tier = skill.tier;
        let f = s.frame();
        let d = s.kind.data();
        // A skilled lunge deals path damage before the finishing sector.
        if s.kind == Dash && tier > 0 && f < DASH_END {
            return;
        }
        let live = s.active(f);
        let intensity = if f < d.start {
            0.28
        } else if live {
            1.
        } else {
            (d.end + 4 - f) as f32 / 5.
        };
        let r = skill.reach;
        let tint = color(s.kind);
        self.arc(p, face, skill.degrees, r, 0., fade(tint, 0.085 * intensity));
        self.arc(
            p,
            face,
            skill.degrees,
            r,
            r - if live { 0.072 } else { 0.03 },
            fade(tint, intensity),
        );
        if !live {
            return;
        }
        let elapsed = f - d.start;
        let t = (elapsed as f32 + 1.) / (d.end - d.start) as f32;
        let half = skill.degrees.to_radians() * 0.5;
        let axis = |angle: f32| flat(face.rotate(Vec2::from_angle(angle)));
        let center = p + Vec3::Y * 0.022;
        self.arc(
            center,
            face,
            skill.degrees - 8.,
            r - 0.108,
            r - 0.14,
            fade(WHITE, 0.87),
        );

        match s.kind {
            Heavy => {
                if tier >= 1 {
                    self.arc(center, face, CENTER_DEGREES, r, 0., fade(WHITE, 0.16));
                    self.arc(center, face, CENTER_DEGREES, r - 0.07, r - 0.17, WHITE);
                }
                if tier >= 2 {
                    self.rubble(center, face, skill.degrees, r * 0.82, t, self.detail);
                }
                if tier >= 3 {
                    let end = center + flat(face) * r;
                    let side = flat(face.perp()) * 0.074;
                    let start = center + flat(face) * 0.15;
                    self.tri([start - side, start + side, end], WHITE);
                }
                if tier >= 4 {
                    self.arc(
                        center,
                        face,
                        CENTER_DEGREES,
                        r * 0.67,
                        r * 0.67 - 0.058,
                        JADE,
                    );
                }
                if tier >= 5 {
                    self.fissures(center, face, skill.degrees, r, intensity);
                }
                if s.center_bonus {
                    self.arc(center, face, skill.degrees, r - 0.20, r - 0.26, WHITE);
                }
            }
            Dash if tier >= 4 => {
                let n = if tier >= 5 { 2 } else { 1 };
                for j in 0..n {
                    let sign = if j == 0 { 1. } else { -1. };
                    let v = flat(face.perp()) * sign;
                    let q = center + axis(sign * 0.18) * r * 0.61;
                    let b = q - v * 0.29;
                    let end = center + axis(-sign * 0.19) * r;
                    self.tri([center + flat(face) * 0.15 + v * 0.1, q, b], INDIGO);
                    self.tri([b, q, end], if j == 0 { WHITE } else { GOLD });
                }
                if tier >= 6 {
                    self.arc(center, face, skill.degrees, r - 0.17, r - 0.25, GOLD);
                }
            }
            Dash => {}
            _ => {
                // Air and ground cuts share an advancing edge. Only a cut
                // that actually gained a pull curls in from both margins.
                let gather = matches!(
                    (s.kind, tier),
                    (Return, 1..) | (Light, 2..) | (Air2, 4..) | (Air3, 6..)
                );
                let lift = s.kind == Rising && tier >= 3;
                let hang = s.kind == Air3 && tier >= 5;
                for sign in [-1., 1.] {
                    let start = half * sign * 0.94;
                    let end = if gather {
                        start * (1. - 0.91 * t)
                    } else {
                        start * 0.71
                    };
                    let h = if lift {
                        1.36 * t
                    } else if hang {
                        0.67
                    } else {
                        0.14
                    };
                    let radius = if s.kind == Air3 && gather {
                        r * (0.86 - 0.72 * t)
                    } else {
                        r * 0.86
                    };
                    let outer = center + axis(start) * (r - 0.07);
                    let mid = center + axis((start + end) * 0.5) * r * 0.9 + Vec3::Y * h * 0.47;
                    let tip = center + axis(end) * radius + Vec3::Y * h;
                    let width = axis(start) * 0.08;
                    self.ribbon(
                        [outer - width, outer, mid, mid - width],
                        fade(tint, 0.12),
                        fade(tint, 0.96),
                    );
                    self.tri([mid - width, mid, tip], if hang { GOLD } else { WHITE });
                    if self.detail && (gather || lift) {
                        let q = outer.lerp(center, 0.36);
                        self.tri(
                            [q, q + Vec3::Y * 0.09, tip.lerp(center, 0.18)],
                            fade(JADE, 0.75),
                        );
                    }
                }
                if hang {
                    self.arc(
                        center + Vec3::Y * 0.64,
                        face,
                        skill.degrees - 12.,
                        r * 0.72,
                        r * 0.72 - 0.04,
                        fade(GOLD, 0.72),
                    );
                }
            }
        }
    }

    // Each quad follows one actual capsule sweep. A turn, a shortened step
    // at a wall or a stationary impact must not create a fictitious lane.
    fn slipstream(&mut self, path: &[Vec3], tier: usize, frame: u8) {
        let opacity = 1. - frame.saturating_sub(DASH_END) as f32 / 10.;
        let lift = Vec3::Y * 0.08;
        for (i, pair) in path.windows(2).enumerate() {
            let (a, b) = (pair[0] + lift, pair[1] + lift);
            let Some(dir) = (b - a).xz().try_normalize() else {
                continue;
            };
            let side = flat(dir.perp()) * PATH_HALF_WIDTH;
            self.quad(
                [a - side, a + side, b + side, b - side],
                fade(INDIGO, opacity * 0.09),
            );
            for sign in [-1., 1.] {
                let d = side * sign;
                let tint = if tier >= 6 { GOLD } else { CYAN };
                self.ribbon(
                    [a + d, b + d, b + d * 0.79, a + d * 0.79],
                    fade(tint, opacity),
                    fade(INDIGO, opacity * 0.2),
                );
                if tier >= 2 && i % 2 == 0 {
                    let rise = Vec3::Y * (0.17 + 0.039 * tier as f32);
                    let inner = if tier >= 3 { 0.25 } else { 0.73 };
                    self.tri(
                        [a + d * 0.87, b + d * inner + rise, b + d * 0.87],
                        fade(WHITE, opacity * 0.78),
                    );
                }
            }
            if tier >= 6 {
                self.tri(
                    [a - side * 0.23, a + side * 0.23, b + Vec3::Y * 0.25],
                    fade(GOLD, opacity * 0.82),
                );
            }
        }
    }

    fn shock(&mut self, impact: Impact, age: u8) {
        let tier = impact.skill.tier;
        let t = age as f32 / 28.;
        let opacity = 1. - t;
        let center = impact.origin + Vec3::Y * 0.068;
        let radius = impact.skill.reach;
        let front = radius * (1. - opacity.powi(5)).max(0.2);
        let ring = |brush: &mut Self, r: f32, width: f32, tint| {
            brush.arc(center, Vec2::X, 360., r, r - width, fade(tint, opacity));
        };
        // The outside rim is visible immediately at impact. The moving
        // fronts describe the impulse, not a delayed second damage event.
        ring(self, radius, radius, fade(GOLD, 0.095));
        ring(
            self,
            radius,
            if impact.center_bonus { 0.116 } else { 0.054 },
            GOLD,
        );
        ring(self, front, 0.137, WHITE);
        ring(self, front * 0.82, 0.067, CYAN);
        self.rubble(center, Vec2::X, 360., front * 0.92, t, self.detail);
        if tier >= 1 {
            let core = radius * CORE_RATIO;
            ring(self, core, 0.072, if tier >= 4 { JADE } else { GOLD });
            if self.detail {
                self.rubble(center, Vec2::X, 360., core * 0.91, t, false);
            }
        }
        if tier >= 2 {
            let count = if self.detail { 12 } else { 6 };
            for i in 0..count {
                let dir = Vec2::from_angle(i as f32 * TAU / count as f32);
                let p = center + flat(dir) * radius * 0.93;
                let side = flat(dir.perp()) * 0.092;
                let peak = if tier >= 3 { 1.24 } else { 0.52 };
                self.tri(
                    [p - side, p + side, p + Vec3::Y * peak * opacity],
                    fade(GOLD, opacity * 0.85),
                );
            }
        }
        if tier >= 5 {
            self.fissures(center, Vec2::X, 360., front, opacity);
        }
        if impact.center_bonus {
            ring(self, radius - 0.18, 0.048, WHITE);
        }
    }

    fn rubble(
        &mut self,
        center: Vec3,
        face: Vec2,
        degrees: f32,
        radius: f32,
        t: f32,
        detail: bool,
    ) {
        let count = (degrees / if detail { 17. } else { 34. }).ceil() as usize;
        for i in 0..count {
            let angle = ((i as f32 + 0.5) / count as f32 - 0.5) * degrees.to_radians();
            let axis = face.rotate(Vec2::from_angle(angle));
            let forward = flat(axis);
            let tangent = flat(axis.perp());
            let height = 0.49 + 0.16 * (i % 4) as f32;
            let flight = (t * 1.37 + 0.08 * (i % 3) as f32).min(1.);
            let rise = height * 4. * flight * (1. - flight);
            let p = center + forward * radius + Vec3::Y * rise;
            let across = tangent * 0.106;
            let tip = p + forward * 0.057 + Vec3::Y * 0.102;
            let foot = p - forward * 0.085 - Vec3::Y * 0.024;
            let opacity = (1. - t) * 0.9;
            self.tri([foot, p - across, tip], fade(STEEL, opacity));
            self.tri([foot, p + across, tip], fade(GOLD, opacity));
            if detail {
                self.tri([p - across, p + across, tip], fade(WHITE, opacity * 0.74));
            }
        }
    }

    fn fissures(&mut self, center: Vec3, face: Vec2, degrees: f32, r: f32, opacity: f32) {
        let spokes = (degrees / 37.).ceil() as usize;
        for i in 0..spokes {
            let angle = ((i as f32 + 0.5) / spokes as f32 - 0.5) * degrees.to_radians();
            let dir = face.rotate(Vec2::from_angle(angle));
            let f = flat(dir) * r;
            let s = flat(dir.perp());
            let a = center + f * 0.21;
            let b = center + f * 0.54 + s * 0.115;
            let c = center + f * 0.68 - s * 0.083;
            let d = center + f * 0.95;
            let tint = fade(GOLD, opacity * 0.92);
            self.tri([a, b - s * 0.074, b], tint);
            self.quad(
                [b - s * 0.074, b, c, c - s * 0.045],
                fade(WHITE, opacity * 0.81),
            );
            self.tri([c - s * 0.045, c, d], tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_ribbon_preserves_gradient_winding_and_neighboring_layers() {
        let mut paint = Paint::default();
        let [a, b, c, d] = [Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Y];
        let from = fade(CYAN, 0.04);
        let to = fade(CYAN, 0.68);
        paint.tri([a, c, d], GOLD);
        paint.ribbon([a, b, c, d], from, to);
        paint.quad([d, c, b, a], WHITE);
        assert_eq!(paint.positions.len(), 3 + 4 + 4);
        assert_eq!(
            paint.expanded().collect::<Vec<_>>(),
            vec![
                (a, GOLD),
                (c, GOLD),
                (d, GOLD),
                (a, from),
                (b, from),
                (c, to),
                (a, from),
                (c, to),
                (d, to),
                (d, WHITE),
                (c, WHITE),
                (b, WHITE),
                (d, WHITE),
                (b, WHITE),
                (a, WHITE),
            ]
        );
    }

    #[test]
    fn trail_uses_each_poses_actual_tip_and_breaks_on_turn_or_travel() {
        use crate::input::SlotInput;
        for detail in [false, true] {
            let mut hero = Hero::default();
            let mut input = [SlotInput::default(); 3];
            input[0].pressed = true;
            hero.combat.read(input, false, [Strike::Light; 3]);
            let mut p = Progress::default();
            for _ in 0..5 {
                hero.combat.begin(false, &p, false);
                hero.resolve(&mut []);
            }
            let origin = Vec3::Y * 8.;
            let mut trail = Trail::default();
            let mut draw = |hero: &Hero, p: &Progress, angle: f32| {
                let grip = GlobalTransform::from(
                    Transform::from_translation(origin).with_rotation(Quat::from_rotation_y(angle)),
                );
                let mut b = Paint {
                    detail,
                    ..default()
                };
                b.sword(
                    hero,
                    Scene::default(),
                    hero.feet(1.),
                    &mut trail,
                    Some(&grip),
                    p,
                );
                b.expanded()
                    .map(|(p, _)| p)
                    .filter(|v| v.y > 5.)
                    .collect::<Vec<_>>()
            };
            assert!(draw(&hero, &p, 0.).is_empty());
            let first = origin + Vec3::X * crate::outfit::tip(p.look());
            p.level = 200;
            hero.combat.begin(false, &p, false);
            hero.resolve(&mut []);
            let a = 0.63;
            let points = draw(&hero, &p, a);
            let last = origin + Quat::from_rotation_y(a) * Vec3::X * crate::outfit::tip(p.look());
            for edge in [first, last] {
                assert!(points.iter().any(|v| v.distance(edge) < 1e-4));
            }
            hero.combat.face = Vec2::NEG_X;
            assert!(draw(&hero, &p, 2.).is_empty());
            hero.combat.begin(false, &p, false);
            hero.resolve(&mut []);
            hero.placement += 1;
            assert!(draw(&hero, &p, 3.).is_empty());
        }
    }

    #[test]
    fn every_cut_stays_inside_its_sector_on_both_sides_of_every_grade() {
        use crate::{combat::in_sector, input::SlotInput};
        let face = Vec2::from_angle(0.73);
        for threshold in crate::progression::SKILL_LEVELS.into_iter().skip(1) {
            for level in [threshold - 1, threshold] {
                let p = Progress { level, ..default() };
                for kind in Strike::ALL.into_iter().filter(|k| *k != Strike::Plunge) {
                    // Isolate each individual clip, including the middle cuts.
                    // The integration preview tests the real combo transitions.
                    let mut hero = Hero::default();
                    hero.combat.face = face;
                    let mut keys = [SlotInput::default(); 3];
                    keys[kind.slot()].pressed = true;
                    hero.combat.read(keys, false, [kind; 3]);
                    hero.combat.begin(false, &p, false);
                    let skill = kind.skill(&p);
                    for frame in 0..kind.data().end + 4 {
                        hero.resolve(&mut []);
                        let s = hero.combat.swing.as_ref().unwrap();
                        assert_eq!((s.kind, s.frame(), s.skill), (kind, frame, skill));
                        for detail in [false, true] {
                            let mut b = Paint {
                                detail,
                                ..default()
                            };
                            b.sector(s, Vec3::ZERO, face);
                            if kind == Strike::Dash && skill.tier > 0 && frame < DASH_END {
                                assert!(b.positions.is_empty());
                                continue;
                            }
                            assert_eq!(b.positions.len(), b.colors.len());
                            let mut farthest = 0.0_f32;
                            for (v, _) in b.expanded() {
                                assert!(v.is_finite());
                                assert!(
                                    in_sector(v.xz(), face, skill.reach + 1e-4, skill.degrees),
                                    "Lv.{level} {kind:?} frame {frame} at {v:?}"
                                );
                                farthest = farthest.max(v.xz().length());
                            }
                            assert!((farthest - skill.reach).abs() < 1e-4);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn path_stops_at_landing_even_with_a_zero_length_or_vertical_sweep() {
        for i in 0..8 {
            let dir = Vec2::from_angle(i as f32 * TAU / 8.);
            let end = flat(dir) * 0.28;
            let mut b = Paint::default();
            b.slipstream(&[Vec3::ZERO, end, end, end + Vec3::Y], 6, DASH_END);
            assert!(!b.positions.is_empty());
            assert_eq!(b.positions.len(), b.colors.len());
            for (p, _) in b.expanded() {
                assert!(p.is_finite());
                assert!((-0.0001..=0.2801).contains(&p.xz().dot(dir)));
                assert!(p.xz().perp_dot(dir).abs() <= PATH_HALF_WIDTH + 0.0001);
            }
        }
    }

    #[test]
    fn the_visible_wave_uses_the_frozen_radius_for_its_entire_lifetime() {
        for level in crate::progression::SKILL_LEVELS {
            let mut progress = Progress { level, ..default() };
            if level > 1 {
                progress.qigong[14] = 20;
            }
            let skill = Strike::Plunge.skill(&progress);
            let impact = Impact {
                origin: vec3(-4., 2., 8.),
                skill,
                center_bonus: skill.tier == 6,
            };
            for detail in [false, true] {
                for age in 0..28 {
                    let mut b = Paint {
                        detail,
                        ..default()
                    };
                    b.shock(impact, age);
                    assert_eq!(b.positions.len(), b.colors.len());
                    let mut farthest = 0.0_f32;
                    for (p, _) in b.expanded() {
                        assert!(p.is_finite());
                        farthest = farthest.max((p - impact.origin).xz().length());
                    }
                    assert!((farthest - skill.reach).abs() < 0.0001);
                }
            }
        }
    }
}
