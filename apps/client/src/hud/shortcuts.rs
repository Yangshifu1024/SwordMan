//! The bottom row uses the active bindings, including after a key swap.
use super::{GOLD, Hero, Ink, JADE, LocalPlayer, PAPER, Visit, bar, icons};
use crate::{input::Controls, scene::Scene};
use bevy::prelude::*;
use bevy::ui::{FocusPolicy, RelativeCursorPosition};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shortcut {
    Interact,
    Leave,
    Character,
    Skills,
    Bag,
    Map,
    Training,
    Tasks,
}
use Shortcut::*;

const BUTTONS: [Shortcut; 8] = [
    Character, Skills, Bag, Training, Tasks, Leave, Map, Interact,
];

impl Shortcut {
    fn key(self, settings: &crate::settings::Settings) -> String {
        settings.key_label(self.binding())
    }

    fn inactive(self, v: &Visit, h: &Hero, tour: bool) -> bool {
        (self == Training && h.combat.life <= 0) || !self.available(v, tour)
    }

    fn available(self, v: &Visit, tour: bool) -> bool {
        let arena = matches!(v.scene, Scene::Court(_) | Scene::Trial(..));
        match self {
            Interact => !matches!(v.scene, Scene::Court(_)),
            Leave => arena,
            Map => !arena || tour,
            _ => true,
        }
    }

    fn binding(self) -> usize {
        match self {
            Interact => 10,
            Leave => 12,
            Character => 14,
            Skills => 18,
            Bag => 13,
            Map => 17,
            Training => 15,
            Tasks => 16,
        }
    }

    fn name(self, v: &Visit, h: &Hero) -> &'static str {
        let entrance = || v.in_town() && Visit::entrance(v.position(h));
        match self {
            Interact if matches!(v.scene, Scene::Court(_)) => "交互",
            Interact if entrance() => "挑战",
            Interact if crate::residents::nearby(h, v).is_some() => "对话",
            Interact if v.scene.gate_at(v.position(h)).is_some() => "前往",
            Interact => "交互",
            Leave => "回镇",
            Character => "角色",
            Skills => "武功",
            Bag => "行囊",
            Map => "地图",
            Training => "气功",
            Tasks => "任务",
        }
    }
}

#[derive(Component)]
pub(super) struct Row;
#[derive(Component)]
pub(super) struct Prompt;
#[derive(Component)]
pub(super) struct Caption(Shortcut);
#[derive(Component)]
pub(super) struct Binding(Shortcut);
#[derive(Component)]
pub(super) struct KeyLabel(Shortcut);
#[derive(Component)]
pub(super) struct CharacterIcon;

const DISABLED: Color = Color::srgb_u8(152, 162, 165);
#[derive(Component)]
pub(super) struct SwitchIcon(Shortcut, Handle<Image>, Handle<Image>);

pub(super) fn spawn(
    ui: &mut ChildSpawnerCommands,
    ink: &Ink,
    images: &mut Assets<Image>,
    online: bool,
) {
    let text = |size, color| {
        (
            Text::default(),
            TextColor(color),
            TextFont::from_font_size(size).with_font(ink.body.clone()),
            TextLayout::no_wrap(),
            FocusPolicy::Pass,
        )
    };
    ui.spawn((Row, bar::nav_frame(online))).with_children(|ui| {
        for action in BUTTONS {
            ui.spawn((
                action,
                super::Rebind(action.binding()),
                RelativeCursorPosition::default(),
                bar::shortcut_slot(online && action == Interact),
            ))
            .with_children(|ui| {
                let source = icons::shortcut(action);
                let disabled = matches!(action, Map | Leave | Interact | Training)
                    .then(|| images.add(icons::inactive_icon(source.clone())));
                let normal = images.add(source);
                let mut icon = ui.spawn((
                    ImageNode::new(normal.clone()).with_mode(NodeImageMode::Stretch),
                    Node {
                        width: px(32),
                        height: px(32),
                        flex_shrink: 0.,
                        margin: UiRect::bottom(px(10)),
                        ..default()
                    },
                    FocusPolicy::Pass,
                ));
                if let Some(disabled) = disabled {
                    icon.insert(SwitchIcon(action, normal, disabled));
                }
                if action == Character {
                    icon.insert(CharacterIcon);
                }
                icon.with_child((bar::icon_frame(), FocusPolicy::Pass));
                ui.spawn((
                    KeyLabel(action),
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: px(0),
                        width: percent(100),
                        column_gap: px(1),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(4, 20, 26, 220)),
                    FocusPolicy::Pass,
                ))
                .with_children(|labels| {
                    labels.spawn((Caption(action), text(11., PAPER)));
                    labels.spawn((Binding(action), text(11., GOLD)));
                });
            });
        }
    });
}

// 改键后，较长的键名另起一行，避免挤掉按钮名称。
pub(super) fn fit_labels(
    settings: Res<crate::settings::Settings>,
    mut labels: Query<(&KeyLabel, &mut Node)>,
) {
    for (KeyLabel(action), mut node) in &mut labels {
        let long = action.key(&settings).chars().count() > 3;
        node.height = px(if long { 24 } else { 14 });
        node.flex_direction = if long {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        };
    }
}

