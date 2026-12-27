use super::*;

#[test]
fn book_and_last_row_fit_narrow_and_wide_logical_viewports() {
    for size in [
        vec2(640., 480.),
        vec2(768., 1024.),
        vec2(1152., 648.),
        vec2(2560., 1080.),
    ] {
        let scale = book_scale(size);
        let extent = vec2(1024., 610.) * scale;
        let origin = (size - extent) * 0.5;
        assert!(origin.cmpgt(Vec2::ZERO).all());
        let bottom = origin + vec2(26. + 9. * 45. + 42., 122. + 9. * 45. + 42.) * scale;
        assert!(bottom.cmplt(size).all());
    }
}

#[test]
fn displayed_auto_boundary_matches_the_actual_drink_tick() {
    for max in [100, 101, 127, 833, 12388] {
        for percent in [20, 30, 40, 50] {
            let last = threshold(max, percent) as i32;
            let mut bag = Bag {
                auto: percent,
                ..default()
            };
            bag.grant(0, &[Stack::new(bag.quick, 1)]).unwrap();
            let mut life = last + 1;
            assert_eq!(bag.tick_medicine(false, &mut life, max, 1.), 0);
            life -= 1;
            assert!(bag.tick_medicine(false, &mut life, max, 1.) > 0);
            assert_eq!(bag.count(bag.quick), 0);
        }
    }
}

#[test]
fn space_counts_stacks_not_quantities_and_clears_after_freeing_space() {
    let mut bag = Bag::default();
    bag.grant(
        500,
        &[
            Stack::new(Item::Sand, 999),
            Stack::new(Item::Cake, 1),
            Stack::new(Item::Fang, 4),
        ],
    )
    .unwrap();
    bag.slots.resize(
        CAPACITY - 11,
        Stack::new(Item::Buckle, Item::Buckle.limit()),
    );
    assert_eq!(bag.space_warning(), None);
    assert_eq!(
        occupancy(&bag),
        "占格最多    旧铜扣 86 格   ·   桂花米糕 1 格   ·   淬锋砂 1 格"
    );
    bag.slots.push(Stack::new(Item::Cake, 1));
    assert_eq!(bag.space_warning(), Some("将满"));
    bag.slots
        .resize(CAPACITY, Stack::new(Item::Buckle, Item::Buckle.limit()));
    assert_eq!(bag.space_warning(), Some("已满"));
    bag.slots.truncate(3);
    assert_eq!(bag.space_warning(), None);
}

#[test]
fn detail_explains_overheal_lock_and_combined_filters_without_consuming() {
    let p = Progress::default();
    let stats = p.stats();
    let q = Quests::default();
    let mut bag = Bag::default();
    bag.grant(
        0,
        &[Stack::new(Item::Fang, 4), Stack::new(Item::Jinchuang, 1)],
    )
    .unwrap();
    bag.locked.insert(Item::Fang);
    assert!(description(Item::Fang, &bag, &p, &q, 80, &stats).contains("已锁定"));
    let heal = description(Item::Jinchuang, &bag, &p, &q, stats.max_life - 7, &stats);
    assert!(heal.contains("当前可回 7"));
    assert!(heal.contains("溢出 43"));
    assert!(filter_hint(&bag).contains("4 / 4"));
    bag.filter.blocked_categories.insert(Category::Quest);
    assert!(filter_hint(&bag).contains("手动拾取"));
    bag.filter.blocked_qualities.extend(QUALITIES);
    assert!(filter_hint(&bag).contains("暂停"));
    assert_eq!(bag.count(Item::Fang), 4);
    assert_eq!(bag.count(Item::Jinchuang), 1);
}
