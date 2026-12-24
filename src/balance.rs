//! Authored field economy. A rank selects one row for spawn, life and rewards.
//! Quantities are integers, chances are per thousand except sand (percent).
use crate::inventory::{EnemyRank, Item, Product};
#[cfg(test)]
mod builds;

pub const PITY_LIMIT: u16 = 150;

pub struct Encounter {
    pub hp_factor: i32,
    pub respawn_seconds: Option<(u16, u16)>,
    pub xp: u64,
    pub gold: u32,
    pub sand: (u32, u32, u32), // chance, minimum, maximum
    pub medicine: u32,
    pub junk: u32,
    pub gear: u32,
}

impl EnemyRank {
    /// Reward is attached to the defeated enemy. Manual and unattended
    /// play use the same table, independent of the winner's level.
    pub const fn experience(self, level: u16) -> u64 {
        match self {
            Self::Elite if level >= 35 => 118,
            _ => self.encounter().xp,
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
        let (hp_factor, respawn_seconds, xp, gold, sand, medicine, junk, gear) = match self {
            Normal => (1, Some((10, 15)), 10, 2, (1, 1, 1), 25, 100, 1),
            Enhanced => (2, Some((20, 30)), 18, 4, (3, 1, 1), 50, 150, 2),
            Elite => (6, Some((60, 120)), 95, 12, (15, 1, 2), 150, 300, 10),
            Leader => (13, Some((180, 300)), 180, 35, (50, 1, 3), 350, 500, 30),
            Boss => (16, None, 450, 100, (100, 3, 5), 1000, 1000, 100),
        };
        Encounter {
            hp_factor,
            respawn_seconds,
            xp,
            gold,
            sand,
            medicine,
            junk,
            gear,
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
        (25 + 4 * i32::from(level)) * self.hp_factor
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

#[test]
fn tables_reference_valid_rewards_and_resolvable_merchants() {
    use crate::quests::{Npc, Quest};
    use EnemyRank::*;
    for rank in [Normal, Enhanced, Elite, Leader, Boss] {
        let row = rank.encounter();
        let (chance, min, max) = row.sand;
        assert!(row.hp_factor > 0 && row.xp > 0 && row.gold > 0);
        assert!(chance <= 100 && min > 0 && min <= max);
        assert!(row.medicine.max(row.junk).max(row.gear) <= 1000);
        assert_eq!(row.respawn_seconds.is_none(), rank == Boss);
        if let Some((min, max)) = row.respawn_seconds {
            assert!(0 < min && min <= max && max < u16::MAX / 60);
        }
    }
    for quest in Quest::ALL {
        let d = quest.details();
        assert!(d.target > 0 && d.level > 0 && d.xp > 0 && d.goods.count > 0);
        assert!(Npc::ALL.contains(&d.npc));
        assert!(
            Product::ALL
                .iter()
                .any(|p| p.contents().contains(&(d.goods.item, 1)))
        );
    }
    for p in Product::ALL {
        assert!(p.price() > 0);
        for &(item, count) in p.contents() {
            assert!(count > 0 && item.limit() > 0);
        }
    }
}
