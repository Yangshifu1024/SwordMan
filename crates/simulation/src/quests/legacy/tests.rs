use super::*;
use crate::{inventory::Item, wild::Kind};

#[test]
fn accepted_letter_and_unfilled_cargo_do_not_imply_travel() {
    let mut q = Quests::default();
    q.refresh_at(City::Qingmo, 200);
    q.refresh_at(City::Chixia, 200);
    q.collect(Item::Quest, 0);
    assert!(!q.visited_chixia());
    assert!(Region::ALL.into_iter().all(|r| !q.visited_region(r)));
    q.collect(Item::Quest, 1);
    assert!(q.visited_region(Region::Chama));
    assert!(!q.visited_chixia());
    q.kill(Region::Sun, Kind::SunLord);
    assert!(q.visited_chixia() && q.visited_region(Region::Sun));
    assert!(!q.visited_region(Region::Canyon));
}

#[test]
fn credited_targets_recover_only_their_own_maps() {
    for (quest, region) in [
        (Quest::Wolves, Region::Chama),
        (Quest::Cargo, Region::Chama),
        (Quest::Pine, Region::Pine),
        (Quest::Reed, Region::Reed),
        (Quest::Gorge, Region::Gorge),
        (Quest::Cart, Region::Canyon),
        (Quest::WaterMap, Region::Canyon),
        (Quest::Oasis, Region::Dunes),
        (Quest::Sluice, Region::Sun),
        (Quest::Sun, Region::Sun),
    ] {
        let mut q = Quests::default();
        q.active.insert(quest, 1);
        for r in Region::ALL {
            assert_eq!(q.visited_region(r), r == region);
        }
        q.active.clear();
        q.claimed.insert(quest);
        for r in Region::ALL {
            assert_eq!(q.visited_region(r), r == region);
        }
    }
    let mut q = Quests::default();
    q.claimed.insert(Quest::Letter);
    assert!(q.visited_chixia());
    assert!(Region::ALL.into_iter().all(|r| !q.visited_region(r)));
}
