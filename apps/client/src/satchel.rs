//! Local inventory overlay. The surrounding panel owns pause and dismissal.
pub(crate) mod icons;
mod ui;

use crate::{
    character::LocalPlayer,
    inventory::{Bag, Category, Item, Quality, Stack},
    panels::Panels,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use std::collections::BTreeSet;
pub use ui::setup;

pub fn install(app: &mut App) {
    app.init_resource::<Selection>()
        .add_systems(Startup, icons::load)
        .add_systems(
            PreUpdate,
            input
                .after(crate::panels::input)
                .run_if(crate::settings::menu_closed)
                .after(bevy::ui::UiSystems::Focus),
        );
    ui::install(app);
}

const CATEGORIES: [Category; 5] = [
    Category::Currency,
    Category::Consumable,
    Category::Material,
    Category::Equipment,
    Category::Quest,
];
const QUALITIES: [Quality; 2] = [Quality::Common, Quality::Rare];
const ITEMS: [Item; 13] = [
    Item::Gold,
    Item::Cake,
    Item::Jinchuang,
    Item::SmallPill,
    Item::LargePill,
    Item::JadePill,
    Item::RevivePill,
    Item::Sand,
    Item::Fang,
    Item::Arrow,
    Item::Buckle,
    Item::RareGear,
    Item::Quest,
];
const THRESHOLDS: [u8; 5] = [0, 20, 30, 40, 50];
const FILTER_ROWS: [usize; 5] = [5, 2, 5, 5, 3];

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Category(usize),
    Cell(usize),
    Filters(bool),
    ItemFilter,
    Toggle(usize),
    Reset,
    Sort,
    Lock,
    Equip,
    Quick(Item),
    Cycle,
    Auto(u8),
}

#[derive(Resource, Default)]
struct Selection {
    tab: usize,
    cell: usize,
    filtering: bool,
    rule: usize,
}

fn toggle<T: Ord + Copy>(set: &mut BTreeSet<T>, item: T) {
    if !set.remove(&item) {
        set.insert(item);
    }
}

fn rule_enabled(bag: &Bag, index: usize) -> bool {
    match index {
        0..5 => !bag.filter.blocked_categories.contains(&CATEGORIES[index]),
        5..7 => !bag.filter.blocked_qualities.contains(&QUALITIES[index - 5]),
        _ => !bag.filter.blocked_items.contains(&ITEMS[index - 7]),
    }
}

fn next<T: Copy + Eq>(options: &[T], current: T) -> T {
    let at = options.iter().position(|v| *v == current).unwrap_or(0);
    options[(at + 1) % options.len()]
}

// Preserve the user's bag and medicine bindings inside the overlay. When one
// occupies a navigation or edit key, advertise a spare key for that action.
// Escape is owned by Panels, as are the opening and closing frames.
struct Shortcuts {
    close: KeyCode,
    dose: KeyCode,
    spare: [(KeyCode, &'static str); 2],
}

impl Shortcuts {
    fn new(prefs: &crate::settings::Settings) -> Self {
        use KeyCode::*;
        let [close, dose] = [prefs.extra[5], prefs.extra[0]];
        let mut spare = [(KeyX, "X"), (KeyV, "V"), (KeyH, "H"), (KeyY, "Y")]
            .into_iter()
            .filter(|(k, _)| *k != close && *k != dose);
        Self {
            close,
            dose,
            spare: std::array::from_fn(|_| spare.next().unwrap()),
        }
    }

    fn local(&self, key: KeyCode, label: &'static str) -> (KeyCode, &'static str) {
        if self.close == key {
            self.spare[0]
        } else if self.dose == key {
            self.spare[1]
        } else {
            (key, label)
        }
    }

    fn help(&self, prefs: &crate::settings::Settings) -> String {
        use KeyCode::*;
        let mut hint = String::new();
        for (key, binding) in [(self.close, 13), (self.dose, 8)] {
            if matches!(
                key,
                Digit1
                    | Digit2
                    | Digit3
                    | Digit4
                    | Digit5
                    | ArrowUp
                    | ArrowDown
                    | ArrowLeft
                    | ArrowRight
            ) {
                hint.push_str(&format!(
                    "     {} 代替 {}",
                    self.local(key, "").1,
                    prefs.key_label(binding)
                ));
            }
        }
        hint
    }
}

impl Selection {
    fn visible<'a>(&self, bag: &'a Bag) -> impl Iterator<Item = Stack> + use<'a> {
        let tab = self.tab;
        bag.slots
            .iter()
            .copied()
            .filter(move |slot| tab == 0 || slot.item.category() == CATEGORIES[tab])
    }

    fn navigate(&mut self, dx: i32, dy: i32) {
        let rows: &[usize] = if self.filtering {
            &FILTER_ROWS
        } else {
            &[10; 10]
        };
        let cursor = if self.filtering {
            &mut self.rule
        } else {
            &mut self.cell
        };
        let mut col = *cursor;
        let mut row = 0;
        while col >= rows[row] {
            col -= rows[row];
            row += 1;
        }
        row = (row as i32 + dy).rem_euclid(rows.len() as i32) as usize;
        col = (col.min(rows[row] - 1) as i32 + dx).rem_euclid(rows[row] as i32) as usize;
        *cursor = rows[..row].iter().sum::<usize>() + col;
    }

