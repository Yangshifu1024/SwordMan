use super::*;
use crate::{character::InnId, inventory::Stack, wild::Kind};
use KeyCode::*;
use quote::forge;

impl Dialogue {
    // Isolated dialogue tests and the campaign supply their own profile store.
    pub fn input(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        staged: &mut Profile,
    ) -> Result<Effect, String> {
        self.dispatch(keys, &staged.clone(), |order| order.apply(staged))
    }
}

fn press(d: &mut Dialogue, p: &mut Profile, key: KeyCode) -> Result<Effect, String> {
    let mut keys = ButtonInput::default();
    keys.press(key);
    d.input(&keys, p)
}

fn key(d: &mut Dialogue, p: &mut Profile, key: KeyCode) {
    assert_eq!(press(d, p, key), Ok(Effect::None));
}

fn save(d: &mut Dialogue, p: &mut Profile) {
    assert!(matches!(press(d, p, Enter), Ok(Effect::Save(_))));
}

#[test]
fn clerk_offers_only_eligible_stops_and_confirms_the_selected_route() {
    use crate::scene::City;
    for city in City::ALL {
        for level in [49, 50, 99, 100, 149, 150] {
            let mut p = Profile {
                city,
                ..Profile::default()
            };
            p.progress.level = level;
            let mut clerk = Dialogue::new(Npc::Clerk);
            let menu = clerk.menu(&p);
            for to in City::ALL {
                let mut rows = menu.iter().enumerate().filter_map(|(i, action)| {
                    matches!(action, Action::CoachRide(r) if r.to == to).then_some(i)
                });
                let eligible = city != to && level >= city.coach_level().max(to.coach_level());
                let index = rows.next();
                assert_eq!(index.is_some(), eligible);
                assert!(rows.next().is_none());
                let Some(i) = index else { continue };
                clerk.select(i);
                key(&mut clerk, &mut p, Enter);
                let Screen::Details(offer) = clerk.screen(&p) else {
                    panic!()
                };
                assert!(offer.title.label.contains(to.name()));
                assert!(offer.quote.rows[0].value.starts_with(city.name()));
                assert!(offer.quote.rows[0].value.ends_with(to.name()));
                let mut staged = p.clone();
                assert_eq!(press(&mut clerk, &mut staged, Enter), Ok(Effect::CoachRide));
                assert_eq!(staged.city, to);
                assert_eq!(staged.safe, to.arrival().to_array());
                assert_eq!(staged.inn, p.inn);
                assert_eq!(staged.bag.gold, p.bag.gold);
            }
        }
    }
}

#[test]
fn northern_services_only_mark_local_gates_and_do_not_sell_ferry_tickets() {
    let mut p = Profile {
        city: crate::scene::City::Beiming,
        ..Profile::default()
    };
    p.progress.level = 100;
    let clerk = Dialogue::new(Npc::Clerk).menu(&p);
    for gate in p.city.scene().gates() {
        assert!(clerk.contains(&Action::Mark(gate)));
    }
    assert!(
        !Dialogue::new(Npc::Ink)
            .menu(&p)
            .contains(&Action::Mark(Region::Pine))
    );
    assert!(
        !Dialogue::new(Npc::Boatman)
            .menu(&p)
            .contains(&Action::Ferry)
    );
}

#[test]
fn invalidated_trip_is_never_retargeted_to_another_city_or_actor() {
    use crate::{character::CharacterId, scene::City};
    for change in 0..4 {
        let mut p = Profile::default();
        p.progress.level = 100;
        let mut clerk = Dialogue::new(Npc::Clerk);
        key(&mut clerk, &mut p, Enter);
        assert!(matches!(clerk.detail, Some(Action::CoachRide(_))));
        match change {
            0 => p.progress.level = 49,
            1 => p.city = City::Chixia,
            2 => p.id = CharacterId(2),
            _ => p.region = Some(Region::Chama),
        }
        let before = p.clone();
        assert!(press(&mut clerk, &mut p, Enter).is_err());
        assert_eq!(p, before);
        assert!(clerk.detail.is_none());
    }
}

