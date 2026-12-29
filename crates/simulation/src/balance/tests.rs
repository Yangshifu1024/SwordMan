use super::*;

#[test]
fn monster_life_triples_all_field_ranks_and_practice_guards() {
    use EnemyRank::*;
    for (rank, level, base) in [
        (Normal, 1, 29),
        (Enhanced, 20, 210),
        (Elite, 35, 990),
        (Leader, 14, 2025),
        (Leader, 50, 4725),
        (Leader, 100, 6800),
        (Leader, 150, 8125),
        (Boss, 200, 13_200),
    ] {
        assert_eq!(rank.life(level), base * 3, "{rank:?} Lv.{level}");
    }
    let court = crate::enemy::Arena::battle();
    let hp: Vec<_> = court.mobs.iter().map(|m| m.hp).collect();
    assert_eq!(hp, [288, 396, 240, 240]);
    assert!(court.mobs.iter().all(|m| m.hp == m.max));
}

#[test]
fn tables_reference_valid_rewards_and_resolvable_merchants() {
    use crate::quests::Npc;
    use EnemyRank::*;
    for rank in [Normal, Enhanced, Elite, Leader, Boss] {
        let row = rank.encounter();
        let (chance, min, max) = row.sand;
        assert!(row.hp_factor > 0 && row.xp > 0 && row.gold > 0);
        assert!(chance <= 100 && min > 0 && min <= max);
        assert!(row.medicine.max(row.junk) <= 1000);
        assert_eq!(row.respawn_seconds.is_none(), rank == Boss);
        if let Some((min, max)) = row.respawn_seconds {
            assert!(0 < min && min <= max && max < u16::MAX / 60);
        }
    }
    for quest in crate::scene::City::ALL
        .into_iter()
        .flat_map(crate::quests::Quest::at)
    {
        let d = quest.details();
        assert!(d.target > 0 && d.level > 0 && d.xp > 0 && d.goods.count > 0);
        assert!(Npc::ALL.contains(&d.npc));
        assert!(
            d.goods.item == Item::Sand
                || Product::ALL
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

#[test]
fn experience_scales_monotonically_above_chapter_one() {
    use EnemyRank::*;
    let ranks = [Normal, Enhanced, Elite, Leader, Boss];
    for lvl in 1..=15 {
        assert_eq!(
            ranks.map(|r| r.experience(lvl)),
            [10, 18, 95, 180, 450],
            "chapter 1 baseline at Lv.{lvl}"
        );
    }
    for lvl in 16..=200 {
        for r in ranks {
            assert!(
                r.experience(lvl) >= r.experience(lvl - 1),
                "{r:?} regressed at Lv.{lvl}"
            );
        }
        let row = ranks.map(|r| r.experience(lvl));
        assert!(
            row.windows(2).all(|w| w[0] < w[1]),
            "rank XP order broken at Lv.{lvl}: {row:?}"
        );
    }
    assert!(Normal.experience(150) >= 35);
    assert!(Boss.experience(200) > 2500);
}
