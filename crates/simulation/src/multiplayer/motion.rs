//! Presentation only. Never feed delayed positions back into prediction or targeting.
use super::*;
use crate::enemy::MobId;
use std::collections::{HashMap, VecDeque};

const MAX_GAP: u64 = 24;
const MAX_SAMPLES: usize = 16;

#[derive(Clone, Copy)]
struct Sample {
    tick: u64,
    pos: Vec3,
    face: Vec2,
    stride: f32,
}

#[derive(Default)]
struct Path {
    samples: VecDeque<Sample>,
    displayed: Option<(Sample, bool)>,
}

impl Path {
    fn push(&mut self, sample: Sample, snap_distance: f32) {
        if self.samples.back().is_some_and(|last| {
            last.pos.distance_squared(sample.pos) > snap_distance * snap_distance
        }) {
            self.samples.clear();
        }
        if self.samples.len() == MAX_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        self.displayed = Some((sample, false));
    }

    fn sample(&self, time: f64) -> Option<(Sample, bool)> {
        let first = *self.samples.front()?;
        if self.samples.len() == 1 || time <= first.tick as f64 {
            return Some((first, false));
        }
        let i = self
            .samples
            .partition_point(|s| (s.tick as f64) < time)
            .min(self.samples.len() - 1);
        let (a, b) = (self.samples[i - 1], self.samples[i]);
        let t = ((time - a.tick as f64) / (b.tick - a.tick) as f64).min(1.) as f32;
        let moving = (b.stride - a.stride).abs() > 0.001;
        // Subtract first so stationary actors on distant maps stay bit-stable.
        Some((
            Sample {
                tick: b.tick,
                pos: a.pos + (b.pos - a.pos) * t,
                face: a.face.lerp(b.face, t).normalize_or(b.face),
                stride: a.stride + (b.stride - a.stride) * t,
            },
            moving,
        ))
    }
}

#[derive(Clone, Copy)]
struct LocalSample {
    motion: Sample,
    combat: crate::movement::CombatPose,
}

#[derive(Default)]
struct LocalPath {
    samples: VecDeque<LocalSample>,
    displayed: Option<(Sample, crate::movement::CombatPose, bool)>,
}

impl LocalPath {
    fn push(&mut self, sample: LocalSample, snap_distance: f32) {
        if self.samples.back().is_some_and(|last| {
            last.motion.pos.distance_squared(sample.motion.pos) > snap_distance * snap_distance
        }) {
            self.samples.clear();
        }
        if self.samples.len() == MAX_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        self.displayed = Some((sample.motion, sample.combat, false));
    }

    fn sample(&self, time: f64) -> Option<(Sample, crate::movement::CombatPose, bool)> {
        let first = *self.samples.front()?;
        if self.samples.len() == 1 || time <= first.motion.tick as f64 {
            return Some((first.motion, first.combat, false));
        }
        let i = self
            .samples
            .partition_point(|s| (s.motion.tick as f64) < time)
            .min(self.samples.len() - 1);
        let (a, b) = (self.samples[i - 1], self.samples[i]);
        if b.motion.tick <= a.motion.tick {
            return Some((b.motion, b.combat, false));
        }
        let t =
            ((time - a.motion.tick as f64) / (b.motion.tick - a.motion.tick) as f64).min(1.) as f32;
        let moving = (b.motion.stride - a.motion.stride).abs() > 0.001;
        // Subtract first so stationary actors on distant maps stay bit-stable.
        let pos = a.motion.pos + (b.motion.pos - a.motion.pos) * t;
        let hand_offset = Vec3::Y * crate::movement::HALF_HEIGHT;
        let combat = crate::movement::CombatPose::interpolate(
            a.combat,
            b.combat,
            crate::movement::PoseSpan {
                a_tick: a.motion.tick,
                b_tick: b.motion.tick,
                a_hand: a.motion.pos + hand_offset,
                b_hand: b.motion.pos + hand_offset,
                hand: pos + hand_offset,
                t,
            },
        );
        Some((
            Sample {
                tick: b.motion.tick,
                pos,
                face: a.motion.face.lerp(b.motion.face, t).normalize_or(b.motion.face),
                stride: a.motion.stride + (b.motion.stride - a.motion.stride) * t,
            },
            combat,
            moving,
        ))
    }
}

