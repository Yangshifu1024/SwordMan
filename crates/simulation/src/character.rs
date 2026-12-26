//! Long-lived identity is separate from the replaceable movement and combat pose.
mod archer;
mod definition;
mod embroiderer;
mod swordsman;
#[cfg(test)]
mod tests;
mod umbrella;
use crate::{combat::Strike, input::InputCursor, movement::Hero, town::Visit};
use bevy::prelude::*;
pub(crate) use definition::{Range, Technique};
use serde::{Deserialize, Serialize};

/// The offline session controls one entity. This marker is never a save key.
#[derive(Resource)]
#[require(crate::auto::Pilot)]
pub struct LocalPlayer;

pub use game_core::CharacterId;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponId(pub u64);

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct InnId(pub u64);

impl InnId {
    pub const RAIN: Self = Self(1);
    pub const SUN: Self = Self(101);
    pub const SNOW: Self = Self(201);
    pub const CLOUD: Self = Self(301);
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum School {
    #[default]
    Swordsman,
    Archer,
    Umbrella,
    Embroiderer,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    Daybreak(WeaponId),
    Moonchaser(WeaponId),
    Raincaller(WeaponId),
    NeedleSet(WeaponId),
}

#[derive(Component, Debug, PartialEq, Eq)]
#[require(
    Hero,
    Visit,
    InputCursor,
    crate::progression::Progress,
    crate::inventory::Bag,
    crate::loot::Journal,
    crate::quests::Quests
)]
pub struct Character {
    pub id: CharacterId,
    pub name: String,
    pub school: School,
    pub weapon: Weapon,
    pub inn: InnId,
}

impl Character {
    pub fn swordsman(id: CharacterId, name: &str, weapon: WeaponId) -> Self {
        Self::new(School::Swordsman, id, name, weapon)
    }
    pub fn new(school: School, id: CharacterId, name: &str, weapon: WeaponId) -> Self {
        Self {
            id,
            name: name.to_owned(),
            school,
            weapon: school.starter(weapon),
            inn: InnId::RAIN,
        }
    }

    /// Kills in one simulation tick and rewards from a single hand-in each
    /// produce one notice, even if several level thresholds are crossed.
    pub fn level_notice(
        &self,
        before: &crate::progression::Progress,
        after: &crate::progression::Progress,
    ) -> Option<String> {
        if before.level == after.level {
            return (after.prestige > before.prestige)
                .then(|| format!("巅峰   第 {} 阶", after.prestige));
        }
        let from = self.school.stats(before);
        let to = self.school.stats(after);
        let mut message = format!(
            "升至 Lv.{}    气血上限 +{}    攻击 +{}    气功 +{}",
            after.level,
            to.max_life - from.max_life,
            to.attack - from.attack,
            after.points() - before.points(),
        );
        if before.tier() != after.tier() {
            message.push('\n');
            message.push_str(&self.slots().map(|s| s.skill(after).name).join("   ·   "));
        }
        Some(message)
    }

    // The input layer knows only the three slots. Combo branches are chosen
    // by combat at execution time, after jumping and checking action windows.
    pub fn slots(&self) -> [Strike; 3] {
        debug_assert!(self.school.accepts(self.weapon));
        self.school.definition().slots
    }
}

#[cfg(not(headless))]
pub fn archer_creation() -> bool {
    game_core::archer_creation_enabled(std::env::var("SWORDMAN_ARCHER").as_deref().ok())
}

#[cfg(not(headless))]
pub fn creation_schools() -> &'static [School] {
    use School::*;
    match (
        archer_creation(),
        game_core::umbrella_creation_enabled(std::env::var("SWORDMAN_UMBRELLA").as_deref().ok()),
        game_core::embroiderer_creation_enabled(
            std::env::var("SWORDMAN_EMBROIDERER").as_deref().ok(),
        ),
    ) {
        (true, true, true) => &[Swordsman, Archer, Umbrella, Embroiderer],
        (true, false, true) => &[Swordsman, Archer, Embroiderer],
        (false, true, true) => &[Swordsman, Umbrella, Embroiderer],
        (false, false, true) => &[Swordsman, Embroiderer],
        (true, true, false) => &[Swordsman, Archer, Umbrella],
        (false, true, false) => &[Swordsman, Umbrella],
        (true, false, false) => &[Swordsman, Archer],
        _ => &[Swordsman],
    }
}
