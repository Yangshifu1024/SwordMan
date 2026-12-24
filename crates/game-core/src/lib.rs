//! Shared player identity, intent and fixed-step movement units. No platform I/O.
use glam::Vec2;
use serde::{Deserialize, Serialize};

pub const TICK_HZ: u32 = 60;
pub const SPEED: f32 = 5.4;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CharacterId(pub u64);

#[derive(Clone, Copy, Default, Debug)]
pub struct SlotInput {
    pub pressed: bool,
    pub held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum Travel {
    Interact,
    Practice,
    ReturnToTown,
    ReturnToInn,
    Restart,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Actions {
    pub direction: Vec2,
    pub jump: bool,
    pub medicine: bool,
    pub slots: [SlotInput; 3],
    pub travel: Option<Travel>,
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerCommand {
    pub actor: CharacterId,
    pub sequence: u64,
    pub actions: Actions,
}

impl Actions {
    pub fn manual(self) -> bool {
        self.direction != Vec2::ZERO
            || self.jump
            || self.medicine
            || self.travel.is_some()
            || self.slots.iter().any(|k| k.pressed || k.held)
    }

    pub fn heading(self) -> Vec2 {
        self.direction.normalize_or_zero()
    }
}

/// Flat, obstacle-free training square used for transport verification.
pub const LIMIT_MM: i32 = 10_000;

#[derive(Default)]
pub struct TrainingPose {
    position: Vec2,
    pub facing_mrad: i16,
    pub running: bool,
    pub started: u32,
}

impl TrainingPose {
    pub fn step(&mut self, tick: u32, input: Actions) {
        let heading = input.heading();
        let limit = Vec2::splat(LIMIT_MM as f32 / 1000.);
        let next = (self.position + heading * (SPEED / TICK_HZ as f32)).clamp(-limit, limit);
        if self.running != (next != self.position) {
            self.started = tick;
            self.running = !self.running;
        }
        if heading != Vec2::ZERO {
            self.facing_mrad = (heading.y.atan2(heading.x) * 1000.).round() as i16;
        }
        self.position = next;
    }

    pub fn millimetres(&self) -> [i32; 3] {
        let [x, z] = (self.position * 1000.).round().as_ivec2().to_array();
        [x, 0, z]
    }
}

#[test]
fn diagonal_speed_and_bounds() {
    let mut pose = TrainingPose::default();
    let input = Actions {
        direction: Vec2::ONE,
        ..Default::default()
    };
    for tick in 1..=TICK_HZ {
        pose.step(tick, input);
    }
    assert_eq!(pose.millimetres(), [3818, 0, 3818]);
    for tick in TICK_HZ + 1..=TICK_HZ * 4 {
        pose.step(tick, input);
    }
    assert_eq!(pose.millimetres(), [LIMIT_MM, 0, LIMIT_MM]);
    assert!(!pose.running);
}