#[derive(Default)]
pub(crate) struct Tracks {
    clock: PeerClock,
    time: f64,
    latest: u64,
    age: f32,
    local: LocalPath,
    paths: HashMap<MobId, Path>,
}
impl Tracks {
    pub(super) fn push(&mut self, mobs: &[Demon], tick: u64, now: f64, continuous: bool) {
        if !continuous
            || tick.saturating_sub(self.latest) > MAX_GAP
            || (self.clock.est_tick - tick as f64).abs() > 30.
        {
            *self = Self::default();
        }
        self.clock.observe(tick, now, true, continuous);
        if self.latest == 0 {
            self.time = self.clock.render_tick();
        }
        self.latest = tick;
        self.age = 0.;
        for m in mobs {
            // A lethal hit still leaves a visible falling model. Dropping
            // the path early would snap it past the buffered launch or shove.
            if m.hp <= 0 && m.fallen == 0 {
                continue;
            }
            self.paths.entry(m.id()).or_default().push(
                Sample {
                    tick,
                    pos: m.pos,
                    face: m.face,
                    stride: m.stride,
                },
                2.,
            );
        }
        self.paths
            .retain(|_, path| path.samples.back().is_some_and(|s| s.tick == tick));
    }
    pub(super) fn begin_local(&mut self, hero: &Hero) {
        if self.local.samples.is_empty() && self.latest != 0 {
            // Seed a manual-to-auto handoff from the last displayed pose.
            self.local.push(
                LocalSample {
                    motion: Sample {
                        tick: self.latest,
                        pos: hero.display_feet(1.),
                        face: Vec2::from_angle(hero.display_yaw()),
                        stride: hero.stride_at(1.),
                    },
                    combat: hero.display_combat(),
                },
                crate::movement::SNAP_DISTANCE,
            );
        }
    }
    pub(super) fn push_local(&mut self, hero: &Hero) {
        self.local.push(
            LocalSample {
                motion: Sample {
                    tick: self.latest,
                    pos: hero.feet(1.),
                    face: Vec2::from_angle(hero.yaw),
                    stride: hero.stride,
                },
                combat: crate::movement::CombatPose::from_hero(hero),
            },
            crate::movement::SNAP_DISTANCE,
        );
    }
    pub(super) fn clear_local(&mut self) {
        self.local.samples.clear();
        self.local.displayed = None;
    }
    pub(super) fn show_local(&self, hero: &mut Hero) {
        if let Some((pose, combat, moving)) = self.local.displayed {
            hero.show_autoplay(pose.pos, pose.face.to_angle(), pose.stride, moving, combat);
        }
    }
    pub(super) fn advance(&mut self, dt: f32) {
        self.clock.advance(dt);
        // Slew toward the adaptive delay. Never rewind, jump forward on a
        // burst, or predict through an unseen stop at the end of a gap.
        let step = f64::from(dt) * f64::from(game_core::TICK_HZ);
        let delta = (self.clock.render_tick() - self.time).clamp(0.85 * step, 1.15 * step);
        self.time = (self.time + delta).min(self.latest as f64);
        // Models, shadows, health bars and damage numbers share a single
        // sample per actor per frame, including the distance used for culling.
        self.local.displayed = self.local.sample(self.time);
        for path in self.paths.values_mut() {
            path.displayed = path.sample(self.time);
        }
        self.age = (self.age + dt * game_core::TICK_HZ as f32).min(3.);
    }
    pub(crate) fn position(&self, m: &Demon) -> Vec3 {
        self.paths
            .get(&m.id())
            .and_then(|p| p.displayed)
            .map_or(m.pos, |(s, _)| s.pos)
    }
    pub(crate) fn pose(&self, m: &Demon) -> (Vec3, Vec2, f32) {
        let Some((pose, moving)) = self.paths.get(&m.id()).and_then(|path| path.displayed) else {
            return (m.pos, m.face, 0.);
        };
        let walk = if m.hp > 0 && moving && m.grounded {
            pose.stride.sin()
        } else {
            0.
        };
        let face = if m.windup > 0 || m.slash > 0 {
            m.face
        } else {
            pose.face
        };
        (pose.pos, face, walk)
    }
    pub(super) fn buffer_ms(&self) -> f32 {
        self.clock.buffer_secs * 1000.
    }
    pub(crate) fn age(&self) -> f32 {
        self.age
    }
}

#[cfg(test)]
#[path = "motion/tests.rs"]
mod tests;
