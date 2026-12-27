use super::*;

fn full() -> Bag {
    Bag {
        slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
        ..Bag::default()
    }
}

#[test]
fn full_bag_accepts_gold_and_leaves_the_remainder_on_the_ground() {
    let mut bag = full();
    bag.slots[77] = Stack::new(Item::Sand, 998);
    let mut sand = Stack::new(Item::Sand, 3);
    assert_eq!(bag.pickup(&mut sand, false), 1);
    assert_eq!(bag.pickup(&mut sand, true), 0);
    assert_eq!(sand.count, 2);
    assert_eq!(bag.count(Item::Sand), 999);
    assert_eq!(bag.pickup(&mut Stack::new(Item::Gold, 13), false), 13);
    assert_eq!((bag.gold, bag.slots.len()), (13, CAPACITY));
    bag.validate().unwrap();
}

#[test]
fn filters_leave_drops_for_manual_pickup_and_a_second_pickup_cannot_duplicate_them() {
    let mut bag = Bag::default();
    bag.filter.blocked_categories.insert(Category::Consumable);
    bag.filter.blocked_qualities.insert(Quality::Rare);
    for item in [Item::Jinchuang, Item::Cake, Item::Sand] {
        let mut drop = Stack::new(item, 2);
        assert_eq!(bag.pickup(&mut drop, false), 0);
        assert_eq!(bag.pickup(&mut drop, true), 2);
        assert_eq!(bag.pickup(&mut drop, true), 0);
        assert_eq!(bag.count(item), 2);
    }
    assert_eq!(bag.slots.len(), 3);
    assert_eq!(bag.pickup(&mut Stack::new(Item::Fang, 1), false), 1);
}

