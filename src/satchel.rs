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
    Toggle(usize),
    Reset,
    Sort,
    Lock,
    Equip,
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
        dose: KeyCode,
    ) -> Option<Action> {
        use KeyCode::*;
        if let Some(i) = [Digit1, Digit2, Digit3, Digit4, Digit5]
            .iter()
            .position(|&k| keys.just_pressed(k))
        {
            return Some(Action::Category(i));
        }
        let dx = keys.just_pressed(ArrowRight) as i32 - keys.just_pressed(ArrowLeft) as i32;
        let dy = keys.just_pressed(ArrowDown) as i32 - keys.just_pressed(ArrowUp) as i32;
        if dx != 0 || dy != 0 {
            self.navigate(dx, dy);
        }
        if keys.just_pressed(Tab) {
            Some(Action::Filters(!self.filtering))
        } else if keys.just_pressed(KeyZ) {
            Some(Action::Sort)
        } else if keys.just_pressed(Enter) || keys.just_pressed(NumpadEnter) {
            Some(if self.filtering {
                Action::Toggle(self.rule)
            } else {
                Action::Equip
            })
        } else if self.filtering {
            keys.just_pressed(KeyR).then_some(Action::Reset)
        } else if keys.just_pressed(KeyL) {
            Some(Action::Lock)
        } else if keys.just_pressed(dose) {
            Some(Action::Cycle)
        } else if keys.just_pressed(KeyA) {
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
            Action::Cycle => bag.quick = next(&Item::MEDICINES, bag.quick),
            Action::Auto(value) => bag.auto = value,
        }
    }
}

fn input(
    panels: Res<Panels>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut selection: ResMut<Selection>,
    mut bag: Single<&mut Bag, With<LocalPlayer>>,
    settings: Res<crate::settings::Settings>,
    controls: Query<(&Action, &RelativeCursorPosition)>,
    windows: Query<&Window>,
    recording: Option<Res<crate::demo::Recording>>,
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
        selection.shortcuts(&keys, &bag, settings.extra[0])
    };
    if let Some(action) = action {
        selection.apply(action, &mut bag);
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