pub(super) fn sync(
    local: Single<(&Visit, &Hero, &crate::inventory::Bag), With<LocalPlayer>>,
    (travel, settings): (
        Res<crate::waypoints::Travel>,
        Res<crate::settings::Settings>,
    ),
    mut row: Single<&mut Node, (With<Row>, Without<Shortcut>)>,
    mut buttons: Query<&mut Node, With<Shortcut>>,
    mut titles: Query<(&Caption, &mut Text, &mut TextColor), Without<Binding>>,
    mut labels: Query<(&Binding, &mut Text, &mut TextFont, &mut TextColor)>,
    mut icons: Query<(&SwitchIcon, &mut ImageNode)>,
) {
    let (v, h, bag) = *local;
    // Collapse the entire frame on the atlas, including its padding.
    let display = if v.map { Display::None } else { Display::Flex };
    if row.display != display {
        row.display = display;
    }
    for mut node in &mut buttons {
        if node.display != display {
            node.display = display;
        }
    }
    let inactive = |action: Shortcut| action.inactive(v, h, travel.is_tour());
    for (SwitchIcon(action, normal, disabled), mut image) in &mut icons {
        let next = if inactive(*action) { disabled } else { normal };
        if image.image != *next {
            image.image = next.clone();
        }
    }
    for (Caption(action), mut label, mut color) in &mut titles {
        let title = action.name(v, h);
        let warning = if *action == Bag {
            bag.space_warning()
        } else {
            None
        };
        let text = warning.unwrap_or(title);
        if label.0 != text {
            label.0 = text.into();
        }
        color.set_if_neq(TextColor(match warning {
            _ if inactive(*action) => DISABLED,
            Some(_) if bag.slots.len() == crate::inventory::CAPACITY => {
                Color::srgb_u8(255, 145, 116)
            }
            Some(_) => GOLD,
            None => PAPER,
        }));
    }
    for (Binding(action), mut label, mut font, mut color) in &mut labels {
        color.set_if_neq(TextColor(if inactive(*action) { DISABLED } else { GOLD }));
        if settings.is_changed() {
            label.0 = action.key(&settings);
            let units: f32 = label
                .chars()
                .map(|c| if c.is_ascii() { 0.65 } else { 1. })
                .sum();
            let available = if label.chars().count() <= 3 {
                18.
            } else {
                f32::from(bar::SHORTCUT_LABEL_WIDTH)
            };
            font.font_size = bevy::text::FontSize::Px((available / units.max(1.)).clamp(7., 11.));
        }
    }
}

type BindingHit<'a> = (&'a super::Rebind, &'a Node, &'a RelativeCursorPosition);

type ButtonHit<'a> = (
    &'a Shortcut,
    &'a Node,
    &'a RelativeCursorPosition,
    &'a mut BorderColor,
);

type Prompts<'w, 's> = Query<
    'w,
    's,
    (
        &'static Text,
        &'static RelativeCursorPosition,
        &'static mut BorderColor,
    ),
    (With<Prompt>, Without<Shortcut>),
>;

pub(super) fn pointer(
    (window, mouse): (Single<&Window>, Res<ButtonInput<MouseButton>>),
    (settings, mut controls, travel): (
        Res<crate::settings::Settings>,
        ResMut<Controls>,
        Option<Res<crate::waypoints::Travel>>,
    ),
    (mut buttons, bindings): (Query<ButtonHit>, Query<BindingHit>),
    mut prompts: Prompts,
    actions: Query<(&super::Slot, &RelativeCursorPosition)>,
    local: Single<(&Visit, &Hero), With<LocalPlayer>>,
    (panels, menu, hall): (
        Res<crate::panels::Panels>,
        Res<crate::settings::Menu>,
        Option<Res<crate::multiplayer::hall::Hall>>,
    ),
) {
    let enabled = window.focused
        && !menu.blocks_game()
        && !panels.blocks()
        && !hall.is_some_and(|h| h.captures_input());
    let (visit, hero) = *local;
    if controls.edit_binding.is_some() {
        controls.edit_binding = None;
    }
    if enabled && !visit.map && mouse.just_pressed(MouseButton::Right) {
        controls.edit_binding = bindings.iter().find_map(|(binding, node, cursor)| {
            (node.display != Display::None && cursor.cursor_over).then_some(binding.0)
        });
    }
    if (!enabled || visit.map || !mouse.pressed(MouseButton::Left)) && controls.held_slot.is_some()
    {
        controls.held_slot = None;
    }
    if enabled && !visit.map && mouse.just_pressed(MouseButton::Left) {
        for (slot, cursor) in &actions {
            if cursor.cursor_over
                && (slot.0 != bar::PICKUP || bar::can_pickup_or_practice(visit, hero))
            {
                if slot.0 < 3 {
                    controls.held_slot = Some(slot.0);
                } else {
                    controls.shortcut = settings.bindings().nth(bar::BINDINGS[slot.0]);
                }
            }
        }
    }
    let prompt_key = settings.key_text(10);
    for (text, cursor, mut edge) in &mut prompts {
        // Only the leading, displayed binding is actionable. Do not make
        // encounter warnings, combat results or general notes clickable.
        let binding = 10;
        let over = enabled
            && cursor.cursor_over
            && !visit.map
            && text
                .strip_prefix(prompt_key.as_ref())
                .is_some_and(|rest| rest.starts_with(' '));
        edge.set_if_neq(BorderColor::all(if over { JADE } else { GOLD }));
        if over && mouse.just_pressed(MouseButton::Left) {
            controls.shortcut = settings.bindings().nth(binding);
        }
    }
    for (&action, node, cursor, mut edge) in &mut buttons {
        if action.inactive(visit, hero, travel.as_ref().is_some_and(|t| t.is_tour())) {
            edge.set_if_neq(BorderColor::all(Color::srgb_u8(59, 74, 80)));
            continue;
        }
        let over = enabled && node.display != Display::None && cursor.cursor_over;
        if over && mouse.just_pressed(MouseButton::Left) {
            controls.shortcut = settings.bindings().nth(action.binding());
        }
        let held = over && mouse.pressed(MouseButton::Left);
        edge.set_if_neq(BorderColor::all(if held {
            JADE
        } else if over {
            GOLD
        } else {
            bar::LINE
        }));
    }
}

#[cfg(test)]
mod tests;