#[test]
fn all_ten_services_have_bounded_menus_and_reusable_clues() {
    let mut p = Profile {
        name: "沈听澜".into(),
        ..Profile::default()
    };
    let before = p.clone();
    for npc in Npc::ALL {
        let mut d = Dialogue::new(npc);
        assert!(d.body(&p).contains(&p.name));
        assert!(d.body(&p).contains(npc.name()));
        assert!(d.body(&p).lines().count() <= 13);
        key(&mut d, &mut p, ArrowUp);
        for _ in 0..2 {
            key(&mut d, &mut p, Enter);
            assert!(d.body(&p).lines().count() <= 13);
            assert_eq!(d.detail, Some(Action::Talk));
            key(&mut d, &mut p, Escape);
        }
        assert_eq!(press(&mut d, &mut p, Escape), Ok(Effect::Close));
    }
    let mut clerk = Dialogue::new(Npc::Clerk);
    assert!(clerk.body(&p).contains("差 11 级"));
    assert_eq!(
        press(&mut clerk, &mut p, Enter),
        Ok(Effect::Mark(Region::Chama))
    );
    let mut coach = Dialogue::new(Npc::Coach);
    assert_eq!(press(&mut coach, &mut p, Enter), Ok(Effect::Skills));
    assert_eq!(p, before);
}

#[test]
fn quest_is_first_and_canceling_or_confirming_keeps_the_inn_open() {
    let mut p = Profile {
        inn: InnId(2),
        life: 1,
        ..Profile::default()
    };
    p.bag.medicine_cd = 77;
    p.quests.refresh(1);
    for _ in 0..10 {
        p.quests.kill(Region::Chama, Kind::Wolf);
    }
    let mut d = Dialogue::new(Npc::Inn);
    key(&mut d, &mut p, Enter);
    assert!(d.body(&p).contains("古道狼患"));
    key(&mut d, &mut p, Escape);
    assert_eq!(p.bag.gold, 0);
    key(&mut d, &mut p, Enter);
    save(&mut d, &mut p);
    assert_eq!(p.bag.gold, 80);
    assert!(!d.body(&p).contains("交付委托"));
    key(&mut d, &mut p, Enter);
    assert!(d.body(&p).contains("测试客栈"));
    save(&mut d, &mut p);
    assert_eq!(p.inn, InnId::RAIN);
    key(&mut d, &mut p, Enter);
    assert!(press(&mut d, &mut p, Enter).is_err());
    key(&mut d, &mut p, Escape);
    key(&mut d, &mut p, ArrowDown);
    key(&mut d, &mut p, Enter);
    save(&mut d, &mut p);
    assert_eq!(p.life, p.progress.stats().max_life);
    assert_eq!((p.bag.medicine_cd, p.bag.gold), (77, 80));
    p.life = 0;
    key(&mut d, &mut p, Enter);
    assert!(press(&mut d, &mut p, Enter).is_err());
    assert_eq!(p.life, 0);
}

#[test]
fn bundle_capacity_and_changed_quote_require_a_new_confirmation() {
    let mut p = Profile::default();
    p.bag.gold = 440;
    p.bag.slots = vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY - 1];
    let mut d = Dialogue::new(Npc::Trader);
    key(&mut d, &mut p, ArrowDown);
    key(&mut d, &mut p, ArrowDown);
    key(&mut d, &mut p, Enter);
    assert!(d.body(&p).contains("远行药包"));
    let before = p.clone();
    assert!(press(&mut d, &mut p, Enter).is_err());
    assert_eq!(p, before);
    p.bag.slots.pop();
    assert!(press(&mut d, &mut p, Enter).unwrap_err().contains("报价"));
    assert_eq!(p.bag.gold, 440);
    save(&mut d, &mut p);
    key(&mut d, &mut p, Enter);
    assert_eq!(p.bag.gold, 220);
    assert_eq!(
        (p.bag.count(Item::Jinchuang), p.bag.count(Item::SmallPill)),
        (10, 5)
    );
}

#[test]
fn healer_previews_overflow_and_quick_selection_does_not_consume_the_order() {
    let mut p = Profile::default();
    p.life = p.progress.stats().max_life - 7;
    p.bag.gold = 308;
    let mut d = Dialogue::new(Npc::Herbalist);
    key(&mut d, &mut p, ArrowDown);
    key(&mut d, &mut p, Enter);
    assert!(d.body(&p).contains("溢出 193"));
    assert!(matches!(press(&mut d, &mut p, KeyQ), Ok(Effect::Save(_))));
    assert_eq!(p.bag.quick, Item::SmallPill);
    assert_eq!(p.bag.gold, 308);
    key(&mut d, &mut p, ArrowRight);
    assert!(d.body(&p).contains("总额 280"));
    key(&mut d, &mut p, ArrowRight);
    assert!(d.body(&p).contains("最大 11"));
    save(&mut d, &mut p);
    assert_eq!((p.bag.gold, p.bag.count(Item::SmallPill)), (0, 11));
}

