//! Shared player identity, intent and fixed-step movement units. No platform I/O.
use glam::Vec2;
use serde::{Deserialize, Serialize};

pub const TICK_HZ: u32 = 60;
pub const SPEED: f32 = 5.4;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CharacterId(pub u64);

/// Both the desktop chooser and the server allow new archers by default.
/// This switch never restricts loading a character that already exists.
pub fn archer_creation_enabled(setting: Option<&str>) -> bool {
    matches!(setting, None | Some("1"))
}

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
    pub released: u8,
    pub cancel: bool,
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
pub mod community;
pub mod economy;

/// Shared by the local roster, online roster and server. Existing saves
/// remain playable even when operators suspend new registrations.
pub fn umbrella_creation_enabled(setting: Option<&str>) -> bool {
    matches!(setting, None | Some("1"))
}

/// Allow new embroiderers by default. Never gate reading an existing profile.
pub fn embroiderer_creation_enabled(setting: Option<&str>) -> bool {
    matches!(setting, None | Some("1"))
}

#[cfg(test)]
mod tests;
