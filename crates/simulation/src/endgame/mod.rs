//! Challenge instances. The only durable state is a character's ledger.
pub(crate) mod arena;
mod art;
pub(crate) mod rewards;
#[cfg(test)]
mod tests;
pub(crate) use arena::{Run, advance, enter, travel};
#[cfg(not(headless))]
pub(crate) use art::Scenery;
pub(crate) use art::colliders;
use bevy::prelude::*;
pub(crate) use rewards::Ledger;
use serde::{Deserialize, Serialize};

/// Append only. Indices are part of the v2 save format.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Trial {
    Ink,
    Flood,
    Snow,
    Sword,
    Tower,
    Wind,
}
use Trial::*;
impl Trial {
    pub const ALL: [Self; 6] = [Ink, Flood, Snow, Sword, Tower, Wind];
    pub fn name(self) -> &'static str {
        [
            "墨潮回廊",
            "逆流闸宫",
            "雪夜烽台",
            "归剑天衡",
            "试炼塔",
            "风雷原",
        ][self as usize]
    }
    pub fn origin(self) -> Vec3 {
        vec3(-560. + self as usize as f32 * 112., 0., -740.)
    }
    pub fn radius(self) -> f32 {
        if self == Wind { 30. } else { 10. }
    }
    pub fn start(self) -> Vec2 {
        if self == Wind {
            Vec2::ZERO
        } else {
            vec2(0., 6.)
        }
    }
    pub fn reward(self) -> (u64, u32) {
        match self {
            Ink => (1800, 4),
            Flood => (2200, 5),
            Snow => (2600, 6),
            Sword => (3200, 8),
            Tower => (500, 1),
            Wind => (320, 1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Honor {
    Ink,
    Flood,
    Snow,
    Sword,
    Fifth,
    Tenth,
    Fifteenth,
    Summit,
    Wind,
}
impl Honor {
    pub const ALL: [Self; 9] = [
        Self::Ink,
        Self::Flood,
        Self::Snow,
        Self::Sword,
        Self::Fifth,
        Self::Tenth,
        Self::Fifteenth,
        Self::Summit,
        Self::Wind,
    ];
    pub fn title(self) -> &'static str {
        [
            "踏墨渡潮",
            "分川引流",
            "雪夜执炬",
            "天衡剑心",
            "登阶",
            "凌霄",
            "破云",
            "独步绝顶",
            "风雷行者",
        ][self as usize]
    }
    pub fn ornament(self) -> &'static str {
        [
            "墨纹剑穗",
            "赤铜腰饰",
            "雪羽肩饰",
            "云纹剑鞘",
            "",
            "",
            "",
            "金翎背饰",
            "",
        ][self as usize]
    }
}
