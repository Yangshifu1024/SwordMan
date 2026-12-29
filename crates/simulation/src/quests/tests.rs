use super::*;
use crate::inventory::CAPACITY;

impl Quests {
    pub fn deliver(
        &mut self,
        q: Quest,
        npc: Npc,
        progress: &mut Progress,
        bag: &mut Bag,
    ) -> Result<(), String> {
        self.deliver_at(City::Qingmo, q, npc, progress, bag)
    }

    pub fn current(&self) -> Option<Quest> {
        self.current_at(City::Qingmo)
    }

    pub fn cycle(&mut self) {
        self.cycle_at(City::Qingmo)
    }

    pub fn destination(&self) -> Option<Npc> {
        self.destination_at(City::Qingmo)
    }

    pub fn tracker(&self, level: u16) -> Option<(&'static str, String)> {
        self.tracker_at(City::Qingmo, level)
    }

    fn summary(&self, level: u16) -> String {
        self.tracker(level)
            .map_or_else(String::new, |(name, detail)| {
                if detail.is_empty() {
                    name.into()
                } else {
                    format!("{name}   ·   {detail}")
                }
            })
    }
}

#[test]
fn wolves_only_count_in_chama_and_full_bag_keeps_reward_available() {
    let mut q = Quests::default();
    assert_eq!(q.refresh(1), Some(Quest::Wolves));
    q.kill(Region::Pine, Kind::Wolf);
    q.kill(Region::Chama, Kind::WolfKing);
    for _ in 0..9 {
        q.kill(Region::Chama, Kind::Wolf);
    }
    assert!(q.summary(1).contains("9 / 10"));
    assert_eq!(q.ready(Npc::Inn), None);
    q.kill(Region::Chama, Kind::Wolf);
    assert_eq!(q.destination(), Some(Npc::Inn));
    let mut p = Progress::default();
    let mut bag = Bag {
        slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
        ..Bag::default()
    };
    let before = (q.clone(), p.clone(), bag.clone());
    assert!(
        q.deliver(Quest::Wolves, Npc::Trader, &mut p, &mut bag)
            .is_err()
    );
    assert!(
        q.deliver(Quest::Wolves, Npc::Inn, &mut p, &mut bag)
            .is_err()
    );
    assert_eq!((q.clone(), p.clone(), bag.clone()), before);
    bag.slots.pop();
    q.deliver(Quest::Wolves, Npc::Inn, &mut p, &mut bag)
        .unwrap();
    let mut expected = Progress::default();
    expected.gain(150);
    assert_eq!(p, expected);
    assert_eq!((bag.gold, bag.count(Item::Jinchuang)), (80, 5));
    let mut loaded: Quests = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
    loaded.validate().unwrap();
    loaded.kill(Region::Chama, Kind::Wolf);
    assert_eq!(loaded.refresh(3), None);
    assert!(
        loaded
            .deliver(Quest::Wolves, Npc::Inn, &mut p, &mut bag)
            .is_err()
    );
    assert_eq!(loaded, q);
    assert_eq!(p, expected);
    assert_eq!((bag.gold, bag.count(Item::Jinchuang)), (80, 5));
    loaded.follow(Quest::Caravan);
    assert!(loaded.summary(3).contains("还差 2 级"));
    assert!(loaded.summary(3).contains("云脚茶田"));
    assert_eq!(loaded.refresh(5), Some(Quest::Caravan));
    assert!(loaded.summary(5).contains("铁辕"));
}

