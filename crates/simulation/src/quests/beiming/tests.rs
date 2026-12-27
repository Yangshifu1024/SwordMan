use super::*;
use crate::{
    inventory::{Bag, CAPACITY},
    progression::Progress,
    scene::City::{Chixia, Qingmo},
    wild::Kind,
};

fn reload(book: &mut Quests) {
    book.validate().unwrap();
    let loaded = serde_json::from_slice::<Quests>(&serde_json::to_vec(book).unwrap()).unwrap();
    assert_eq!(&loaded, book);
    loaded.validate().unwrap();
    *book = loaded;
}

fn inspect(book: &mut Quests, region: Region, name: &str) -> &'static str {
    let p = station(region, name).unwrap_or_else(|| panic!("missing {region:?} {name}"));
    let before = book.clone();
    assert!(book.investigation_prompt(Some(region), p).is_some());
    assert_eq!(before, *book, "seeing the hint must not count as reading");
    book.investigate(Some(region), p)
        .unwrap_or_else(|| panic!("no interaction at {name}"))
}

#[test]
fn every_contract_is_replayable_after_early_hunting_in_either_branch_order() {
    use Kind::*;
    use Region::*;
    for swapped in [true, false] {
        let mut book = Quests::default();
        let mut p = Progress {
            level: 150,
            ..Progress::default()
        };
        let mut bag = Bag::default();
        let original = p.clone();
        let mut route = Quest::at(Beiming).to_vec();
        assert_eq!(route.len(), 8);
        if swapped {
            route.swap(1, 2);
        }
        let mut xp = 0;
        let mut money = 0;
        // Running all five routes first must not grant any objective.
        for (r, name) in [
            (Frost, "雪辙坡"),
            (Lake, "冰眼浅滩"),
            (Mine, "旧磅房"),
            (Ridge, "一烽台"),
            (Ridge, "二烽台"),
            (Ridge, "三烽台"),
            (Ridge, "断旗校尉"),
            (Palace, "铜羽廊"),
        ] {
            inspect(&mut book, r, name);
        }
        book.investigate(None, MAIL).unwrap();
        for (r, kind) in [
            (Frost, Lumberjack),
            (Lake, Netter),
            (Mine, ChainChief),
            (Ridge, BannerChief),
            (Palace, BronzeGiant),
            (Palace, Puppeteer),
        ] {
            book.kill(r, kind);
        }
        assert_eq!(book, Quests::default());
        assert_eq!(book.refresh_at(Beiming, 99), None);
        assert_eq!(book.refresh_at(Beiming, 100), Some(EmptyBags));
        for (i, task) in route.into_iter().enumerate() {
            let d = task.details();
            assert_eq!(task.city(), Beiming);
            assert_eq!(book.stage(task, p.level), Stage::Active(0));
            assert!(!book.briefing(task, p.level).is_empty());
            match task {
                EmptyBags => {
                    assert_eq!(book.investigate(None, MAIL + Vec2::X * 4.), None);
                    for _ in 0..3 {
                        book.investigate(None, MAIL).unwrap();
                    }
                }
                SnowTracks => {
                    book.kill(Lake, Lumberjack);
                    assert_eq!(book.stage(task, p.level), Stage::Active(0));
                    for _ in 0..16 {
                        book.kill(Frost, Lumberjack);
                    }
                    assert_eq!(book.stage(task, p.level), Stage::Active(8));
                    inspect(&mut book, Frost, "雪辙坡");
                }
                MirrorSeal => {
                    for _ in 0..3 {
                        inspect(&mut book, Lake, "冰眼浅滩");
                    }
                    assert_eq!(book.stage(task, p.level), Stage::Active(1));
                    for _ in 0..6 {
                        book.kill(Lake, Netter);
                    }
                }
                SwordLedger => {
                    inspect(&mut book, Mine, "旧磅房");
                    reload(&mut book);
                    book.kill(Mine, ChainChief);
                }
                Beacons => {
                    let second = station(Ridge, "二烽台").unwrap();
                    assert!(
                        book.investigation_prompt(Some(Ridge), second)
                            .unwrap()
                            .contains("依次")
                    );
                    for name in ["二烽台", "一烽台", "一烽台", "三烽台", "二烽台"] {
                        inspect(&mut book, Ridge, name);
                    }
                    assert_eq!(book.stage(task, p.level), Stage::Active(2));
                    book.follow(task);
                    reload(&mut book);
                    assert_eq!(book.current_at(Beiming), None);
                    book.refresh_at(Qingmo, 150);
                    book.refresh_at(Chixia, 150);
                    assert_eq!(book.current_at(Beiming), None);
                    book.follow(task);
                    inspect(&mut book, Ridge, "三烽台");
                }
                FalseOrder => {
                    let camp = station(Ridge, "断旗校尉").unwrap();
                    assert!(
                        book.investigation_prompt(Some(Ridge), camp)
                            .unwrap()
                            .contains("先击败")
                    );
                    inspect(&mut book, Ridge, "断旗校尉");
                    assert_eq!(book.stage(task, p.level), Stage::Active(0));
                    book.kill(Ridge, BannerChief);
                    inspect(&mut book, Ridge, "断旗校尉");
                }
                BronzeBells => {
                    for label in ["单羽纹", "双羽纹", "逆羽纹"] {
                        assert!(inspect(&mut book, Palace, "铜羽廊").contains(label));
                    }
                    book.kill(Palace, BronzeGiant);
                }
                NorthernFire => {
                    assert_eq!(book.stage(task, p.level), Stage::Active(0));
                    book.kill(Palace, Puppeteer);
                }
                _ => unreachable!(),
            }
            assert_eq!(book.stage(task, p.level), Stage::Deliver);
            assert_eq!(book.ready_at(Beiming, d.npc), Some(task));
            let mut full = Bag {
                slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
                ..Bag::default()
            };
            let before = (book.clone(), p.clone(), full.clone());
            assert!(
                book.deliver_at(Beiming, task, d.npc, &mut p, &mut full)
                    .is_err()
            );
            assert_eq!(before, (book.clone(), p.clone(), full));
            book.deliver_at(Beiming, task, d.npc, &mut p, &mut bag)
                .unwrap();
            reload(&mut book);
            assert_eq!(book.stage(task, p.level), Stage::Done);
            assert!(
                book.deliver_at(Beiming, task, d.npc, &mut p, &mut bag)
                    .is_err()
            );
            xp += d.xp;
            money += d.gold;
            if i == 1 {
                assert_eq!(book.stage(SwordLedger, p.level), Stage::Locked);
                assert!(book.status(SwordLedger, p.level).contains(if swapped {
                    "何朔"
                } else {
                    "陶九"
                }));
            }
        }
        assert_eq!(
            book.tracker_at(Beiming, p.level).unwrap().0,
            "第三章委托已全部完成"
        );
        let mut expected = original;
        assert_eq!(xp, 221_800);
        expected.gain(xp);
        assert_eq!(p, expected);
        assert_eq!(bag.gold, money);
        let done = book.clone();
        book.kill(Palace, Puppeteer);
        assert_eq!(book, done);
        assert!(!book.caravan_open() && !book.water_restored());
        assert!(book.chixia_subject(Npc::Clerk).contains("青墨镇"));
    }
}

