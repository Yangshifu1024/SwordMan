use super::*;

#[test]
fn category_selection_targets_the_visible_stack_after_sorting() {
    let mut bag = Bag::default();
    bag.grant(
        0,
        &[Stack::new(Item::Fang, 4), Stack::new(Item::SmallPill, 2)],
    )
    .unwrap();
    let mut state = Selection::default();
    for action in [
        Action::Category(1),
        Action::Equip,
        Action::Sort,
        Action::Lock,
        Action::Auto(20),
    ] {
        state.apply(action, &mut bag);
    }
    assert_eq!((bag.quick, bag.auto), (Item::SmallPill, 20));
    assert!(bag.locked.contains(&Item::SmallPill));
    assert_eq!(bag.count(Item::SmallPill), 2);
    state.apply(Action::Category(2), &mut bag);
    assert_eq!(state.visible(&bag).next().unwrap().item, Item::Fang);
    state.apply(Action::Equip, &mut bag);
    assert_eq!(bag.quick, Item::SmallPill);
}

#[test]
fn custom_keys_can_cycle_medicine_and_still_reach_the_local_action() {
    use KeyCode::*;
    let mut settings = crate::settings::Settings::default();
    let mut state = Selection::default();
    let mut bag = Bag::default();
    for dose in [KeyA, KeyL, Tab, ArrowLeft, Digit3, Enter, KeyX] {
        settings.extra[0] = dose;
        settings.extra[5] = KeyZ;
        let layout = Shortcuts::new(&settings);
        let mut keys = ButtonInput::default();
        keys.press(dose);
        assert_eq!(state.shortcuts(&keys, &bag, &layout), Some(Action::Cycle));
        keys.reset_all();
        keys.press(layout.local(KeyZ, "Z").0);
        assert_eq!(state.shortcuts(&keys, &bag, &layout), Some(Action::Sort));
        keys.reset_all();
        keys.press(layout.local(Tab, "Tab").0);
        assert_eq!(
            state.shortcuts(&keys, &bag, &layout),
            Some(Action::Filters(true))
        );
        keys.reset_all();
        keys.press(layout.local(KeyA, "A").0);
        assert_eq!(
            state.shortcuts(&keys, &bag, &layout),
            Some(Action::Auto(20))
        );
    }
    for item in Item::MEDICINES {
        state.apply(Action::Quick(item), &mut bag);
        assert_eq!(bag.quick, item);
        assert_eq!(bag.count(item), 0);
        assert_eq!(bag.medicine_cd, 0);
    }
}

#[test]
fn filter_shortcut_respects_tab_and_remap_and_requires_confirmation() {
    let mut bag = Bag::default();
    bag.grant(0, &[Stack::new(Item::Cake, 1), Stack::new(Item::Sand, 2)])
        .unwrap();
    let mut settings = crate::settings::Settings::default();
    settings.extra[5] = KeyCode::KeyF;
    let layout = Shortcuts::new(&settings);
    let mut keys = ButtonInput::default();
    keys.press(layout.local(KeyCode::KeyF, "F").0);
    let mut state = Selection::default();
    state.apply(Action::Category(2), &mut bag);
    let action = state.shortcuts(&keys, &bag, &layout).unwrap();
    assert_eq!(action, Action::CategoryRule);
    state.apply(action, &mut bag);
    assert!(state.filtering && bag.filter.allows(Item::Sand));
    keys.reset_all();
    keys.press(KeyCode::Enter);
    let confirm = state.shortcuts(&keys, &bag, &layout).unwrap();
    state.apply(confirm, &mut bag);
    assert!(!bag.filter.allows(Item::Sand));
    assert!(!bag.filter.allows(Item::Fang));
    assert!(bag.filter.allows(Item::Cake));
    assert_eq!(bag.count(Item::Sand), 2);
    state.apply(Action::Cell(1), &mut bag);
    state.apply(action, &mut bag);
    assert!(!state.filtering);
}

#[test]
fn keyboard_reaches_all_pickup_rules_and_reset_enables_every_item() {
    let mut bag = Bag::default();
    let mut state = Selection::default();
    state.apply(Action::Filters(true), &mut bag);
    for width in FILTER_ROWS {
        for _ in 0..width {
            let rule = state.rule;
            assert!(rule_enabled(&bag, rule));
            state.apply(Action::Toggle(rule), &mut bag);
            assert!(!rule_enabled(&bag, rule));
            state.navigate(1, 0);
        }
        state.navigate(0, 1);
    }
    assert_eq!(state.rule, 0);
    assert_eq!(bag.filter.blocked_categories.len(), CATEGORIES.len());
    assert_eq!(bag.filter.blocked_qualities.len(), QUALITIES.len());
    state.apply(Action::Reset, &mut bag);
    assert_eq!(bag.filter, crate::inventory::Filter::default());
}
