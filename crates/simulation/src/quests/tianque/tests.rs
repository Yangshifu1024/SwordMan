use super::*;
use crate::{inventory::Bag, progression::Progress, wild::Kind};

#[test]
fn both_orders_reload_and_early_evidence() {
    for reversed in [false, true] {
        let mut q = Quests::default();
        let mut p = Progress {
            level: 200,
            ..Default::default()
        };
        let mut b = Bag::default();
        q.kill(Region::Empyrean, Kind::Arbiter);
        q.kill(Region::Skyway, Kind::CliffSaber);
        let inspect = |q: &mut Quests, r, name| {
            let pos = crate::terrain::stops(r)
                .iter()
                .find(|&&(n, _)| n == name)
                .unwrap()
                .1;
            assert!(q.sky_prompt(Some(r), pos).is_some());
            q.inspect_sky(Some(r), pos).unwrap();
        };
        inspect(&mut q, Region::Skyway, "封山碑");
        inspect(&mut q, Region::Citadel, "九重照壁");
        assert!(!q.archive.contains_key(&Ledgers));
        q.refresh_at(Tianque, 200);
        let mut order = QUESTS.to_vec();
        if reversed {
            order.swap(1, 2);
        }
        let mut total = 0;
        for task in order {
            let d = task.details();
            match task {
                Receipt => {
                    for _ in 0..2 {
                        q.inspect_sky(None, vec2(-14., -4.)).unwrap();
                    }
                }
                LastLetter => {
                    assert_eq!(q.stage(task, 200), Stage::Active(1));
                    for _ in 0..8 {
                        q.kill(Region::Skyway, Kind::CliffSaber);
                    }
                }
                StarDial => {
                    for _ in 0..3 {
                        inspect(&mut q, Region::Stars, "七星盘");
                    }
                    for _ in 0..6 {
                        q.kill(Region::Stars, Kind::StarSand);
                    }
                }
                LostNames => {
                    inspect(&mut q, Region::Tombs, "残碑林");
                    q.kill(Region::Tombs, Kind::TabletSlave);
                }
                Ledgers => {
                    inspect(&mut q, Region::Citadel, "值夜房");
                    inspect(&mut q, Region::Citadel, "九重照壁");
                }
                RedSeal => {
                    inspect(&mut q, Region::Citadel, "朱批案");
                    assert_eq!(q.archived(task), 0);
                    q.kill(Region::Citadel, Kind::Judge);
                    inspect(&mut q, Region::Citadel, "朱批案");
                }
                Covenant => {
                    for _ in 0..3 {
                        inspect(&mut q, Region::Empyrean, "天衡枢");
                    }
                    q.kill(Region::Empyrean, Kind::MirrorBearer);
                }
                SkyGate => {}
                _ => unreachable!(),
            }
            q.validate().unwrap();
            assert_eq!(q.stage(task, 200), Stage::Deliver);
            q.deliver_at(Tianque, task, d.npc, &mut p, &mut b).unwrap();
            total += d.xp;
            q = serde_json::from_slice(&serde_json::to_vec(&q).unwrap()).unwrap();
            q.validate().unwrap();
            let snapshot = (q.clone(), p.clone(), b.clone());
            assert!(q.deliver_at(Tianque, task, d.npc, &mut p, &mut b).is_err());
            assert_eq!(snapshot, (q.clone(), p.clone(), b.clone()));
        }
        assert_eq!(total, 315600);
        assert_eq!(p.points(), 239);
        assert_eq!(u64::from(p.prestige) * p.needed() + p.current_xp(), total);
    }
}

#[test]
fn delivery_through_level_cap_is_atomic_and_preserves_prestige_on_reload() {
    use crate::{
        inventory::{Bag, CAPACITY},
        progression::Progress,
    };
    let mut p = Progress {
        level: 199,
        enhancement: 100,
        ..Default::default()
    };
    p.xp = p.needed() - 1;
    let mut q = Quests::default();
    q.refresh_at(Tianque, p.level);
    for _ in 0..2 {
        q.inspect_sky(None, vec2(-14., -4.)).unwrap();
    }
    let mut b = Bag {
        slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
        ..Default::default()
    };
    let snapshot = (p.clone(), q.clone(), b.clone());
    assert!(
        q.deliver_at(Tianque, Receipt, Npc::Clerk, &mut p, &mut b)
            .is_err()
    );
    assert_eq!((p.clone(), q.clone(), b.clone()), snapshot);
    b.slots.clear();
    q.deliver_at(Tianque, Receipt, Npc::Clerk, &mut p, &mut b)
        .unwrap();
    assert_eq!(
        (p.level, p.points(), p.current_xp()),
        (200, 239, Receipt.details().xp - 1)
    );
    let stats = p.stats();
    p.gain(2 * p.needed() + 1);
    let bytes = serde_json::to_vec(&(q.clone(), p.clone(), b.clone())).unwrap();
    let (mut q2, mut p2, mut b2): (Quests, Progress, Bag) = serde_json::from_slice(&bytes).unwrap();
    p2.validate().unwrap();
    assert_eq!((p2.prestige, p2.current_xp()), (2, Receipt.details().xp));
    assert_eq!(p2.stats(), stats);
    assert!(
        q2.deliver_at(Tianque, Receipt, Npc::Clerk, &mut p2, &mut b2)
            .is_err()
    );
    assert_eq!((p2, q2, b2), (p, q, b));
}
