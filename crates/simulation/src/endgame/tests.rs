use super::*;
use crate::{
    inventory::{Bag, Item, Stack},
    save::{Profile, Session},
};

#[test]
fn monster_life_triples_both_the_trial_floor_and_authored_hp_once() {
    use crate::wild::Kind;

    let mut mobs = Vec::new();
    for (trial, kind, base, expected) in [
        (Tower, Kind::InkSpirit, 470, 2475),
        (Tower, Kind::Boss, 11_400, 39_600),
        (Sword, Kind::Arbiter, 16_000, 48_000),
    ] {
        let m = arena::spawn(&mut mobs, trial, kind, Vec2::ZERO, base);
        assert_eq!((m.hp, m.max), (expected, expected));
    }
}

#[test]
fn legacy_save_full_bag_claim_repeat_and_restart() {
    let path = std::env::temp_dir().join(format!("swordman-test-m18-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let p = crate::progression::Progress {
        level: 200,
        prestige: 3,
        prestige_xp: 29500,
        ..default()
    };
    let old = serde_json::json!({"version":2,"revision":4,"data":{"name":"知秋","id":1,"inn":1,"progress":p}});
    std::fs::write(path.join("character-1.json"), old.to_string()).unwrap();
    let mut s = Session::open(path.clone());
    s.enter("知秋").unwrap();
    assert!(s.ledger().empty());
    let mut data = s.snapshot();
    data.bag = Bag {
        slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); crate::inventory::CAPACITY],
        ..default()
    };
    assert!(
        rewards::award(&mut data, Ink, 1, 0)
            .unwrap()
            .contains("首通")
    );
    s.write(data).unwrap();
    s.reload();
    let mut data = s.snapshot();
    assert_eq!(data.progress.prestige, 4);
    assert_eq!(data.progress.points(), 239);
    assert_eq!(data.endgame.pending, 4);
    assert_eq!(data.endgame.claim(&mut data.bag), 0);
    data.bag.slots.pop();
    assert_eq!(data.endgame.claim(&mut data.bag), 4);
    assert_eq!(data.endgame.claim(&mut data.bag), 0);
    data.endgame.cycle(true);
    assert_eq!(data.endgame.ornament, None);
    assert!(
        !rewards::award(&mut data, Ink, 1, 0)
            .unwrap()
            .contains("首通")
    );
    assert_eq!(data.bag.count(Item::Sand), 8);
    s.write(data).unwrap();
    s.reload();
    assert_eq!(s.ledger().ornament, None);
    assert_eq!(s.ledger().clears[0], 2);
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn durable_checkpoints_and_unique_titles() {
    let mut data = Profile::default();
    data.progress.level = 200;
    for i in 1..=20 {
        let message = rewards::award(&mut data, Tower, i, 0).unwrap();
        assert_eq!(message.contains("首通"), i % 5 == 0);
        data = serde_json::from_slice(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert_eq!(data.endgame.resume(), 1 + 5 * (i / 5).min(3));
    }
    for i in 0..3 {
        rewards::award(&mut data, Wind, 1, i).unwrap();
    }
    assert!(data.endgame.unlocked(Honor::Wind));
    assert_eq!(data.endgame.ornament, Some(Honor::Summit));
    assert!(
        !rewards::award(&mut data, Tower, 5, 0)
            .unwrap()
            .contains("首通")
    );
    assert_eq!(data.endgame.best_floor, 20);
    assert_eq!(data.endgame.clears[4], 1);
    assert!(data.endgame.valid());
    data.endgame.ornament = Some(Honor::Wind);
    assert!(!data.endgame.valid());
}
