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

const CATEGORIES: [Category; 4] = [
    Category::Currency,
    Category::Consumable,
    Category::Material,
    Category::Quest,
];
const QUALITIES: [Quality; 2] = [Quality::Common, Quality::Rare];
const THRESHOLDS: [u8; 5] = [0, 20, 30, 40, 50];
const FILTER_ROWS: [usize; 3] = [2, 2, QUALITIES.len()];

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Category(usize),
    Cell(usize),
    Filters(bool),
    CategoryRule,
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
pub(crate) struct Selection {
    tab: usize,
    cell: usize,
    filtering: bool,
    rule: usize,
}

impl Selection {
    pub(crate) fn exit_filters(&mut self) -> bool {
        std::mem::replace(&mut self.filtering, false)
    }
}

fn toggle<T: Ord + Copy>(set: &mut BTreeSet<T>, item: T) {
    if !set.remove(&item) {
        set.insert(item);
    }
}

fn rule_enabled(bag: &Bag, index: usize) -> bool {
    if let Some(category) = CATEGORIES.get(index) {
        !bag.filter.blocked_categories.contains(category)
    } else {
        !bag.filter
            .blocked_qualities
            .contains(&QUALITIES[index - CATEGORIES.len()])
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
                Digit1 | Digit2 | Digit3 | ArrowUp | ArrowDown | ArrowLeft | ArrowRight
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
        if let Some(i) = [Digit1, Digit2, Digit3].iter().position(|&k| pressed(k)) {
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
            Some(Action::CategoryRule)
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
            Action::CategoryRule => {
                if let Some(item) = item {
                    self.rule = CATEGORIES
                        .iter()
                        .position(|&c| c == item.category())
                        .unwrap();
                    self.filtering = true;
                }
            }
            Action::Toggle(i) => {
                self.rule = i;
                if let Some(&category) = CATEGORIES.get(i) {
                    toggle(&mut bag.filter.blocked_categories, category);
                } else {
                    toggle(
                        &mut bag.filter.blocked_qualities,
                        QUALITIES[i - CATEGORIES.len()],
                    );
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
            Action::Cycle => bag.quick = cycle_medicine(bag),
            Action::Auto(value) => bag.auto = value,
        }
    }
}

fn cycle_medicine(bag: &Bag) -> Item {
    let at = Item::MEDICINES
        .iter()
        .position(|&v| v == bag.quick)
        .unwrap_or(0);
    for offset in 1..=Item::MEDICINES.len() {
        let candidate = Item::MEDICINES[(at + offset) % Item::MEDICINES.len()];
        if bag.count(candidate) > 0 {
            return candidate;
        }
    }
    next(&Item::MEDICINES, bag.quick)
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
mod tests;