#[test]
fn northern_dialogue_and_thresholds_never_grant_credit() {
    let mut book = Quests::default();
    book.refresh_at(Beiming, 100);
    for npc in Npc::ALL {
        assert!(!book.beiming_greeting(npc).is_empty());
        assert!(!book.beiming_subject(npc).is_empty());
        assert!(!book.beiming_talk(npc, 100).is_empty());
    }
    assert_eq!(book.stage(EmptyBags, 100), Stage::Active(0));
    assert!(
        book.investigation_prompt(None, MAIL + Vec2::X * 4.)
            .is_none()
    );
    for step in 0..3 {
        let hint = book.investigation_prompt(None, MAIL).unwrap();
        assert!(hint.contains(&format!("{step} / 3")));
        assert_eq!(book.stage(EmptyBags, 100), Stage::Active(step));
        book.investigate(None, MAIL).unwrap();
    }
    assert!(
        book.investigation_prompt(None, MAIL)
            .unwrap()
            .contains("已查明")
    );
    let mut p = Progress {
        level: 100,
        ..Progress::default()
    };
    book.deliver_at(Beiming, EmptyBags, Npc::Clerk, &mut p, &mut Bag::default())
        .unwrap();
    assert_eq!(book.stage(SnowTracks, p.level), Stage::Training);
    assert_eq!(book.refresh_at(Beiming, 102), None);
    assert_eq!(book.refresh_at(Beiming, 103), Some(SnowTracks));
    assert_eq!(book.refresh_at(Beiming, 109), None);
    assert_eq!(book.refresh_at(Beiming, 110), Some(MirrorSeal));
    assert_eq!(book.stage(SwordLedger, 120), Stage::Locked);
}
