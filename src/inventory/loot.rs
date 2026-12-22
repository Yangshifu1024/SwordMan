//! Called once per field kill, independently of pickup filters and capacity.
use super::{Bag, Item, Stack};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyRank {
    Normal,
    Enhanced,
    Elite,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Chapter one has three elites and no separate leader spawn"
        )
    )]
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
mod tests {
    use super::{Bag, EnemyRank::*};

    #[test]
    fn regional_medicine_follows_enemy_level_without_changing_drop_odds() {
        use super::Item::*;
        for (level, item) in [
            (14, Jinchuang),
            (15, SmallPill),
            (39, SmallPill),
            (40, LargePill),
            (80, JadePill),
            (120, RevivePill),
        ] {
            let mut field = Bag::default();
            let mut original = field.clone();
            let mut expected = original.loot(Boss, true);
            expected
                .iter_mut()
                .find(|d| d.item == Jinchuang)
                .unwrap()
                .item = item;
            assert_eq!(field.field_loot(Boss, level), expected);
            assert_eq!(field, original);
        }
    }

    #[test]
    fn pity_advances_on_eligible_normal_misses_and_resets_on_generation() {
        let mut bag = Bag::default();
        for misses in 1..=150 {
            assert_eq!(bag.sand_drop(Normal, true, 1), 0);
            assert_eq!(bag.pity, misses);
        }
        assert_eq!(bag.sand_drop(Normal, false, 0), 0);
        assert_eq!(bag.sand_drop(Elite, true, 99), 0);
        assert_eq!(bag.sand_drop(Boss, true, 0).min(3), 3);
        assert_eq!(bag.pity, 150);
        assert_eq!(bag.sand_drop(Normal, true, 99), 1);
        assert_eq!(bag.pity, 0);
        assert_eq!(bag.sand_drop(Normal, true, 99), 0);
        assert_eq!(bag.sand_drop(Normal, true, 0), 1);
        assert_eq!(bag.pity, 0);
    }

    #[test]
    fn each_sand_table_has_the_documented_rate_and_quantity() {
        let mut bag = Bag::default();
        for (rank, chance, min, max) in [
            (Normal, 1, 1, 1),
            (Enhanced, 3, 1, 1),
            (Elite, 15, 1, 2),
            (Leader, 50, 1, 3),
            (Boss, 100, 3, 5),
        ] {
            for roll in 0..100 {
                let amount = bag.sand_drop(rank, true, roll);
                if roll < chance {
                    assert!((min..=max).contains(&amount));
                } else {
                    assert_eq!(amount, 0);
                }
            }
        }
    }
}