#[test]
fn cargo_progress_never_needs_a_slot_and_survives_a_failed_reward() {
    let mut q = Quests::default();
    assert_eq!(q.collect(Item::Quest, 3), 0);
    q.refresh(5);
    let mut p = Progress {
        level: 5,
        ..Progress::default()
    };
    let mut bag = Bag {
        slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
        ..Bag::default()
    };
    assert_eq!(q.collect(Item::Fang, 3), 0);
    assert_eq!(q.collect(Item::Quest, 2), 2);
    assert_eq!(q.ready(Npc::Boatman), None);
    assert!(
        q.deliver(Quest::Cargo, Npc::Boatman, &mut p, &mut bag)
            .is_err()
    );
    assert_eq!(q.collect(Item::Quest, 4), 1);
    assert_eq!(q.ready(Npc::Boatman), Some(Quest::Cargo));
    let before = (q.clone(), p.clone(), bag.clone());
    assert_eq!(
        q.deliver(Quest::Cargo, Npc::Boatman, &mut p, &mut bag)
            .unwrap_err(),
        "行囊已满"
    );
    assert_eq!((q.clone(), p.clone(), bag.clone()), before);
    bag.slots.pop();
    q.deliver(Quest::Cargo, Npc::Boatman, &mut p, &mut bag)
        .unwrap();
    assert_eq!((bag.count(Item::Quest), bag.count(Item::Jinchuang)), (0, 3));
    assert_eq!(bag.slots.len(), CAPACITY);
    assert_eq!(q.ready(Npc::Boatman), None);
    assert_eq!(q.collect(Item::Quest, 1), 0);
    assert_eq!(q.stage(Quest::Cargo, p.level), Stage::Done);
}

#[test]
fn early_rescue_survives_respawn_and_branch_order_does_not_matter() {
    for west_first in [true, false] {
        let mut q = Quests::default();
        let mut p = Progress {
            level: 30,
            ..Progress::default()
        };
        let mut bag = Bag::default();
        q.refresh(1);
        assert!(q.rescue().is_err());
        q.kill(Region::Chama, Kind::Iron);
        q.rescue().unwrap();
        q.kill(Region::Chama, Kind::Iron);
        assert!(q.rescue().is_err());
        assert!(q.rescued());
        q.refresh(p.level);
        assert_eq!(q.ready(Npc::Inn), Some(Quest::Caravan));
        q.kill(Region::Gorge, Kind::Boss);
        for _ in 0..8 {
            q.kill(Region::Reed, Kind::Beast);
            q.kill(Region::Pine, Kind::Guard);
        }
        assert_eq!(q.ready(Npc::Ink), None);
        for _ in 0..8 {
            q.kill(Region::Pine, Kind::Beast);
        }
        let mut branches = [(Quest::Pine, Npc::Ink), (Quest::Reed, Npc::Boatman)];
        if !west_first {
            branches.reverse();
        }
        for (i, (quest, npc)) in branches.into_iter().enumerate() {
            assert!(!q.north_open());
            q.deliver(quest, npc, &mut p, &mut bag).unwrap();
            assert_eq!(q.pine_unlocked(), west_first || i == 1);
            assert_eq!(q.ferry_open(), !west_first || i == 1);
            q.validate().unwrap();
        }
        assert!(q.north_open());
        assert_eq!(q.ready(Npc::Keeper), None);
        q.kill(Region::Gorge, Kind::Boss);
        q.deliver(Quest::Gorge, Npc::Keeper, &mut p, &mut bag)
            .unwrap();
        q.validate().unwrap();
        assert_eq!(q.ready(Npc::Keeper), None);
    }
}

#[test]
fn tracking_can_be_disabled_without_losing_kills_or_quest_access() {
    let mut q = Quests::default();
    q.refresh(1);
    for _ in 0..6 {
        q.cycle();
    }
    assert!(q.summary(1).is_empty());
    for _ in 0..10 {
        q.kill(Region::Chama, Kind::Wolf);
    }
    assert_eq!(q.ready(Npc::Inn), Some(Quest::Wolves));
    assert_eq!(q.destination(), None);
    q.cycle();
    assert_eq!(q.destination(), Some(Npc::Inn));
    assert_eq!(q.current(), Some(Quest::Wolves));
    assert_eq!(q.stage(Quest::Wolves, 1), Stage::Deliver);
    q.claimed.insert(Quest::Wolves);
    assert!(q.validate().is_err());
}

