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
        assert_eq!(counts(&Arena::wild(region)), expected, "{region:?}");
    }
}