    fn shortcuts(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        bag: &Bag,
        shortcuts: &Shortcuts,
    ) -> Option<Action> {
        use KeyCode::*;
        let pressed = |key| keys.just_pressed(shortcuts.local(key, "").0);
        if let Some(i) = [Digit1, Digit2, Digit3, Digit4, Digit5]
            .iter()
            .position(|&k| pressed(k))
        {
            return Some(Action::Category(i));
        }
        let dx = pressed(ArrowRight) as i32 - pressed(ArrowLeft) as i32;
        let dy = pressed(ArrowDown) as i32 - pressed(ArrowUp) as i32;
        if dx != 0 || dy != 0 {
            self.navigate(dx, dy);
        }
        if pressed(Tab) {
            Some(Action::Filters(!self.filtering))
        } else if pressed(KeyZ) {
            Some(Action::Sort)
        } else if pressed(Enter) || pressed(NumpadEnter) {
            Some(if self.filtering {
                Action::Toggle(self.rule)
            } else {
                Action::Equip
            })
        } else if self.filtering {
            pressed(KeyR).then_some(Action::Reset)
        } else if pressed(KeyF) {
            Some(Action::ItemFilter)
        } else if pressed(KeyL) {
            Some(Action::Lock)
        } else if keys.just_pressed(shortcuts.dose) {
            Some(Action::Cycle)
        } else if pressed(KeyA) {
            Some(Action::Auto(next(&THRESHOLDS, bag.auto)))
        } else {
            None
        }
    }

    fn apply(&mut self, action: Action, bag: &mut Bag) {
        let item = self.visible(bag).nth(self.cell).map(|s| s.item);
        match action {
            Action::Category(tab) => {
                self.tab = tab;
                self.cell = 0;
                self.filtering = false;
            }
            Action::Cell(index) => {
                self.cell = index;
                self.filtering = false;
            }
            Action::Filters(active) => self.filtering = active,
            Action::ItemFilter => {
                if let Some(index) = ITEMS.iter().position(|&i| Some(i) == item) {
                    self.rule = 7 + index;
                    self.filtering = true;
                }
            }
            Action::Toggle(i) => {
                self.rule = i;
                match i {
                    0..5 => toggle(&mut bag.filter.blocked_categories, CATEGORIES[i]),
                    5..7 => toggle(&mut bag.filter.blocked_qualities, QUALITIES[i - 5]),
                    _ => toggle(&mut bag.filter.blocked_items, ITEMS[i - 7]),
                }
            }
            Action::Reset => bag.filter = default(),
            Action::Sort => {
                bag.sort();
                self.cell = self
                    .visible(bag)
                    .position(|s| Some(s.item) == item)
                    .unwrap_or(0);
            }
            Action::Lock => {
                if let Some(item) = item {
                    toggle(&mut bag.locked, item);
                }
            }
            Action::Equip => {
                if let Some(item) = item.filter(|i| i.category() == Category::Consumable) {
                    bag.quick = item;
                }
            }
            Action::Quick(item) => bag.quick = item,
            Action::Cycle => bag.quick = next(&Item::MEDICINES, bag.quick),
            Action::Auto(value) => bag.auto = value,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn input(
    net: Option<ResMut<crate::multiplayer::Network>>,
    panels: Res<Panels>,
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    mut selection: ResMut<Selection>,
    mut bag: Single<&mut Bag, With<LocalPlayer>>,
    settings: Res<crate::settings::Settings>,
    controls: Query<(&Action, &RelativeCursorPosition)>,
    (windows, recording): (Query<&Window>, Option<Res<crate::demo::Recording>>),
) {
    if !panels.bag_open()
        || keys.just_pressed(settings.extra[5])
        || recording.is_none() && windows.iter().any(|w| !w.focused)
    {
        return;
    }
    let action = if mouse.just_pressed(MouseButton::Left) {
        controls
            .iter()
            .find(|(_, pos)| pos.cursor_over)
            .map(|(a, _)| *a)
    } else {
        selection.shortcuts(&keys, &bag, &Shortcuts::new(&settings))
    };
    if let Some(action) = action {
        selection.apply(action, &mut bag);
        if let Some(mut net) = net
            && matches!(
                action,
                Action::Toggle(_)
                    | Action::Reset
                    | Action::Sort
                    | Action::Lock
                    | Action::Equip
                    | Action::Quick(_)
                    | Action::Cycle
                    | Action::Auto(_)
            )
        {
            net.operations.push(crate::multiplayer::Operation::Options {
                filter: bag.filter.clone(),
                locked: bag.locked.clone(),
                quick: bag.quick,
                auto: bag.auto,
                sort: action == Action::Sort,
            });
        }
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(action, Action::ItemFilter);
        state.apply(action, &mut bag);
        assert!(state.filtering && bag.filter.allows(Item::Sand));
        keys.reset_all();
        keys.press(KeyCode::Enter);
        let confirm = state.shortcuts(&keys, &bag, &layout).unwrap();
        state.apply(confirm, &mut bag);
        assert!(!bag.filter.allows(Item::Sand));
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
        assert_eq!(bag.filter.blocked_items.len(), ITEMS.len());
        state.apply(Action::Reset, &mut bag);
        assert!(ITEMS.into_iter().all(|i| bag.filter.allows(i)));
    }
}