#[test]
fn pointer_orders_use_the_selected_quote_and_still_require_confirmation() {
    let mut p = Profile::default();
    p.bag.gold = 308;
    let mut d = Dialogue::new(Npc::Herbalist);
    d.select(1);
    key(&mut d, &mut p, Enter);
    for (index, quantity) in [(2, 11), (1, 10), (0, 1), (1, 10)] {
        d.select(index);
        key(&mut d, &mut p, ArrowRight);
        assert_eq!(d.quote.quantity, quantity);
        assert_eq!(p.bag.gold, 308);
    }
    save(&mut d, &mut p);
    assert_eq!((p.bag.gold, p.bag.count(Item::SmallPill)), (28, 10));
}

#[test]
fn pointer_sales_only_toggle_the_clicked_unlocked_row() {
    let mut p = Profile::default();
    p.bag
        .grant(0, &Item::JUNK.map(|i| Stack::new(i, 1)))
        .unwrap();
    p.bag.locked.insert(Item::Buckle);
    let mut d = Dialogue::new(Npc::Trader);
    d.select(0);
    key(&mut d, &mut p, Enter);
    for index in [1, 2] {
        d.select(index);
        key(&mut d, &mut p, ArrowRight);
        assert_eq!(p.bag.gold, 0);
    }
    save(&mut d, &mut p);
    assert_eq!(Item::JUNK.map(|i| p.bag.count(i)), [0, 1, 1]);
}

#[test]
fn rebinding_medicine_keeps_both_purchase_and_selection_available() {
    let mut p = Profile::default();
    p.bag.gold = 28;
    let mut d = Dialogue::new(Npc::Herbalist);
    let mut settings = Settings::default();
    settings.extra[0] = Enter;
    d.sync_keys(&settings);
    key(&mut d, &mut p, ArrowDown);
    key(&mut d, &mut p, Enter);
    assert!(d.body(&p).contains("Shift + Enter"));
    key(&mut d, &mut p, KeyQ);
    assert_eq!(p.bag.quick, Item::Jinchuang);
    let mut keys = ButtonInput::default();
    keys.press(ShiftLeft);
    keys.press(Enter);
    assert!(matches!(d.input(&keys, &mut p), Ok(Effect::Save(_))));
    assert_eq!(p.bag.quick, Item::SmallPill);
    assert_eq!(p.bag.gold, 28);
    save(&mut d, &mut p);
    assert_eq!((p.bag.gold, p.bag.count(Item::SmallPill)), (0, 1));
}

#[test]
fn junk_rows_respect_locks_and_the_selected_subtotal() {
    let mut p = Profile::default();
    p.bag
        .grant(
            0,
            &[
                Stack::new(Item::Fang, 2),
                Stack::new(Item::Arrow, 3),
                Stack::new(Item::Buckle, 4),
                Stack::new(Item::Sand, 1),
            ],
        )
        .unwrap();
    p.bag.locked.insert(Item::Buckle);
    let mut d = Dialogue::new(Npc::Trader);
    key(&mut d, &mut p, Enter);
    key(&mut d, &mut p, ArrowRight);
    key(&mut d, &mut p, ArrowUp);
    key(&mut d, &mut p, ArrowRight);
    assert!(d.body(&p).contains("共得 9 金"));
    save(&mut d, &mut p);
    assert_eq!(p.bag.gold, 9);
    assert_eq!(Item::JUNK.map(|i| p.bag.count(i)), [2, 0, 4]);
    assert_eq!(p.bag.count(Item::Sand), 1);
}

