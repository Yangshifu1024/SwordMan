//! Frozen release-era roster. Keep the before/after comparison per rank and
//! per region, including maps where enhanced enemies did not exist.
use super::*;
pub(super) const BEFORE: [[usize; 5]; 12] = [
    [84, 6, 3, 0, 0],
    [52, 30, 1, 0, 0],
    [88, 0, 1, 0, 0],
    [57, 21, 3, 0, 1],
    [82, 0, 1, 0, 0],
    [37, 48, 1, 0, 0],
    [45, 33, 1, 0, 1],
    [92, 0, 1, 0, 0],
    [94, 0, 1, 0, 0],
    [65, 33, 1, 0, 0],
    [62, 37, 1, 0, 0],
    [57, 32, 1, 0, 1],
];

pub(super) fn counts(arena: &Arena) -> [usize; 5] {
    use crate::inventory::EnemyRank::*;
    [Normal, Enhanced, Elite, Leader, Boss]
        .map(|rank| arena.mobs.iter().filter(|m| m.kind.rank() == rank).count())
}

#[test]
fn release_population_by_region_and_rank() {
    for (region, expected) in Region::ALL.into_iter().zip(BEFORE) {
        assert_eq!(counts(&Arena::legacy(region)), expected, "{region:?}");
    }
}

#[test]
fn full_formations_meet_each_rank_budget_independently() {
    let expected = [
        [259, 20, 9, 1, 0],
        [165, 96, 3, 1, 0],
        [265, 12, 3, 1, 0],
        [173, 66, 9, 1, 1],
        [249, 12, 3, 1, 0],
        [141, 160, 3, 1, 0],
        [143, 102, 3, 1, 1],
        [293, 16, 3, 1, 0],
        [282, 11, 3, 1, 0],
        [199, 102, 3, 1, 0],
        [205, 120, 3, 1, 0],
        [175, 102, 3, 1, 1],
    ];
    let mut total = 0;
    for ((r, after), before) in Region::ALL.into_iter().zip(expected).zip(BEFORE) {
        let a = formation::populate(r);
        assert_eq!(counts(&a), after, "{r:?}");
        assert!((0..3).all(|i| after[i] >= before[i] * 3));
        assert_eq!(sites::camps(r).len() * 8, after[..3].iter().sum::<usize>());
        total += a.mobs.len();
    }
    assert_eq!(total, 3431);
}

#[test]
fn chapter_four_has_five_complete_rosters_and_one_final_boss() {
    let mut total = 0;
    for r in crate::scene::Scene::Tianque.gates() {
        let arena = formation::populate(r);
        assert_eq!(
            counts(&arena),
            [199, 48, 1, 1, usize::from(r == Region::Empyrean)],
            "{r:?}"
        );
        total += arena.mobs.len();
    }
    assert_eq!(total, 1246);
}
