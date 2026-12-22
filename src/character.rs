//! Long-lived identity is separate from the replaceable movement and combat pose.
use crate::{combat::Strike, input::InputCursor, movement::Hero, town::Visit};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// The offline session controls one entity. This marker is never a save key.
#[derive(Resource)]
pub struct LocalPlayer;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CharacterId(pub u64);

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponId(pub u64);

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub struct InnId(pub u64);

impl InnId {
    pub const RAIN: Self = Self(1);
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum School {
    Swordsman,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    Daybreak(WeaponId),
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
        Self {
            id,
            name: name.to_owned(),
            school: School::Swordsman,
            weapon: Weapon::Daybreak(weapon),
            inn: InnId::RAIN,
        }
    }

    // The input layer knows only the three slots. Combo branches are chosen
    // by combat at execution time, after jumping and checking action windows.
    pub fn slots(&self) -> [Strike; 3] {
        match (self.school, self.weapon) {
            (School::Swordsman, Weapon::Daybreak(_)) => {
                [Strike::Light, Strike::Heavy, Strike::Dash]
            }
        }
    }
}
