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