#[test]
fn trainer_and_forge_charge_for_exactly_one_confirmed_step() {
    let mut p = Profile::default();
    p.progress.level = 2;
    p.progress.train(4).unwrap();
    p.life = p.progress.stats().max_life;
    p.bag.gold = 4;
    let mut d = Dialogue::new(Npc::Coach);
    key(&mut d, &mut p, ArrowDown);
    key(&mut d, &mut p, Enter);
    let before = p.clone();
    assert!(press(&mut d, &mut p, Enter).is_err());
    assert_eq!(p, before);
    p.bag.gold = 25;
    save(&mut d, &mut p);
    assert_eq!(p.life, p.progress.stats().max_life);
    assert_eq!((p.bag.gold, p.progress.spent()), (20, 0));
    assert!(press(&mut d, &mut p, Enter).is_err());
    let mut d = Dialogue::new(Npc::Smith);
    key(&mut d, &mut p, ArrowDown);
    key(&mut d, &mut p, Enter);
    assert!(d.body(&p).contains("累计需 300 金"));
    key(&mut d, &mut p, Enter);
    key(&mut d, &mut p, ArrowUp);
    key(&mut d, &mut p, Enter);
    assert!(press(&mut d, &mut p, Enter).is_err());
    assert_eq!((p.bag.gold, p.progress.enhancement), (20, 0));
    key(&mut d, &mut p, Escape);
    p.bag.grant(0, &[Stack::new(Item::Sand, 1)]).unwrap();
    key(&mut d, &mut p, Enter);
    save(&mut d, &mut p);
    assert_eq!((p.bag.gold, p.progress.enhancement), (0, 1));
    assert_eq!(p.bag.count(Item::Sand), 0);
    p.progress.enhancement = 99;
    assert!(
        forge(&p, true)
            .rows
            .iter()
            .any(|r| r.value.contains("太玄神光"))
    );
    p.progress.enhancement = 100;
    assert!(forge(&p, true).note.contains("已达 +100"));
}

#[test]
fn driver_and_both_ferry_directions_obey_story_and_charge_only_on_staged_copy() {
    let mut p = Profile::default();
    p.progress.level = 15;
    p.quests.refresh(p.progress.level);
    p.bag.gold = 12;
    let mut d = Dialogue::new(Npc::Driver);
    key(&mut d, &mut p, Enter);
    assert!(press(&mut d, &mut p, Enter).is_err());
    p.quests.kill(Region::Chama, Kind::Iron);
    save(&mut d, &mut p);
    assert!(p.quests.rescued());
    key(&mut d, &mut p, Enter);
    assert_eq!(press(&mut d, &mut p, Enter), Ok(Effect::SouthGate));
    assert_eq!(p.bag.gold, 12);
    let mut d = Dialogue::new(Npc::Boatman);
    key(&mut d, &mut p, Enter);
    assert!(press(&mut d, &mut p, Enter).is_err());
    assert_eq!(p.bag.gold, 12);
    for _ in 0..8 {
        p.quests.kill(Region::Reed, Kind::Beast);
        p.quests.kill(Region::Pine, Kind::Beast);
    }
    let mut d = Dialogue::new(Npc::Boatman);
    key(&mut d, &mut p, Enter);
    save(&mut d, &mut p);
    let mut ink = Dialogue::new(Npc::Ink);
    assert!(!ink.body(&p).contains("松烟山水印"));
    key(&mut ink, &mut p, Enter);
    save(&mut ink, &mut p);
    assert!(ink.body(&p).contains("松烟山水印"));
    assert!(p.quests.north_open());

    p.bag.gold = 24;
    for mut ferry in [Dialogue::new(Npc::Boatman), Dialogue::return_ferry()] {
        let mut staged = p.clone();
        key(&mut ferry, &mut staged, Enter);
        assert_eq!(press(&mut ferry, &mut staged, Enter), Ok(Effect::Ferry));
        assert_eq!(p.bag.gold, staged.bag.gold + FARE);
        assert_eq!(staged.inn, p.inn);
        p = staged;
    }
    assert_eq!(p.bag.gold, 0);
    let mut d = Dialogue::return_ferry();
    key(&mut d, &mut p, Enter);
    assert!(press(&mut d, &mut p, Enter).is_err());
}

#[test]
fn numpad_enter_confirms_shop_purchases() {
    let mut p = Profile::default();
    p.bag.gold = 200;
    let mut d = Dialogue::new(Npc::Herbalist);
    let idx = d
        .menu(&p)
        .iter()
        .position(|a| matches!(a, Action::Buy(_)))
        .expect("herbalist sells medicine");
    d.select(idx);
    key(&mut d, &mut p, NumpadEnter);
    assert!(matches!(
        press(&mut d, &mut p, NumpadEnter),
        Ok(Effect::Save(_))
    ));
    assert!(p.bag.gold < 200);
}

