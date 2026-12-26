//! Called once per field kill, independently of pickup filters and capacity.
use super::{Bag, Item, Stack};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyRank {
    Normal,
    Enhanced,
    Elite,
    Leader,
    Boss,
}

impl Bag {
    // Persist the ordinary game RNG cursor with the resulting loot counters.
    fn roll(&mut self, range: u32) -> u32 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (((self.rng >> 32) * u64::from(range)) >> 32) as u32
    }

    fn sand_drop(&mut self, rank: EnemyRank, eligible: bool, roll: u32) -> u32 {
        let (chance, min, max) = rank.encounter().sand;
        if rank == EnemyRank::Normal {
            if !eligible {
                return 0;
            }
            if roll >= chance && self.pity < crate::balance::PITY_LIMIT {
                self.pity += 1;
                return 0;
            }
            self.pity = 0;
        } else if roll >= chance {
            return 0;
        }
        // A fixed quantity must not move the saved random cursor.
        if max == min {
            min
        } else {
            min + self.roll(max - min + 1)
        }
    }

    pub fn field_loot(&mut self, rank: EnemyRank, level: u16) -> Vec<Stack> {
        let mut drops = self.loot(rank, true);
        for drop in &mut drops {
            if drop.item == Item::Jinchuang {
                drop.item = crate::balance::medicine(level);
            }
        }
        drops
    }

    /// Eligibility applies to the ordinary monster's sand roll and pity only.
    /// All non-sand rates are initial Chama estimates, in parts per thousand.
    pub fn loot(&mut self, rank: EnemyRank, eligible: bool) -> Vec<Stack> {
        let crate::balance::Encounter {
            gold,
            medicine,
            junk,
            gear,
            ..
        } = rank.encounter();
        let mut drops = vec![Stack::new(Item::Gold, gold)];
        let roll = self.roll(100);
        let sand = self.sand_drop(rank, eligible, roll);
        if sand > 0 {
            drops.push(Stack::new(Item::Sand, sand));
        }
        if self.roll(1000) < medicine {
            drops.push(Stack::new(Item::Jinchuang, 1));
        }
        if self.roll(1000) < junk {
            let index = self.roll(Item::JUNK.len() as u32) as usize;
            drops.push(Stack::new(Item::JUNK[index], 1));
        }
        if self.roll(1000) < gear {
            drops.push(Stack::new(Item::RareGear, 1));
        }
        drops
    }
}

#[cfg(test)]
mod tests;
