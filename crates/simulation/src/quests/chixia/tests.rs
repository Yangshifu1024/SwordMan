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
        for quest in [Letter, Cart, WaterMap, Oasis, Sluice, Sun] {
            let details = quest.details();
            let npc = details.npc;
            assert_eq!(quest.city(), Chixia);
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
        assert_eq!(xp, 65_000);
        assert_eq!(bag.count(Item::LargePill), 22);
        assert_eq!(bag.count(Item::JadePill), 13);
        assert!(q.water_restored());
        // 交付其余赤霞主支线后再验证整章完结引导。
        for _ in 0..3 {
            q.refresh_at(Chixia, p.level);
            q.note_enhancement(25);
            q.note_court_victory(Chixia, p.level);
            for (pos, y) in [
                (vec2(39.0, -33.0), 0.0),
                (vec2(20.5, 0.0), 0.0),
                (vec2(-42.0, 31.0), 3.55),
                (vec2(-48.0, 41.0), 0.0),
                (vec2(0.0, 57.0), 0.0),
            ] {
                q.inspect_chixia(None, pos, y);
            }
            for r in [Region::Canyon, Region::Dunes, Region::Sun] {
                for &(_, pos) in crate::terrain::stops(r) {
                    q.inspect_chixia(Some(r), pos, crate::terrain::height(r, pos));
                }
            }
            for (r, k, n) in [
                (Region::Canyon, Kind::CliffBlade, 12),
                (Region::Canyon, Kind::CliffChief, 1),
                (Region::Canyon, Kind::RedArmor, 8),
                (Region::Canyon, Kind::RedBlade, 1),
                (Region::Dunes, Kind::Blowgun, 12),
                (Region::Dunes, Kind::SandRam, 14),
                (Region::Dunes, Kind::DuneChief, 1),
                (Region::Dunes, Kind::SandScorpion, 1),
                (Region::Sun, Kind::SunMirror, 10),
                (Region::Sun, Kind::SealKeeper, 1),
                (Region::Sun, Kind::SunLion, 1),
            ] {
                for _ in 0..n {
                    q.kill(r, k);
                }
            }
            for rest in Quest::at(Chixia) {
                let d = rest.details();
                if q.stage(rest, p.level) == Stage::Deliver {
                    q.deliver_at(Chixia, rest, d.npc, &mut p, &mut bag).unwrap();
                }
            }
        }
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
        // 在赤霞强化至 +25 同样满足青墨镇「炉火初淬」(+5)，因此优先提示交付。
        assert_eq!(q.stage(Wolves, p.level), Stage::Active(0));
        assert_eq!(q.current_at(Qingmo), Some(FirstForge));
    }
}

#[test]
fn chixia_counts_and_reward_totals_match_design_doc() {
    let all = Quest::at(Chixia);
    assert_eq!(all.len(), 24);
    let (mut main_n, mut side_n) = (0usize, 0usize);
    let (mut main_xp, mut main_gold) = (0u64, 0u64);
    let (mut side_xp, mut side_gold, mut side_sand) = (0u64, 0u64, 0u32);
    let mut union_mask = 0u32;
    for quest in all {
        let d = quest.details();
        assert_eq!(quest.city(), Chixia);
        let mask = spot_mask(quest);
        assert_eq!(mask.count_ones() as u16, d.inspections, "{quest:?}");
        assert_eq!(union_mask & mask, 0, "overlapping mask on {quest:?}");
        union_mask |= mask;
        if quest.kind().is_main() {
            main_n += 1;
            main_xp += d.xp;
            main_gold += d.gold;
        } else {
            side_n += 1;
            side_xp += d.xp;
            side_gold += d.gold;
            if d.goods.item == Item::Sand {
                side_sand += d.goods.count;
            }
        }
    }
    assert_eq!(union_mask, ALL_SPOTS_MASK);
    assert_eq!((main_n, side_n), (11, 13));
    assert_eq!((main_xp, main_gold), (128_000, 6_800));
    assert_eq!((side_xp, side_gold, side_sand), (88_000, 10_500, 35));
}

#[test]
fn huayang_roof_height_gate_and_archive_carryover() {
    let mut q = Quests::default();
    let mut p = Progress {
        level: 52,
        ..Progress::default()
    };
    let mut bag = Bag::default();
    assert_eq!(q.chixia_prompt(None, vec2(-42.0, 31.0), 0.0), None);
    assert_eq!(q.inspect_chixia(None, vec2(-42.0, 31.0), 0.0), None);
    assert_eq!(
        q.chixia_prompt(None, vec2(-42.0, 31.0), 3.55),
        Some("拾取平顶浸油麻绳")
    );
    assert!(q.inspect_chixia(None, vec2(-42.0, 31.0), 3.55).is_some());
    assert_eq!(q.archive.get(&Quest::PoplarRope), Some(&1));
    reload(&mut q);

    q.refresh_at(Chixia, 50);
    q.deliver_at(Chixia, Quest::Letter, Npc::Clerk, &mut p, &mut bag)
        .unwrap();
    p.level = 52;
    q.refresh_at(Chixia, 52);
    assert_eq!(q.archive.get(&Quest::PoplarRope), None);
    assert_eq!(q.inspected.get(&Quest::PoplarRope), Some(&1));
    assert!(q.inspect_chixia(None, vec2(-48.0, 41.0), 0.0).is_some());
    assert_eq!(q.stage(Quest::PoplarRope, 52), Stage::Deliver);
    q.deliver_at(Chixia, Quest::PoplarRope, Npc::Granny, &mut p, &mut bag)
        .unwrap();
    assert_eq!(q.chixia_mask & spot_mask(Quest::PoplarRope), 0);
    assert!(q.chixia_greeting(Npc::Granny).contains("麻绳"));
    reload(&mut q);
}

#[test]
fn red_forge_sand_trial_and_mastery_track_properly() {
    let mut q = Quests::default();
    let mut p = Progress {
        level: 90,
        ..Progress::default()
    };
    let mut bag = Bag::default();
    q.refresh_at(Chixia, 50);
    q.deliver_at(Chixia, Quest::Letter, Npc::Clerk, &mut p, &mut bag)
        .unwrap();
    q.refresh_at(Chixia, 90);
    // 青墨演武场胜利不应完成赤霞演武委托。
    q.note_court_victory(Qingmo, 90);
    assert_eq!(q.stage(Quest::SandTrial, 90), Stage::Active(0));
    q.note_enhancement(25);
    q.note_court_victory(Chixia, 70);
    assert_eq!(q.stage(Quest::RedForge, 90), Stage::Deliver);
    assert_eq!(q.stage(Quest::SandTrial, 90), Stage::Deliver);
    assert_eq!(q.stage(Quest::SandMastery, 90), Stage::Locked);
    q.deliver_at(Chixia, Quest::RedForge, Npc::Smith, &mut p, &mut bag)
        .unwrap();
    assert_eq!(bag.count(Item::Sand), 4);
    q.deliver_at(Chixia, Quest::SandTrial, Npc::Coach, &mut p, &mut bag)
        .unwrap();
    assert_eq!(q.stage(Quest::SandMastery, 90), Stage::Active(0));
    q.note_court_victory(Chixia, 90);
    assert_eq!(q.stage(Quest::SandMastery, 90), Stage::Deliver);
    q.deliver_at(Chixia, Quest::SandMastery, Npc::Coach, &mut p, &mut bag)
        .unwrap();
    assert_eq!(bag.count(Item::Sand), 10);
    reload(&mut q);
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