#[test]
fn supply_quantities_are_opt_in_and_requoted_in_every_city() {
    for city in crate::scene::City::ALL {
        let mut p = Profile {
            city,
            ..Profile::default()
        };
        p.bag
            .grant(
                0,
                &[
                    Stack::new(Item::Fang, 1),
                    Stack::new(Item::Jinchuang, 2),
                    Stack::new(Item::SmallPill, 3),
                    Stack::new(Item::Sand, 4),
                ],
            )
            .unwrap();
        p.bag.locked.insert(Item::SmallPill);
        let mut d = Dialogue::new(Npc::Trader);
        key(&mut d, &mut p, Enter);
        save(&mut d, &mut p);
        assert_eq!(p.bag.gold, 2);
        let index = d
            .menu(&p)
            .iter()
            .position(|a| *a == Action::Sell(Sale::Supplies))
            .unwrap();
        d.select(index);
        key(&mut d, &mut p, Enter);
        let before = p.clone();
        assert!(press(&mut d, &mut p, Enter).is_err());
        assert_eq!(p, before);
        assert!(d.body(&p).contains("共得 0 金"));
        d.select(Item::MEDICINES.len());
        key(&mut d, &mut p, End);
        assert!(d.body(&p).contains("共得 40 金"));
        for i in [1, 2] {
            d.select(i);
            key(&mut d, &mut p, ArrowRight);
        }
        assert!(d.body(&p).contains("共得 44 金"));
        p.bag.grant(0, &[Stack::new(Item::Sand, 1)]).unwrap();
        assert!(press(&mut d, &mut p, Enter).unwrap_err().contains("报价"));
        assert_eq!(p.bag.gold, 2);
        assert!(d.body(&p).contains("预计余额 46 金"));
        save(&mut d, &mut p);
        assert_eq!(p.bag.gold, 46);
        assert_eq!(p.bag.count(Item::SmallPill), 3);
        assert_eq!(p.bag.count(Item::Jinchuang), 1);
        assert_eq!(p.bag.count(Item::Sand), 1);
    }
}

#[test]
fn cargo_offer_uses_quest_progress_and_only_clears_it_when_confirmed() {
    let mut p = Profile::default();
    p.progress.level = 5;
    p.quests.refresh(5);
    p.quests.collect(Item::Quest, 3);
    assert!(p.bag.slots.is_empty());
    let mut d = Dialogue::new(Npc::Boatman);
    key(&mut d, &mut p, Enter);
    assert!(d.body(&p).contains("商队货签 × 3"));
    key(&mut d, &mut p, Escape);
    assert_eq!(p.quests.ready(Npc::Boatman), Some(Quest::Cargo));
    key(&mut d, &mut p, Enter);
    save(&mut d, &mut p);
    assert_eq!(p.bag.count(Item::Quest), 0);
    assert_eq!(p.bag.gold, 60);
    assert_eq!(p.bag.count(Item::Jinchuang), 3);
}

#[test]
fn supply_input_clamps_replaces_and_cancels_without_mutating_stock() {
    let mut p = Profile::default();
    p.bag.grant(0, &[Stack::new(Item::Sand, 1253)]).unwrap();
    let before = p.clone();
    let mut d = Dialogue::new(Npc::Trader);
    d.select(3);
    for k in [Enter, Digit1, Numpad2, Digit3, Backspace, Digit5] {
        key(&mut d, &mut p, k);
    }
    assert_eq!(d.supply_order(), [Stack::new(Item::Sand, 125)]);
    let mut keys = ButtonInput::default();
    keys.press(ShiftLeft);
    keys.press(ArrowLeft);
    d.input(&keys, &mut p).unwrap();
    assert_eq!(d.supply_order()[0].count, 115);
    key(&mut d, &mut p, Digit9);
    assert_eq!(d.supply_order()[0].count, 9);
    for _ in 0..3 {
        key(&mut d, &mut p, Digit9);
    }
    assert_eq!(d.supply_order()[0].count, 1253);
    for k in [Escape, Enter] {
        key(&mut d, &mut p, k);
    }
    assert_eq!(p, before);
    assert!(d.supply_order().is_empty());
    key(&mut d, &mut p, End);
    p.bag.spend(0, &[Stack::new(Item::Sand, 1000)]).unwrap();
    assert!(press(&mut d, &mut p, Enter).unwrap_err().contains("报价"));
    assert_eq!(d.supply_order()[0].count, 253);
    p.bag.locked.insert(Item::Sand);
    assert!(press(&mut d, &mut p, Enter).unwrap_err().contains("报价"));
    assert!(d.supply_order().is_empty());
    assert!(press(&mut d, &mut p, Enter).is_err());
    assert_eq!(p.bag.gold, 0);
    assert_eq!(p.bag.count(Item::Sand), 253);
}
