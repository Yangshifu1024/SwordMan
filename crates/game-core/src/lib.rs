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
    pub fn restore(x: i32, z: i32) -> Self {
        Self {
            position: Vec2::new(x as f32, z as f32) / 1000.,
            ..Self::default()
        }
    }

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

// Matches the prototype's Unified_Ideograph plus ideographic zero.
// Include supplementary planes (e.g. 𠮷), but exclude punctuation and radicals.
fn allowed(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c as u32,
        0x3007 | 0x3400..=0x4dbf | 0x4e00..=0x9fff |
        0xfa0e..=0xfa0f | 0xfa11 | 0xfa13..=0xfa14 | 0xfa1f | 0xfa21 |
        0xfa23..=0xfa24 | 0xfa27..=0xfa29 |
        0x20000..=0x2a6df | 0x2a700..=0x2b739 | 0x2b740..=0x2b81d |
        0x2b820..=0x2cea1 | 0x2ceb0..=0x2ebe0 | 0x2ebf0..=0x2ee5d |
        0x30000..=0x3134a | 0x31350..=0x323af | 0x323b0..=0x33479)
}

pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err("请先留下你的江湖名号。".into()),
        n if n > 8 => Err(format!("名号最多 8 个字，请删去 {} 个字。", n - 8)),
        _ if name.chars().any(char::is_whitespace) => Err("名号中间不能留空。".into()),
        _ if !name.chars().all(allowed) => Err("请只使用汉字、英文字母或数字。".into()),
        _ => Ok(name.to_owned()),
    }
}
