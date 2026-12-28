//! Authored field economy. A rank selects one row for spawn, life and rewards.
//! Quantities are integers, chances are per thousand except sand (percent).
use crate::inventory::{EnemyRank, Item, Product};
#[cfg(test)]
mod builds;

pub const PITY_LIMIT: u16 = 150;
pub(crate) const FIELD_REWARD_CUTOFF: u16 = 5;

pub(crate) fn field_rewards_allowed(hero: u16, enemy: u16) -> bool {
    hero.saturating_sub(enemy) < FIELD_REWARD_CUTOFF
}

/// 只对配置的基础气血应用一次，重生和脱战回满时不再叠加。
pub(crate) const fn monster_life(base: i32) -> i32 {
    base * 3
}

pub struct Encounter {
    pub hp_factor: i32,
    pub respawn_seconds: Option<(u16, u16)>,
    pub xp: u64,
    pub gold: u32,
    pub sand: (u32, u32, u32), // chance, minimum, maximum
    pub medicine: u32,
    pub junk: u32,
}

impl EnemyRank {
    /// 通过个人等级差检查后，手动与挂机都按同一张表结算。
    pub const fn experience(self, level: u16) -> u64 {
        let base = self.encounter().xp;
        let span = level.saturating_sub(15) as u64;
        match self {
            Self::Normal => base + span / 5,
            Self::Enhanced => base + span * 2 / 5,
            Self::Elite if level >= 35 => 118 + (level - 35) as u64 * 3 / 2,
            Self::Elite => base + span,
            Self::Leader => base + span * 4,
            Self::Boss => base + span * 12,
        }
    }

    // Equal-level test duels use the starter sword. Early enemies have a
    // much smaller base pool relative to the player's opening combo.
    pub fn life(self, level: u16) -> i32 {
        let mut row = self.encounter();
        if self == Self::Leader {
            row.hp_factor = match level {
                0..=15 => 25,
                16..=50 => 21,
                51..=100 => 16,
                _ => row.hp_factor,
            };
        }
        row.life(level)
    }

    pub const fn encounter(self) -> Encounter {
        use EnemyRank::*;
        let (hp_factor, respawn_seconds, xp, gold, sand, medicine, junk) = match self {
            Normal => (1, Some((10, 15)), 10, 2, (1, 1, 1), 25, 100),
            Enhanced => (2, Some((20, 30)), 18, 4, (3, 1, 1), 50, 150),
            Elite => (6, Some((60, 120)), 95, 12, (15, 1, 2), 150, 300),
            Leader => (13, Some((180, 300)), 180, 35, (50, 1, 3), 350, 500),
            Boss => (16, None, 450, 100, (100, 3, 5), 1000, 1000),
        };
        Encounter {
            hp_factor,
            respawn_seconds,
            xp,
            gold,
            sand,
            medicine,
            junk,
        }
    }
}

impl Encounter {
    pub fn delay(&self, roll: u32) -> u16 {
        let Some((min, max)) = self.respawn_seconds else {
            return u16::MAX;
        };
        (min + (roll % u32::from(max - min + 1)) as u16) * 60
    }
    pub fn life(&self, level: u16) -> i32 {
        monster_life((25 + 4 * i32::from(level)) * self.hp_factor)
    }
}

pub fn medicine(level: u16) -> Item {
    match level {
        120.. => Item::RevivePill,
        80.. => Item::JadePill,
        40.. => Item::LargePill,
        15.. => Item::SmallPill,
        _ => Item::Jinchuang,
    }
}

impl Product {
    pub const fn price(self) -> u64 {
        match self {
            Self::Cake => 4,
            Self::Jinchuang => 8,
            Self::SmallPill => 28,
            Self::LargePill => 96,
            Self::JadePill => 250,
            // At Lv.120 an untrained swordsman recovers 3,041 HP vs 2,500.
            Self::RevivePill => 300,
            Self::TravelPack => 80,
            Self::JourneyPack => 220,
            Self::Tassel => 300,
            Self::FishSeal => 150,
            Self::PineSeal => 450,
        }
    }
}

#[cfg(test)]
mod tests;
