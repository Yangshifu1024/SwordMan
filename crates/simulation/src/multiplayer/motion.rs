//! Presentation only. Never feed delayed positions back into prediction or targeting.
use super::*;
use crate::enemy::MobId;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy)]
struct Sample {
    tick: u64,
    pos: Vec3,
    face: Vec2,
    stride: f32,
}
#[derive(Default)]
pub(crate) struct Tracks {
    clock: PeerClock,
    time: f64,
    age: f32,
    paths: HashMap<MobId, VecDeque<Sample>>,
}
impl Tracks {
    pub(super) fn push(&mut self, mobs: &[Demon], tick: u64, now: f64, continuous: bool) {
        if !continuous || (self.clock.est_tick - tick as f64).abs() > 30. {
            *self = Self::default();
        }
        self.clock.observe(tick, now, true, continuous);
        self.age = 0.;
        for m in mobs {
            let path = self.paths.entry(m.id()).or_default();
            if m.hp <= 0
                || path.back().is_some_and(|s| {
                    tick.saturating_sub(s.tick) > 24 || s.pos.distance_squared(m.pos) > 4.
                })
            {
                path.clear();
            }
            if path.len() == 16 {
                path.pop_front();
            }
            path.push_back(Sample {
                tick,
                pos: m.pos,
                face: m.face,
                stride: m.stride,
            });
        }
        self.paths
            .retain(|_, path| path.back().is_some_and(|s| s.tick == tick));
    }
    pub(super) fn advance(&mut self, dt: f32) {
        self.clock.advance(dt);
        self.time = self.time.max(self.clock.render_tick());
        self.age = (self.age + dt * game_core::TICK_HZ as f32).min(3.);
    }
    // For a short gap, continue at most three ticks, then hold.
    pub(crate) fn pose(&self, m: &Demon) -> (Vec3, Vec2, f32) {
        let Some(path) = self.paths.get(&m.id()) else {
            return (m.pos, m.face, 0.);
        };
        if path.len() < 2 {
            return (m.pos, m.face, 0.);
        }
        let i = path
            .partition_point(|s| (s.tick as f64) < self.time)
            .clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let span = (b.tick - a.tick).max(1) as f32;
        let dt = ((self.time - a.tick as f64) as f32).max(0.);
        let moving = m.grounded && (b.stride - a.stride).abs() > 0.001;
        let extra = if moving && m.windup == 0 && m.slash == 0 {
            3.
        } else {
            0.
        };
        let t = dt.min(span + extra) / span;
        let walk = if moving && dt <= span + extra {
            (a.stride + (b.stride - a.stride) * t).sin()
        } else {
            0.
        };
        let face = if m.windup > 0 || m.slash > 0 {
            m.face
        } else {
            a.face.lerp(b.face, t.min(1.)).normalize_or(b.face)
        };
        (a.pos.lerp(b.pos, t), face, walk)
    }
    pub(super) fn buffer_ms(&self) -> f32 {
        self.clock.buffer_secs * 1000.
    }
    pub(crate) fn age(&self) -> f32 {
        self.age
    }
}
#[test]
fn smooth_between_packets_and_stop_on_loss_or_transition() {
    let mut tracks = Tracks::default();
    let mut mob = Demon::new(0., 0., 100, 0);
    for tick in [60, 63, 66] {
        mob.pos.x = (tick - 60) as f32 * 0.1;
        mob.stride = mob.pos.x;
        tracks.push(std::slice::from_ref(&mob), tick, tick as f64 / 60., true);
        tracks.advance(0.05);
    }
    tracks.time = 61.5;
    assert!((tracks.pose(&mob).0.x - 0.15).abs() < 1e-5);
    tracks.advance(0.5);
    assert!(tracks.pose(&mob).0.x <= 0.901);
    mob.pos.x = 12.;
    tracks.push(std::slice::from_ref(&mob), 69, 1.15, true);
    assert_eq!(tracks.pose(&mob).0, mob.pos);
    tracks.push(&[], 72, 1.2, false);
    assert!(tracks.paths.is_empty());
}