#[test]
fn full_chapter_survives_disk_reloads_in_either_clue_order() {
    use crate::{
        save::Profile,
        storage::{FileStore, Store},
    };
    use std::fs;

    fn turn_in(p: &mut Profile, q: Quest, npc: Npc) {
        assert_eq!(p.quests.ready(npc), Some(q));
        p.quests
            .deliver(q, npc, &mut p.progress, &mut p.bag)
            .unwrap();
        assert!(p.quests.claimed.contains(&q));
    }

    for west_first in [true, false] {
        let folder = std::env::temp_dir().join(format!(
            "swordman-chapter-{}-{west_first}",
            std::process::id()
        ));
        fs::create_dir(&folder).unwrap();
        let mut revision = 0;
        let mut reload = |p: &mut Profile| {
            revision = FileStore::new(folder.clone())
                .commit(p.id, revision, p)
                .unwrap();
            let record = FileStore::new(folder.clone()).load(p.id).unwrap().unwrap();
            assert_eq!(record.revision, revision);
            assert_eq!(record.data, *p);
            *p = record.data;
            p.quests.validate().unwrap();
            p.progress.validate().unwrap();
            p.bag.validate().unwrap();
        };

        let mut p = Profile {
            name: "沈听澜".into(),
            ..Profile::default()
        };
        assert_eq!(p.quests.refresh(p.progress.level), Some(Quest::Wolves));
        for _ in 0..10 {
            p.quests.kill(Region::Chama, Kind::Wolf);
        }
        // Batch the intervening hunting XP. The reward itself crosses Lv.5.
        p.progress.gain(1_200);
        assert_eq!(p.quests.refresh(p.progress.level), None);
        turn_in(&mut p, Quest::Wolves, Npc::Inn);
        assert_eq!((p.progress.level, p.progress.xp), (5, 50));
        assert!(p.quests.needs_cargo());
        p.quests.kill(Region::Chama, Kind::Iron);
        p.progress.gain(95);
        p.quests.rescue().unwrap();
        turn_in(&mut p, Quest::Caravan, Npc::Inn);
        for _ in 0..3 {
            p.quests.kill(Region::Chama, Kind::Fox);
            p.progress.gain(10);
            assert_eq!(p.quests.collect(Item::Quest, 1), 1);
        }
        reload(&mut p);
        assert_eq!(p.bag.count(Item::Quest), 0);
        assert_eq!(p.quests.ready(Npc::Boatman), Some(Quest::Cargo));
        turn_in(&mut p, Quest::Cargo, Npc::Boatman);
        assert_eq!(p.bag.count(Item::Quest), 0);
        assert_eq!((p.progress.level, p.progress.xp), (6, 425));

        p.progress.gain(13_000);
        assert_eq!((p.progress.level, p.progress.xp), (15, 375));
        assert_eq!(p.quests.refresh(p.progress.level), Some(Quest::HerbAid));
        let mut clues = [
            (Quest::Pine, Region::Pine, Kind::Beast, 18, Npc::Ink),
            (Quest::Reed, Region::Reed, Kind::Raider, 10, Npc::Boatman),
        ];
        if !west_first {
            clues.reverse();
        }
        for (i, (q, region, kind, xp, npc)) in clues.into_iter().enumerate() {
            for _ in 0..8 {
                p.quests.kill(region, kind);
                p.progress.gain(xp);
            }
            assert!(!p.quests.north_open());
            turn_in(&mut p, q, npc);
            reload(&mut p);
            assert_eq!(p.quests.pine_unlocked(), west_first || i == 1);
            assert_eq!(p.quests.ferry_open(), !west_first || i == 1);
            assert_eq!(p.quests.north_open(), i == 1);
        }
        assert_eq!((p.progress.level, p.progress.xp), (17, 749));
        assert!(!p.quests.active.contains_key(&Quest::Gorge));
        // The gate is already open, but the commission unlocks only at
        // Lv.30 (74,300 cumulative XP on the calibrated curve).
        p.progress.gain(53_850);
        assert_eq!(p.progress.level, 29);
        p.quests.refresh(29);
        assert!(!p.quests.active.contains_key(&Quest::Gorge));
        p.progress.gain(1);
        assert_eq!(p.progress.level, 30);
        p.quests.refresh(p.progress.level);
        assert!(p.quests.active.contains_key(&Quest::Gorge));
        p.progress.gain(1_799);
        p.quests.kill(Region::Gorge, Kind::Boss);
        p.progress.gain(450);
        turn_in(&mut p, Quest::Gorge, Npc::Keeper);
        reload(&mut p);
        assert_eq!((p.progress.level, p.progress.xp), (32, 99));
        assert_eq!(p.bag.gold, 1_560);
        let items = [
            Item::Quest,
            Item::Jinchuang,
            Item::SmallPill,
            Item::LargePill,
        ];
        assert_eq!(items.map(|item| p.bag.count(item)), [0, 18, 8, 6]);
        assert!(p.quests.north_open());
        assert!(Quest::ALL.iter().all(|q| p.quests.claimed.contains(q)));
        let completed = p.clone();
        assert_eq!(p.quests.refresh(p.progress.level), None);
        p.quests.kill(Region::Gorge, Kind::Boss);
        for q in Quest::ALL {
            let npc = q.details().npc;
            assert_eq!(p.quests.ready(npc), None);
            assert!(
                p.quests
                    .deliver(q, npc, &mut p.progress, &mut p.bag)
                    .is_err()
            );
        }
        assert_eq!(p, completed);
        fs::remove_dir_all(folder).unwrap();
    }
}

