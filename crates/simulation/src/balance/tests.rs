use super::*;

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
