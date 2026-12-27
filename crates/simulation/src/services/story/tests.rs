use super::*;
use crate::{
    inventory::{CAPACITY, Item, Stack},
    scene::Region,
    services::{Action, Effect},
    wild::Kind,
};
use bevy::prelude::{ButtonInput, KeyCode};

fn submit(d: &mut Dialogue, p: &mut Profile) -> Result<Effect, String> {
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Enter);
    d.input(&keys, p)
}

#[test]
fn a_second_claim_can_be_chosen_without_forcing_the_first() {
    let mut p = Profile::default();
    p.progress.level = 15;
    p.quests.refresh(15);
    for _ in 0..Quest::Wolves.details().target {
        p.quests.kill(Region::Chama, Kind::Wolf);
    }
    p.quests.kill(Region::Chama, Kind::Iron);
    assert!(p.quests.can_rescue());
    p.quests.rescue().unwrap();
    assert!(!p.quests.can_rescue());
    p.quests.refresh(15);
    let mut inn = Dialogue::new(Npc::Inn);
    let menu = inn.menu(&p);
    assert_eq!(menu.len(), 6);
    assert_eq!(menu[0], Action::Claim(Quest::Wolves));
    assert_eq!(menu[1], Action::Claim(Quest::Caravan));
    inn.select(1);
    assert_eq!(submit(&mut inn, &mut p), Ok(Effect::None));
    assert!(matches!(submit(&mut inn, &mut p), Ok(Effect::Save(_))));
    assert_eq!(p.quests.ready(Npc::Inn), Some(Quest::Wolves));
    assert_eq!(p.bag.gold, Quest::Caravan.details().gold);
    for _ in 0..Quest::Reed.details().target {
        p.quests.kill(Region::Reed, Kind::Hook);
    }
    p.quests.collect(Item::Quest, 3);
    p.bag.grant(0, &[Stack::new(Item::Quest, 3)]).unwrap();
    let mut boat = Dialogue::new(Npc::Boatman);
    assert_eq!(
        &boat.menu(&p)[..2],
        &[Action::Claim(Quest::Cargo), Action::Claim(Quest::Reed)]
    );
    assert_eq!(Dialogue::return_ferry().menu(&p), vec![Action::Ferry]);
    boat.select(1);
    assert_eq!(submit(&mut boat, &mut p), Ok(Effect::None));
    assert!(matches!(submit(&mut boat, &mut p), Ok(Effect::Save(_))));
    assert!(p.quests.ferry_open() && !p.quests.caravan_open());
    assert_eq!(p.quests.ready(Npc::Boatman), Some(Quest::Cargo));
    assert_eq!(p.bag.count(Item::Quest), 3);
}

#[test]
fn cargo_sails_only_after_a_successful_final_claim_in_either_order() {
    for west_first in [true, false] {
        let mut p = Profile::default();
        p.progress.level = 30;
        p.quests.kill(Region::Chama, Kind::Iron);
        p.quests.rescue().unwrap();
        p.quests.refresh(30);
        let keeper = Dialogue::new(Npc::Keeper);
        let mut branches = [
            (Quest::Pine, Region::Pine, Kind::Tusk),
            (Quest::Reed, Region::Reed, Kind::Hook),
        ];
        if !west_first {
            branches.reverse();
        }
        for (i, (quest, region, kind)) in branches.into_iter().enumerate() {
            for _ in 0..quest.details().target {
                p.quests.kill(region, kind);
            }
            p.quests
                .deliver(quest, quest.details().npc, &mut p.progress, &mut p.bag)
                .unwrap();
            if i == 0 {
                assert!(
                    keeper
                        .talk(&p)
                        .contains(if west_first { "红绳" } else { "马铃" })
                );
            }
            assert_eq!(p.quests.north_open(), i == 1);
            assert!(!p.quests.caravan_open());
        }
        for (level, place) in [
            (30, "峡口"),
            (35, "西隘"),
            (40, "残碑"),
            (45, "封印台"),
            (50, "妖王"),
        ] {
            assert!(p.quests.briefing(Quest::Gorge, level).contains(place));
        }
        p.quests.kill(Region::Gorge, Kind::Boss);
        assert!(!p.quests.caravan_open());
        p.bag
            .slots
            .resize(CAPACITY, Stack::new(Item::Buckle, Item::Buckle.limit()));
        let mut d = keeper.clone();
        assert_eq!(submit(&mut d, &mut p), Ok(Effect::None));
        let before = p.clone();
        assert!(submit(&mut d, &mut p).is_err());
        assert_eq!(p, before);
        p.bag.slots.pop();
        assert!(matches!(submit(&mut d, &mut p), Ok(Effect::Save(_))));
        let q = serde_json::from_str::<crate::quests::Quests>(
            &serde_json::to_string(&p.quests).unwrap(),
        )
        .unwrap();
        q.validate().unwrap();
        assert!(q.caravan_open() && q.ferry_open());
        assert!(keeper.greeting(&p).contains("货船"));
        assert!(Dialogue::new(Npc::Trader).talk(&p).contains("赤霞城"));
        assert!(q.town_note("归帆埠", "").contains("商船复航"));
        assert_eq!(q.ready(Npc::Keeper), None);
    }
}
