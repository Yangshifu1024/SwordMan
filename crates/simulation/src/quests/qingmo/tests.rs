use super::*;
use crate::{
    inventory::Bag,
    progression::Progress,
    quests::Stage,
    scene::{City, Region},
    wild::Kind,
};

#[test]
fn qingmo_counts_and_reward_totals_match_design_doc() {
    assert_eq!(QUESTS.len(), 24);
    assert_eq!(QUESTS[0], Wolves);
    let main: Vec<_> = QUESTS.iter().copied().filter(|q| q.kind().is_main()).collect();
    let side: Vec<_> = QUESTS.iter().copied().filter(|q| !q.kind().is_main()).collect();
    assert_eq!(main.len(), 11);
    assert_eq!(side.len(), 13);
    assert_eq!(main.iter().map(|q| q.details().xp).sum::<u64>(), 36_050);
    assert_eq!(main.iter().map(|q| q.details().gold).sum::<u64>(), 3_200);
    assert_eq!(side.iter().map(|q| q.details().xp).sum::<u64>(), 25_100);
    assert_eq!(side.iter().map(|q| q.details().gold).sum::<u64>(), 3_480);
    assert_eq!(
        side.iter()
            .filter(|q| q.details().goods.item == Item::Sand)
            .map(|q| q.details().goods.count)
            .sum::<u32>(),
        20
    );
    // All 10 permanent Qingmo NPCs have at least one contract.
    for npc in Npc::ALL {
        assert!(
            QUESTS.iter().any(|q| q.details().npc == npc),
            "NPC {npc:?} has no Qingmo quest"
        );
    }
    // Every inspection spot mask is pairwise disjoint.
    let mut union = 0u32;
    for &q in QUESTS {
        let mask = spot_mask(q);
        assert_eq!(union & mask, 0, "overlapping spot mask on {q:?}");
        union |= mask;
        assert_eq!(mask.count_ones() as u16, q.details().inspections, "{q:?}");
    }
    assert_eq!(union, ALL_SPOTS_MASK);
}

#[test]
fn huaiyin_roof_requires_height_and_archive_carries_over_on_unlock() {
    let mut q = Quests::default();
    let mut p = Progress::default();
    let mut bag = Bag::default();
    // Standing on the ground below the boatman house cannot trigger the roof parcel.
    assert_eq!(q.qingmo_prompt(None, vec2(-57., 31.), 0.), None);
    assert_eq!(q.inspect_qingmo(None, vec2(-57., 31.), 0.), None);
    // Standing on the roof (y = 3.35) records the parcel before HomeBoat unlocks.
    assert!(q.qingmo_prompt(None, vec2(-57., 31.), 3.35).is_some());
    assert!(q.inspect_qingmo(None, vec2(-57., 31.), 3.35).is_some());
    assert_eq!(q.qingmo_prompt(None, vec2(-57., 31.), 3.35), Some("回顾线索"));
    assert_eq!(q.archive.get(&HomeBoat), Some(&1));
    q.validate().unwrap();
    // Unlocking HomeBoat moves archive progress into inspected.
    q.kill(Region::Chama, Kind::Iron);
    q.rescue().unwrap();
    p.level = 17;
    q.refresh_at(City::Qingmo, p.level);
    assert_eq!(q.inspected.get(&HomeBoat), Some(&1));
    assert!(!q.archive.contains_key(&HomeBoat));
    q.validate().unwrap();
    // Complete Reed stop and 6 hooks (either order).
    let reed_pos = station(Region::Reed, "苇洲").unwrap();
    assert!(q.inspect_qingmo(Some(Region::Reed), reed_pos, 0.).is_some());
    for _ in 0..6 {
        q.kill(Region::Reed, Kind::Hook);
    }
    assert_eq!(q.stage(HomeBoat, p.level), Stage::Deliver);
    q.deliver_at(City::Qingmo, HomeBoat, Npc::Granny, &mut p, &mut bag)
        .unwrap();
    assert!(q.home_boat_done());
    assert_eq!(q.qingmo_mask & spot_mask(HomeBoat), 0);
    q.validate().unwrap();
}

#[test]
fn enhancement_court_and_breakthrough_track_properly() {
    let mut q = Quests::default();
    let mut p = Progress {
        level: 30,
        ..Progress::default()
    };
    let mut bag = Bag::default();
    // Forging to +5 before refreshing marks FirstForge immediately ready upon unlock.
    q.note_enhancement(5);
    q.note_court_victory(City::Qingmo, 20);
    q.refresh_at(City::Qingmo, p.level);
    assert_eq!(q.stage(FirstForge, p.level), Stage::Deliver);
    assert_eq!(q.stage(MistTrial, p.level), Stage::Deliver);
    assert_eq!(q.stage(Breakthrough, p.level), Stage::Locked);
    q.deliver_at(City::Qingmo, FirstForge, Npc::Smith, &mut p, &mut bag)
        .unwrap();
    assert_eq!(bag.count(Item::Sand), 2);
    q.deliver_at(City::Qingmo, MistTrial, Npc::Coach, &mut p, &mut bag)
        .unwrap();
    // Now Breakthrough is active; clearing court at Lv.30 finishes it.
    assert_eq!(q.stage(Breakthrough, p.level), Stage::Active(0));
    q.note_court_victory(City::Qingmo, 30);
    assert_eq!(q.stage(Breakthrough, p.level), Stage::Deliver);
    q.deliver_at(City::Qingmo, Breakthrough, Npc::Coach, &mut p, &mut bag)
        .unwrap();
    assert_eq!(bag.count(Item::Sand), 5);
    q.validate().unwrap();
}

#[test]
fn morning_bell_pre_inspection_completes_without_duplicate_credit() {
    let mut q = Quests::default();
    let mut p = Progress::default();
    let mut bag = Bag::default();
    q.inspect_qingmo(None, vec2(0., 3.7), 0.).unwrap();
    // Re-reading the same inkstone spot must not credit the boat spot.
    q.inspect_qingmo(None, vec2(0., 3.7), 0.).unwrap();
    assert_eq!(q.archive.get(&MorningBell), Some(&1));
    q.refresh_at(City::Qingmo, 1);
    assert_eq!(q.stage(MorningBell, 1), Stage::Active(1));
    q.inspect_qingmo(None, vec2(54., 42.5), 0.).unwrap();
    assert_eq!(q.stage(MorningBell, 1), Stage::Deliver);
    q.deliver_at(City::Qingmo, MorningBell, Npc::Inn, &mut p, &mut bag)
        .unwrap();
    assert_eq!(q.qingmo_mask & spot_mask(MorningBell), 0);
    q.validate().unwrap();
}

#[test]
fn legacy_save_with_original_chapter_one_claims_remains_valid() {
    let legacy = r#"{
        "active": {},
        "claimed": ["Wolves", "Caravan", "Cargo", "Pine", "Reed", "Gorge"],
        "iron_down": true,
        "rescued": true
    }"#;
    let mut q: Quests = serde_json::from_str(legacy).unwrap();
    q.validate().unwrap();
    assert!(q.pine_unlocked() && q.ferry_open() && q.north_open());
    q.refresh_at(City::Qingmo, 50);
    assert!(q.active.contains_key(&Outpost));
    assert!(q.active.contains_key(&StoneStele));
    assert!(q.active.contains_key(&FourGates));
    q.validate().unwrap();
}