#[test]
fn legacy_item_exclusions_are_discarded_instead_of_blocking_whole_categories() {
    let filter: Filter = serde_json::from_str(r#"{"blocked_items":["Sand","Jinchuang"]}"#).unwrap();
    assert_eq!(filter, Filter::default());
    assert!(filter.allows(Item::Sand) && filter.allows(Item::Jinchuang));
    assert!(
        serde_json::to_value(filter)
            .unwrap()
            .get("blocked_items")
            .is_none()
    );
}

#[test]
fn medicine_shares_one_consumption_and_a_three_second_cooldown() {
    let mut bag = Bag {
        auto: 30,
        ..Bag::default()
    };
    bag.grant(
        0,
        &[Stack::new(Item::Jinchuang, 3), Stack::new(Item::Cake, 1)],
    )
    .unwrap();
    let mut hp = 30;
    assert_eq!(bag.tick_medicine(false, &mut hp, 100, 1.), 0);
    hp = 29;
    assert_eq!(bag.tick_medicine(true, &mut hp, 100, 1.2), 60);
    assert_eq!((hp, bag.count(Item::Jinchuang)), (89, 2));
    bag.quick = Item::Cake;
    for _ in 1..MEDICINE_TICKS {
        assert_eq!(bag.tick_medicine(true, &mut hp, 100, 1.), 0);
    }
    assert_eq!(bag.tick_medicine(true, &mut hp, 100, 1.), 11);
    assert_eq!((hp, bag.count(Item::Cake)), (100, 0));
    bag.medicine_cd = 0;
    hp = 1;
    assert_eq!(bag.tick_medicine(true, &mut hp, 100, 1.), 0);
    bag.quick = Item::Jinchuang;
    for mut life in [0, 100] {
        assert_eq!(bag.tick_medicine(true, &mut life, 100, 1.), 0);
    }
    assert_eq!(bag.tick_medicine(false, &mut hp, 100, 1.), 50);
    assert_eq!(bag.count(Item::Jinchuang), 1);
    assert_eq!(Item::RevivePill.recovery(2000, 1.), 1200);
}

#[test]
fn bundle_requires_space_for_every_component_and_charges_exactly_once() {
    let mut bag = full();
    bag.gold = 440;
    bag.slots.pop();
    let before = bag.clone();
    assert_eq!(bag.max_buy(Product::JourneyPack, false), 0);
    assert!(bag.buy(Product::JourneyPack, 1, false).is_err());
    assert_eq!(bag, before);
    bag.slots[0] = Stack::new(Item::Jinchuang, 89);
    assert_eq!(bag.needed_slots(Product::JourneyPack, 1), 1);
    assert_eq!(bag.max_buy(Product::JourneyPack, false), 1);
    bag.buy(Product::JourneyPack, 1, false).unwrap();
    assert_eq!(bag.gold, 220);
    assert_eq!(bag.count(Item::Jinchuang), 99);
    assert_eq!(bag.count(Item::SmallPill), 5);
    assert_eq!(bag.max_buy(Product::SmallPill, false), 7);
    assert!(bag.buy(Product::SmallPill, 8, false).is_err());
    assert_eq!(bag.gold, 220);
}

#[test]
fn decorations_skip_inventory_and_cannot_be_purchased_twice() {
    let mut bag = full();
    bag.gold = 2_000;
    assert!(bag.buy(Product::PineSeal, 1, false).is_err());
    for p in [Product::FishSeal, Product::PineSeal, Product::Tassel] {
        assert_eq!(bag.max_buy(p, true), 1);
        assert!(bag.buy(p, 2, true).is_err());
        bag.buy(p, 1, true).unwrap();
        assert_eq!(bag.max_buy(p, true), 0);
        assert!(bag.buy(p, 1, true).is_err());
    }
    assert_eq!(bag.slots, full().slots);
    assert_eq!(bag.gold, 1_100);
    assert_eq!(
        Product::ALL.map(Product::price),
        [4, 8, 28, 96, 250, 300, 80, 220, 300, 150, 450]
    );
}

#[test]
fn sorting_merges_stacks_and_sells_only_selected_unlocked_items() {
    let mut bag = Bag {
        slots: vec![
            Stack::new(Item::Buckle, 3),
            Stack::new(Item::Fang, 500),
            Stack::new(Item::Arrow, 2),
            Stack::new(Item::Fang, 500),
            Stack::new(Item::Sand, 1),
        ],
        ..Bag::default()
    };
    bag.sort();
    assert_eq!(
        &bag.slots[1..3],
        &[Stack::new(Item::Fang, 999), Stack::new(Item::Fang, 1)]
    );
    bag.locked.insert(Item::Arrow);
    let selected = [Item::Fang, Item::Fang, Item::Arrow, Item::Sand, Item::Quest];
    assert_eq!(bag.sale_value(&selected), 2010);
    assert_eq!(bag.sell(&selected).unwrap(), 2010);
    assert!(bag.sell(&selected).is_err());
    assert_eq!(bag.sell(&Item::JUNK).unwrap(), 15);
    assert_eq!(bag.gold, 2025);
    assert_eq!(bag.count(Item::Arrow), 2);
    assert_eq!(bag.count(Item::Sand), 0);
    assert_eq!(bag.count(Item::Quest), 0);
}

#[test]
fn failed_grant_and_repeated_cost_lines_leave_the_bag_intact() {
    let mut bag = full();
    bag.slots[0] = Stack::new(Item::Jinchuang, 98);
    bag.gold = 30;
    let before = bag.clone();
    assert!(bag.grant(80, &[Stack::new(Item::Jinchuang, 5)]).is_err());
    assert_eq!(bag, before);
    assert!(
        bag.spend(10, &[Stack::new(Item::Jinchuang, 50); 2])
            .is_err()
    );
    assert_eq!(bag, before);
    bag.spend(10, &[Stack::new(Item::Jinchuang, 49); 2])
        .unwrap();
    assert_eq!((bag.gold, bag.slots.len()), (20, 99));
}

#[test]
fn enhancement_spends_across_stacks_and_stops_at_one_hundred() {
    let mut bag = Bag::default();
    bag.grant(101_000, &[Stack::new(Item::Sand, 1390)]).unwrap();
    let mut progress = Progress::default();
    for _ in 0..100 {
        bag.enhance(&mut progress).unwrap();
    }
    assert_eq!(
        (progress.enhancement, bag.gold, bag.slots.len()),
        (100, 0, 0)
    );
    bag.grant(2000, &[Stack::new(Item::Sand, 40)]).unwrap();
    let before = bag.clone();
    assert!(bag.enhance(&mut progress).is_err());
    assert_eq!(bag, before);
}

#[test]
fn drop_generation_advances_even_when_filtered_or_full_and_survives_reload() {
    let mut bag = full();
    bag.filter.blocked_qualities.insert(Quality::Rare);
    bag.pity = 150;
    let mut drops = bag.loot(EnemyRank::Normal, true);
    assert_eq!(bag.pity, 0);
    let sand = drops.iter_mut().find(|s| s.item == Item::Sand).unwrap();
    assert_eq!(bag.pickup(sand, false), 0);
    assert_eq!(bag.pickup(sand, true), 0);
    assert_eq!(bag.pity, 0);
    let mut restored: Bag = serde_json::from_slice(&serde_json::to_vec(&bag).unwrap()).unwrap();
    assert_eq!(bag, restored);
    assert_eq!(
        bag.loot(EnemyRank::Elite, true),
        restored.loot(EnemyRank::Elite, true)
    );
}

#[test]
fn invalid_saved_capacity_stacks_and_quick_settings_are_rejected() {
    let mut bag = full();
    bag.slots.push(Stack::new(Item::Sand, 1));
    assert!(bag.validate().is_err());
    bag.slots.pop();
    for invalid in [
        Stack::new(Item::Gold, 1),
        Stack::new(Item::Sand, 1000),
        Stack::new(Item::Cake, 100),
        Stack::new(Item::Quest, 1),
    ] {
        bag.slots[0] = invalid;
        assert!(bag.validate().is_err());
    }
    let mut bag = Bag {
        quick: Item::Fang,
        ..Bag::default()
    };
    assert!(bag.validate().is_err());
    bag.quick = Item::Cake;
    bag.auto = 25;
    assert!(bag.validate().is_err());
}

#[test]
fn northern_medicine_drop_tier_is_independent_of_the_quick_slot() {
    for (level, expected) in [(119, Item::JadePill), (120, Item::RevivePill)] {
        let mut bag = Bag {
            quick: Item::RevivePill,
            ..Default::default()
        };
        let mut found = false;
        for _ in 0..512 {
            for stack in bag.field_loot(EnemyRank::Normal, level) {
                if stack.item.recovery(5000, 1.) > 0 {
                    assert_eq!(stack.item, expected);
                    found = true;
                }
            }
        }
        assert!(found);
        bag.grant(0, &[Stack::new(Item::RevivePill, 1)]).unwrap();
        let mut hp = 1;
        assert_eq!(bag.tick_medicine(true, &mut hp, 5000, 1.), 3000);
        assert_eq!(hp, 3001);
    }
}

#[test]
fn medicine_and_sand_quotes_match_payouts_and_never_buy_back_a_pack_at_a_profit() {
    let meds = Item::MEDICINES;
    assert_eq!(
        meds.map(|item| item.sell_price().unwrap()),
        [2, 4, 14, 48, 125, 150]
    );
    assert_eq!(Item::Sand.sell_price(), Some(10));
    assert_eq!(Item::Quest.sell_price(), None);
    assert_eq!(Item::Gold.sell_price(), None);
    let mut bag = Bag::default();
    for product in Product::ALL.into_iter().filter(|p| !p.cosmetic()) {
        bag.gold = product.price();
        bag.buy(product, 1, true).unwrap();
        assert_eq!(bag.sell(&meds).unwrap(), product.price() / 2);
        assert!(bag.slots.is_empty());
    }
    bag.grant(
        0,
        &[
            Stack::new(Item::Sand, 1001),
            Stack::new(Item::SmallPill, 100),
        ],
    )
    .unwrap();
    bag.locked.insert(Item::SmallPill);
    let selected = [Item::SmallPill, Item::Sand, Item::Sand];
    bag.gold = u64::MAX;
    let unchanged = bag.clone();
    assert!(bag.sell(&selected).is_err());
    assert_eq!(bag, unchanged);
    bag.gold = 0;
    assert_eq!(bag.sell(&selected).unwrap(), 10010);
    assert_eq!(bag.count(Item::SmallPill), 100);
    assert_eq!(bag.count(Item::Sand), 0);
}

#[test]
fn quest_items_cannot_enter_the_inventory_through_a_grant_or_manual_pickup() {
    let mut bag = Bag::default();
    let mut tag = Stack::new(Item::Quest, 1);
    assert_eq!(bag.pickup(&mut tag, true), 0);
    assert_eq!(tag.count, 1);
    assert!(bag.grant(100, &[tag]).is_err());
    assert_eq!(bag, Bag::default());
}

#[test]
fn supply_sales_span_stacks_and_reject_invalid_batches_atomically() {
    let mut bag = Bag::default();
    let medicine = |n| Stack::new(Item::Jinchuang, n);
    let sand = |n| Stack::new(Item::Sand, n);
    bag.grant(0, &[medicine(105), sand(1007), Stack::new(Item::Fang, 1)])
        .unwrap();
    assert_eq!(bag.sell_supplies(&[sand(10), medicine(7)]), Ok(128));
    assert_eq!(
        (bag.gold, bag.count(Item::Jinchuang), bag.count(Item::Sand)),
        (128, 98, 997)
    );
    bag.validate().unwrap();
    for order in [
        vec![],
        vec![medicine(0)],
        vec![sand(3), sand(7)],
        vec![medicine(1), sand(998)],
        vec![Stack::new(Item::Fang, 1)],
        vec![Stack::new(Item::Gold, 1)],
    ] {
        let before = bag.clone();
        assert!(bag.sell_supplies(&order).is_err());
        assert_eq!(bag, before);
    }
    bag.locked.insert(Item::Sand);
    let before = bag.clone();
    assert!(bag.sell_supplies(&[medicine(2), sand(1)]).is_err());
    assert_eq!(bag, before);
    bag.gold = u64::MAX - 3;
    let before = bag.clone();
    assert!(bag.sell_supplies(&[medicine(1)]).is_err());
    assert_eq!(bag, before);
}