#[test]
fn inspecting_a_locked_quest_does_not_replace_the_tracked_goal() {
    let mut q = Quests::default();
    q.refresh(1);
    assert_eq!(q.current(), Some(Quest::Wolves));
    assert_eq!(q.stage(Quest::Wolves, 1), Stage::Active(0));
    assert_eq!(q.stage(Quest::Caravan, 1), Stage::Training);
    assert_eq!(q.stage(Quest::Pine, 1), Stage::Locked);
    q.follow(Quest::Pine);
    assert_eq!(q.current(), Some(Quest::Wolves));
    q.follow(Quest::Caravan);
    assert_eq!(q.current(), Some(Quest::Caravan));
    q.follow(Quest::Caravan);
    assert_eq!(q.current(), None);
    for _ in 0..10 {
        q.kill(Region::Chama, Kind::Wolf);
    }
    assert_eq!(q.stage(Quest::Wolves, 1), Stage::Deliver);
    q.cycle();
    assert_eq!(q.current(), Some(Quest::Wolves));
}

#[test]
fn early_gorge_boss_victory_is_remembered_and_chapter_end_guides_next_city() {
    use crate::scene::City;
    let mut q = Quests::default();
    q.refresh(20);
    q.rescued = true;
    for early in [Quest::Pine, Quest::Reed] {
        q.claimed.insert(early);
    }
    assert!(q.north_open());
    // Defeating Gorge boss at Lv.25 before Quest::Gorge unlocks at Lv.35 is recorded.
    q.kill(Region::Gorge, Kind::Boss);
    assert_eq!(q.stage(Quest::Gorge, 25), Stage::Training);
    q.refresh(35);
    assert_eq!(q.stage(Quest::Gorge, 35), Stage::Deliver);

    // At Lv.55 in Chixia with unfinished Qingmo quests, unfinished_elsewhere reports Qingmo.
    assert_eq!(
        q.unfinished_elsewhere(City::Chixia),
        Some((City::Qingmo, Quest::at(City::Qingmo).len() - 2))
    );

    // Once all Qingmo quests are claimed at Lv.42 (< 50), tracker_at guides leveling to Lv.50 for Chixia.
    for &rest in &*Quest::at(City::Qingmo) {
        q.claimed.insert(rest);
    }
    let (_, goal) = q.tracker_at(City::Qingmo, 42).unwrap();
    assert!(goal.contains("Lv.50") && goal.contains("赤霞城"), "goal={goal}");
}
