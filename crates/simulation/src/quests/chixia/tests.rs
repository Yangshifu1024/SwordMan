use super::*;
use crate::{
    inventory::{Bag, CAPACITY, Item, Stack},
    progression::Progress,
    scene::City::Qingmo,
    wild::Kind,
};

fn reload(q: &mut Quests) {
    q.validate().unwrap();
    let loaded = serde_json::from_slice::<Quests>(&serde_json::to_vec(q).unwrap()).unwrap();
    assert_eq!(&loaded, q);
    *q = loaded;
    q.validate().unwrap();
}

#[test]
fn old_tracking_survives_the_letter_and_city_specific_mute() {
    let mut q: Quests =
        serde_json::from_str(r#"{"active":{"Cargo":2,"Wolves":3},"tracked":"Cargo"}"#).unwrap();
    let mut p = Progress {
        level: 50,
        ..Progress::default()
    };
    let mut bag = Bag::default();
    reload(&mut q);
    let old = q.tracker_at(Qingmo, 50);
    assert_eq!(q.current_at(Qingmo), Some(Quest::Cargo));
    assert_eq!(q.refresh_at(Chixia, 49), None);
    assert_eq!(q.stage(Quest::Letter, 49), Stage::Training);
    assert_eq!(q.stage(Quest::Cart, 50), Stage::Locked);
    assert_eq!(q.refresh_at(Chixia, 50), Some(Quest::Letter));
    assert_eq!(q.refresh_at(Chixia, 50), None);
    assert_eq!(q.ready_at(Chixia, Npc::Clerk), Some(Quest::Letter));
    assert_eq!(q.ready_at(Qingmo, Npc::Clerk), None);
    assert_eq!(q.destination_at(Chixia), Some(Npc::Clerk));
    assert!(
        q.tracker_at(Chixia, 50)
            .unwrap()
            .1
            .contains(Npc::Clerk.at(Chixia).0)
    );
    q.cycle_at(Chixia);
    reload(&mut q);
    assert_eq!(q.tracker_at(Qingmo, 50), old);
    assert_eq!(q.tracker_at(Chixia, 50), None);
    q.follow(Quest::Letter);
    q.deliver_at(Chixia, Quest::Letter, Npc::Clerk, &mut p, &mut bag)
        .unwrap();
    assert_eq!(q.current_at(Chixia), Some(Quest::Cart));
    assert_eq!(q.stage(Quest::Cart, 50), Stage::Training);
    let goal = q.tracker_at(Chixia, 50).unwrap().1;
    assert!(goal.contains("还差 1 级") && goal.contains("覆车坡"));
    q.kill(Region::Canyon, Kind::CliffBlade);
    p.gain(p.needed() - p.current_xp());
    assert_eq!(q.refresh_at(Chixia, p.level), Some(Quest::Cart));
    assert_eq!(q.stage(Quest::Cart, p.level), Stage::Active(0));
    q.kill(Region::Canyon, Kind::CliffBlade);
    q.follow(Quest::Cargo);
    assert_eq!(q.current_at(Qingmo), None);
    reload(&mut q);
    assert_eq!(q.stage(Quest::Cart, p.level), Stage::Active(1));
    assert_eq!(q.stage(Quest::Cargo, p.level), Stage::Active(2));
    assert_eq!(q.current_at(Chixia), Some(Quest::Cart));
}

#[test]
fn six_independent_hand_ins_keep_one_first_kill_and_restore_the_water_only_at_the_gate() {
    use Quest::*;
    for early in [false, true] {
        let mut q = Quests::default();
        let mut p = Progress {
            level: 95,
            ..Progress::default()
        };
        let mut expected = p.clone();
        let mut bag = Bag::default();
        if early {
            q.kill(Region::Sun, Kind::SunLord);
            reload(&mut q);
        }
        assert!(!q.caravan_open() && !q.north_open());
        assert_eq!(q.refresh_at(Chixia, p.level), Some(Letter));
        let mut xp = 0;
        let mut gold = 0;
        for quest in Quest::at(Chixia) {
            let details = quest.details();
            let npc = details.npc;
            assert_eq!(quest.city(), Chixia);
            assert_eq!(q.current_at(Chixia), Some(quest));
            let target = match quest {
                Letter => None,
                Cart => Some((Region::Canyon, Kind::CliffBlade)),
                WaterMap => Some((Region::Canyon, Kind::CliffDart)),
                Oasis => Some((Region::Dunes, Kind::Blowgun)),
                Sluice => Some((Region::Sun, Kind::BronzeGuard)),
                Sun => Some((Region::Sun, Kind::SunLord)),
                _ => unreachable!(),
            };
            if let Some((region, kind)) = target {
                assert!(details.task.contains(kind.name()));
                q.kill(Region::Chama, kind);
                q.kill(region, Kind::Guard);
                q.kill(region, Kind::Boss);
                if quest != Sun || !early {
                    assert_eq!(q.stage(quest, p.level), Stage::Active(0));
                    for _ in 1..details.target {
                        q.kill(region, kind);
                    }
                    assert!(q.ready_at(Chixia, npc).is_none());
                } else {
                    assert_eq!(q.stage(quest, p.level), Stage::Deliver);
                }
                q.kill(region, kind);
                q.kill(region, kind);
            }
            reload(&mut q);
            assert!(!q.water_restored());
            assert_eq!(q.stage(quest, p.level), Stage::Deliver);
            assert_eq!(q.ready_at(Chixia, npc), Some(quest));
            assert_eq!(q.ready_at(Qingmo, npc), None);
            assert!(q.status(quest, p.level).contains(npc.at(Chixia).0));
            let mut full = Bag {
                slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
                ..Bag::default()
            };
            let before = (q.clone(), p.clone(), bag.clone(), full.clone());
            assert!(q.deliver_at(Qingmo, quest, npc, &mut p, &mut bag).is_err());
            assert!(
                q.deliver_at(Chixia, quest, Npc::Smith, &mut p, &mut bag)
                    .is_err()
            );
            assert!(q.deliver_at(Chixia, quest, npc, &mut p, &mut full).is_err());
            assert_eq!((q.clone(), p.clone(), bag.clone(), full), before);
            assert!(!q.water_restored());
            q.deliver_at(Chixia, quest, npc, &mut p, &mut bag).unwrap();
            reload(&mut q);
            xp += details.xp;
            gold += details.gold;
            expected.gain(details.xp);
            assert!(q.deliver_at(Chixia, quest, npc, &mut p, &mut bag).is_err());
            assert_eq!(p, expected);
            assert_eq!(bag.gold, gold);
            assert_eq!(q.stage(quest, p.level), Stage::Done);
        }
        assert_eq!(xp, 128_000);
        assert_eq!(bag.count(Item::LargePill), 22);
        assert_eq!(bag.count(Item::JadePill), 13);
        assert!(q.water_restored());
        assert_eq!(q.current_at(Chixia), None);
        assert_eq!(
            q.tracker_at(Chixia, p.level).unwrap().0,
            "第二章委托已全部完成"
        );
        assert!(q.town_note("胡杨里", "").contains("三尺"));
        assert!(!q.caravan_open() && !q.rescued());
        let settled = q.clone();
        assert!(q.tracker_at(Chixia, 100).unwrap().1.contains("沈驿"));
        assert!(q.chixia_subject(Npc::Clerk).contains("空袋"));
        assert!(q.chixia_talk(Npc::Clerk, 99).contains("Lv.100"));
        let clue = q.chixia_talk(Npc::Clerk, 100);
        assert!(clue.contains("归雁驿") && clue.contains("铜羽"));
        assert_eq!(q, settled, "the introduction never accepts a contract");
        q.kill(Region::Sun, Kind::SunLord);
        assert_eq!(q.refresh_at(Chixia, p.level), None);
        assert_eq!(q, settled);
        q.refresh_at(Qingmo, p.level);
        assert_eq!(q.current_at(Qingmo), Some(Wolves));
    }
}

#[test]
fn the_ledger_rejects_out_of_order_claims_and_a_forged_boss_credit() {
    for bad in [
        r#"{"claimed":["Cart"]}"#,
        r#"{"active":{"Letter":0}}"#,
        r#"{"active":{"WaterMap":1}}"#,
        r#"{"tracked":"Letter"}"#,
        r#"{"chixia_tracked":"Wolves"}"#,
        r#"{"claimed":["Letter","Cart","WaterMap","Oasis","Sluice","Sun"]}"#,
        r#"{"claimed":["Letter","Cart","WaterMap","Oasis","Sluice"],"active":{"Sun":1}}"#,
    ] {
        let q: Quests = serde_json::from_str(bad).unwrap();
        assert!(q.validate().is_err(), "{bad}");
    }
}

#[test]
fn clues_live_at_real_roads_and_residents_and_never_pay_out() {
    let mut q = Quests::default();
    q.refresh_at(Chixia, 50);
    let before = q.clone();
    for r in [Region::Canyon, Region::Dunes, Region::Sun] {
        let mut names = Vec::new();
        for &(n, p) in crate::terrain::stops(r) {
            if let Some((name, text)) = q.discovery(r, p) {
                assert_eq!(name, n);
                assert!(!text.is_empty());
                names.push(name);
            }
        }
        assert!(names.len() >= 3, "{r:?} {names:?}");
    }
    for n in Npc::ALL {
        assert!(!q.chixia_greeting(n).is_empty());
        assert!(!q.chixia_subject(n).is_empty());
        assert!(!q.chixia_talk(n, 50).is_empty());
    }
    assert_eq!(q, before);
}
