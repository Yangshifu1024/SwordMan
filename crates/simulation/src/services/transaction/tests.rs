//! Authoritative service calls without a renderer, a dialogue or a key event.
use super::*;
use crate::{
    character::{InnId, WeaponId},
    inventory::{CAPACITY, Stack},
    quests::Stage,
    wild::Kind,
};
use std::path::Path;

fn scenario(label: &str, run: impl FnOnce(&mut Customer, &mut Session, &mut Arenas, &Path)) {
    let folder =
        std::env::temp_dir().join(format!("swordman-order-{label}-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let mut session = Session::open(folder.clone());
    session.enter("听澜").unwrap();
    let mut customer = Customer {
        character: &mut Character::swordsman(CharacterId(1), "听澜", WeaponId(1)),
        hero: &mut Hero::in_town(Npc::Herbalist.position()),
        visit: &mut Visit::start(),
        progress: &mut Progress::default(),
        bag: &mut Bag::default(),
        quests: &mut Quests::default(),
    };
    run(&mut customer, &mut session, &mut Arenas::default(), &folder);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn exact_order_is_atomic_and_bound_to_customer_merchant_and_save_revision() {
    scenario("exact", |c, s, arenas, folder| {
        let price = Product::SmallPill.price();
        c.bag.gold = price * 5 - 1;
        let order = c.prepare(Some(s), Order::Buy(Product::SmallPill, 5));
        let revision = s.revision();
        assert_eq!(c.execute(Some(s), arenas, &order).unwrap_err(), "金币不足");
        c.bag.gold += 1;
        let before = c.bag.clone();
        c.hero.relocate(Hero::in_town(Npc::Trader.position()));
        assert!(c.execute(Some(s), arenas, &order).is_err());
        c.hero.relocate(Hero::in_town(Npc::Herbalist.position()));
        c.hero.grounded = false;
        assert!(c.execute(Some(s), arenas, &order).is_err());
        c.hero.grounded = true;
        c.character.id = CharacterId(2);
        assert!(c.execute(Some(s), arenas, &order).is_err());
        c.character.id = CharacterId(1);
        c.visit.scene = Scene::Field(Region::Chama);
        assert!(c.execute(Some(s), arenas, &order).is_err());
        c.visit.scene = Scene::Town;
        assert_eq!(*c.bag, before);
        assert_eq!(s.revision(), revision);
        c.execute(Some(s), arenas, &order).unwrap();
        assert_eq!((c.bag.gold, c.bag.count(Item::SmallPill)), (0, 5));
        assert_eq!(s.revision(), revision + 1);
        assert_eq!(Session::open(folder.into()).snapshot().bag, *c.bag);
    });
}

#[test]
fn restock_obeys_cap_wallet_and_stack_space_without_selling_or_replaying() {
    scenario("limits", |c, s, arenas, folder| {
        let price = Product::Jinchuang.price();
        c.bag.gold = price * 7;
        c.bag.quick = Item::Jinchuang;
        c.bag.medicine_cd = 90;
        assert!(c.restock(s, Item::JadePill, 2).is_err());
        assert!(c.restock(s, Item::Jinchuang, 0).is_err());
        let first = c.restock(s, Item::Jinchuang, 3).unwrap();
        assert_eq!(first.order, Order::Buy(Product::Jinchuang, 3));
        c.execute(Some(s), arenas, &first).unwrap();
        // Funding and capacity still suffice for a duplicate charge.
        assert!(c.execute(Some(s), arenas, &first).is_err());
        *s = Session::open(folder.into());
        assert!(c.execute(Some(s), arenas, &first).is_err());
        assert_eq!((c.bag.gold, c.bag.count(Item::Jinchuang)), (4 * price, 3));
        let second = c.restock(s, Item::Jinchuang, 30).unwrap();
        c.execute(Some(s), arenas, &second).unwrap();
        assert_eq!((c.bag.gold, c.bag.count(Item::Jinchuang)), (0, 7));
        assert_eq!(c.restock(s, Item::Jinchuang, 5).unwrap_err(), "金币不足");

        c.bag.gold = 4 * price;
        c.bag.slots = vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY - 1];
        c.bag.slots.push(Stack::new(Item::Jinchuang, 98));
        let exact = c.prepare(Some(s), Order::Buy(Product::Jinchuang, 2));
        assert_eq!(c.execute(Some(s), arenas, &exact).unwrap_err(), "行囊已满");
        let third = c.restock(s, Item::Jinchuang, 3).unwrap();
        c.execute(Some(s), arenas, &third).unwrap();
        assert_eq!((c.bag.gold, c.bag.count(Item::Jinchuang)), (3 * price, 99));
        assert_eq!(c.bag.medicine_cd, 90);
        assert_eq!(c.bag.slots.len(), CAPACITY);
        assert_eq!(c.restock(s, Item::Jinchuang, 2).unwrap_err(), "行囊已满");
    });
}

#[test]
fn competing_write_keeps_merchant_purchase_unpublished_across_retries() {
    scenario("conflict", |c, s, arenas, folder| {
        c.bag.gold = 1_000;
        let order = c.restock(s, Item::LargePill, 5).unwrap();
        let before = c.snapshot(Some(s));
        let mut concurrent = Session::open(folder.into());
        concurrent.enter("归舟").unwrap();
        for _ in 0..2 {
            assert!(c.execute(Some(s), arenas, &order).is_err());
            assert_eq!(c.snapshot(Some(s)), before);
            assert_eq!(
                Session::open(folder.into()).snapshot(),
                concurrent.snapshot()
            );
        }
        *s = concurrent;
        assert!(c.execute(Some(s), arenas, &order).is_err());
    });
}

#[test]
fn claims_and_training_use_the_same_durable_transaction_as_town_services() {
    scenario("services", |c, s, arenas, folder| {
        c.quests.refresh(1);
        for _ in 0..10 {
            c.quests.kill(Region::Chama, Kind::Wolf);
        }
        let task = c.prepare(Some(s), Order::Claim(Quest::Wolves));
        assert!(c.execute(Some(s), arenas, &task).is_err());
        c.hero.relocate(Hero::in_town(Npc::Inn.position()));
        c.execute(Some(s), arenas, &task).unwrap();
        assert_eq!(c.quests.stage(Quest::Wolves, c.progress.level), Stage::Done);
        let duplicate = c.prepare(Some(s), Order::Claim(Quest::Wolves));
        assert!(c.execute(Some(s), arenas, &duplicate).is_err());
        c.character.inn = InnId(2);
        let bind = c.prepare(Some(s), Order::Bind);
        c.execute(Some(s), arenas, &bind).unwrap();
        assert_eq!(c.character.inn, InnId::RAIN);
        let training = c.prepare(Some(s), Order::Train(6));
        c.execute(Some(s), arenas, &training).unwrap();
        assert_eq!(c.progress.qigong[6], 1);
        c.hero.relocate(Hero::in_town(Npc::Coach.position()));
        let reset = c.prepare(Some(s), Order::Respec);
        let fee = c.progress.respec_cost();
        c.execute(Some(s), arenas, &reset).unwrap();
        assert_eq!(c.progress.spent(), 0);
        c.hero.relocate(Hero::in_town(Npc::Smith.position()));
        let (gold, sand) = c.progress.enhance_cost().unwrap();
        c.bag.grant(0, &[Stack::new(Item::Sand, sand)]).unwrap();
        let forge = c.prepare(Some(s), Order::Enhance);
        c.execute(Some(s), arenas, &forge).unwrap();
        assert_eq!(c.progress.enhancement, 1);
        assert_eq!(c.bag.gold, Quest::Wolves.details().gold - fee - gold);
        assert_eq!(Session::open(folder.into()).snapshot(), c.snapshot(Some(s)));
    });
}

#[test]
fn lv50_rides_without_quest_clues_keep_the_inn_and_save_only_after_commit() {
    scenario("coach", |c, s, arenas, folder| {
        c.hero.reset_to(Hero::in_town(Npc::Clerk.position()));
        c.progress.level = 50;
        let before = s.revision();
        let local = c.prepare(Some(s), Order::CoachRide(City::Qingmo));
        assert!(c.execute(Some(s), arenas, &local).is_err());
        let order = c.prepare(Some(s), Order::CoachRide(City::Chixia));
        c.hero.relocate(Hero::in_town(Npc::Trader.position()));
        assert!(c.execute(Some(s), arenas, &order).is_err());
        c.hero.relocate(Hero::in_town(Npc::Clerk.position()));
        c.progress.level = 49;
        assert!(c.execute(Some(s), arenas, &order).is_err());
        assert_eq!(s.revision(), before);
        assert_eq!(c.visit.scene, Scene::Town);
        c.progress.level = 50;
        let order = c.prepare(Some(s), Order::CoachRide(City::Chixia));
        assert_eq!(c.execute(Some(s), arenas, &order), Ok(Effect::CoachRide));
        assert!(c.execute(Some(s), arenas, &order).is_err());
        assert_eq!(c.visit.scene, Scene::Chixia);
        assert_eq!(c.character.inn, InnId::RAIN);
        let saved = Session::open(folder.to_owned()).snapshot();
        assert_eq!(saved.city, City::Chixia);
        assert_eq!(saved.safe, crate::town::chixia::ARRIVAL.to_array());
        assert_eq!(saved.inn, InnId::RAIN);
        assert!(
            c.visit
                .position(c.hero)
                .distance(crate::town::chixia::ARRIVAL)
                < 0.001
        );
        c.hero
            .reset_to(Hero::in_city(Scene::Chixia, Npc::Inn.position()));
        let register = c.prepare(Some(s), Order::Bind);
        assert!(matches!(
            c.execute(Some(s), arenas, &register),
            Ok(Effect::Save(_))
        ));
        assert_eq!(c.character.inn, InnId::SUN);
        c.hero
            .reset_to(Hero::in_city(Scene::Chixia, Npc::Clerk.position()));
        let back = c.prepare(Some(s), Order::CoachRide(City::Qingmo));
        assert_eq!(c.execute(Some(s), arenas, &back), Ok(Effect::CoachRide));
        assert_eq!(c.visit.scene, Scene::Town);
        assert_eq!(c.character.inn, InnId::SUN);
        assert_eq!(
            Session::open(folder.to_owned()).snapshot().city,
            City::Qingmo
        );
        let mut conflict = Session::open(folder.to_owned());
        let mut data = conflict.snapshot();
        data.bag.gold += 1;
        conflict.write(data).unwrap();
        let fail = c.prepare(Some(s), Order::CoachRide(City::Chixia));
        assert!(c.execute(Some(s), arenas, &fail).is_err());
        assert_eq!(c.visit.scene, Scene::Town);
        assert_eq!(c.character.inn, InnId::SUN);
        assert_eq!(
            Session::open(folder.to_owned()).snapshot().city,
            City::Qingmo
        );
        c.hero.reset_to(Hero::in_town(crate::town::SPAWN));
        crate::recall::command(
            c.hero,
            c.visit,
            c.character.inn,
            &crate::input::Actions {
                travel: Some(crate::input::Travel::ReturnToInn),
                ..Default::default()
            },
            arenas.get(c.visit.scene),
        );
        for _ in 0..crate::recall::TICKS {
            crate::recall::finish(c.hero, c.visit, c.character.inn);
        }
        assert_eq!(c.visit.scene, Scene::Chixia);
        assert!(c.visit.position(c.hero).distance(crate::town::SPAWN) < 0.001);
    });
}

#[test]
fn jade_pills_start_in_chixia_and_share_quick_use_and_resupply() {
    use crate::services::{Action, Dialogue};
    use bevy::prelude::{ButtonInput, KeyCode};

    scenario("jade", |c, s, arenas, folder| {
        let product = Product::JadePill;
        let price = product.price();
        let mut dialogue = Dialogue::new(Npc::Herbalist);
        c.progress.level = 80;
        c.bag.gold = 7 * price;
        assert!(
            !dialogue
                .menu(&c.snapshot(Some(s)))
                .contains(&Action::Buy(product))
        );
        let before = s.revision();
        for order in [Order::Buy(product, 1), Order::Quick(product)] {
            let ticket = c.prepare(Some(s), order);
            assert!(c.execute(Some(s), arenas, &ticket).is_err());
        }
        assert_eq!(s.revision(), before);

        c.visit.scene = Scene::Chixia;
        c.hero
            .reset_to(Hero::in_city(Scene::Chixia, Npc::Herbalist.position()));
        let menu = dialogue.menu(&c.snapshot(Some(s)));
        dialogue.select(
            menu.iter()
                .position(|v| *v == Action::Buy(product))
                .unwrap(),
        );
        for key in [KeyCode::Enter, KeyCode::KeyQ, KeyCode::Enter] {
            let mut keys = ButtonInput::default();
            keys.press(key);
            dialogue
                .dispatch(&keys, &c.snapshot(Some(s)), |order| {
                    let ticket = c.prepare(Some(s), order);
                    c.execute(Some(s), arenas, &ticket)
                })
                .unwrap();
        }
        assert_eq!(c.bag.quick, Item::JadePill);
        assert_eq!((c.bag.gold, c.bag.count(c.bag.quick)), (6 * price, 1));

        for count in [5, 1] {
            let ticket = c.restock(s, c.bag.quick, 5).unwrap();
            assert_eq!(ticket.order, Order::Buy(product, count));
            c.execute(Some(s), arenas, &ticket).unwrap();
            assert!(c.execute(Some(s), arenas, &ticket).is_err());
        }
        assert_eq!((c.bag.gold, c.bag.count(c.bag.quick)), (0, 7));
        assert_eq!(c.restock(s, c.bag.quick, 5).unwrap_err(), "金币不足");
        assert_eq!(Session::open(folder.into()).snapshot().bag, *c.bag);

        c.bag.auto = 40;
        let mut life = 100;
        assert_eq!(c.bag.tick_medicine(false, &mut life, 3000, 1.), 2500);
        assert_eq!(c.bag.tick_medicine(true, &mut life, 3000, 1.), 0);
        assert_eq!((life, c.bag.count(c.bag.quick)), (2600, 6));
    });
}

#[test]
fn first_visit_to_beiming_permits_manual_and_pilot_orders_at_the_same_price() {
    scenario("snow", |c, s, arenas, folder| {
        let product = Product::RevivePill;
        let price = product.price();
        c.hero.reset_to(Hero::in_town(Npc::Clerk.position()));
        c.progress.level = 99;
        let denied = c.prepare(Some(s), Order::CoachRide(City::Beiming));
        assert!(c.execute(Some(s), arenas, &denied).is_err());
        c.progress.level = 100;
        c.bag.quick = Item::JadePill;
        c.bag.gold = price * 6;
        let ride = c.prepare(Some(s), Order::CoachRide(City::Beiming));
        assert_eq!(c.execute(Some(s), arenas, &ride), Ok(Effect::CoachRide));
        let arrived = Session::open(folder.to_owned()).snapshot();
        assert_eq!(arrived.city, City::Beiming);
        assert_eq!(arrived.inn, InnId::RAIN);
        assert_eq!(arrived.safe, City::Beiming.arrival().to_array());
        assert!(!stock(Npc::Herbalist, Scene::Town).contains(&product));
        assert!(!stock(Npc::Herbalist, Scene::Chixia).contains(&product));
        c.hero
            .reset_to(Hero::in_city(Scene::Beiming, Npc::Herbalist.position()));
        let single = c.prepare(Some(s), Order::Buy(product, 1));
        c.execute(Some(s), arenas, &single).unwrap();
        assert_eq!(c.bag.quick, Item::JadePill);
        let quick = c.prepare(Some(s), Order::Quick(product));
        c.execute(Some(s), arenas, &quick).unwrap();
        let supply = c.restock(s, Item::RevivePill, 10).unwrap();
        assert_eq!(supply.order, Order::Buy(product, 5));
        c.buy_for_pilot(s, arenas, &supply, crate::auto::History::default())
            .unwrap();
        assert!(c.execute(Some(s), arenas, &supply).is_err());
        let saved = Session::open(folder.to_owned()).snapshot();
        assert_eq!(saved.bag.quick, Item::RevivePill);
        assert_eq!(saved.bag.count(Item::RevivePill), 6);
        assert_eq!(saved.bag.gold, 0);
    });
}
