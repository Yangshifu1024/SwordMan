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
    Settings,
}
use Shortcut::*;

const BUTTONS: [Shortcut; 9] = [
    Interact, Leave, Character, Skills, Bag, Map, Training, Tasks, Settings,
];

impl Shortcut {
    fn binding(self) -> Option<usize> {
        Some(match self {
            Settings => return None,
            Interact => 10,
            Leave => 12,
            Character => 14,
            Skills => 18,
            Bag => 13,
            Map => 17,
            Training => 15,
            Tasks => 16,
        })
    }

    fn title(self, v: &Visit, h: &Hero, tour: bool) -> Option<&'static str> {
        let court = matches!(v.scene, Scene::Court(_));
        let entrance = || v.in_town() && Visit::entrance(v.position(h));
        Some(match self {
            Interact if court => return None,
            Interact if entrance() => "挑战",
            Interact if crate::residents::nearby(h, v).is_some() => "对话",
            Interact if v.scene.gate_at(v.position(h)).is_some() => "前往",
            Interact => "交互",
            Leave if court || matches!(v.scene, Scene::Trial(..)) => "回镇",
            Leave => return None,
            Character => "角色",
            Skills => "武功",
            Bag => "行囊",
            Map if (court || matches!(v.scene, Scene::Trial(..))) && !tour => return None,
            Map => "地图",
            Training => "气功",
            Tasks => "任务",
            Settings => "设置",
        })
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

pub(super) fn spawn(ui: &mut ChildSpawnerCommands, ink: &Ink, images: &mut Assets<Image>) {
    let text = |size, color| {
        (
            Text::default(),
            TextColor(color),
            TextFont::from_font_size(size).with_font(ink.body.clone()),
            TextLayout::no_wrap(),
            FocusPolicy::Pass,
        )
    };
    ui.spawn((Row, bar::nav_frame())).with_children(|ui| {
        for action in BUTTONS {
            ui.spawn((
                action,
                RelativeCursorPosition::default(),
                bar::shortcut_slot(),
            ))
            .with_children(|ui| {
                ui.spawn((
                    bar::slot_icon(images.add(icons::shortcut(action)), 24),
                    FocusPolicy::Pass,
                ))
                .with_child((bar::icon_frame(), FocusPolicy::Pass));
                ui.spawn((Caption(action), text(14., PAPER)));
                ui.spawn((Binding(action), text(12., GOLD)));
            });
        }
    });
}

pub(super) fn sync(
    local: Single<(&Visit, &Hero, &crate::inventory::Bag), With<LocalPlayer>>,
    travel: Res<crate::waypoints::Travel>,
    settings: Res<crate::settings::Settings>,
    mut row: Single<&mut Node, (With<Row>, Without<Shortcut>)>,
    mut buttons: Query<(&Shortcut, &mut Node)>,
    mut titles: Query<(&Caption, &mut Text, &mut TextColor), Without<Binding>>,
    mut labels: Query<(&Binding, &mut Text, &mut TextFont)>,
) {
    let (v, h, bag) = *local;
    // Collapse the entire frame on the atlas, including its padding.
    let hidden = v.map || settings.hud == crate::settings::HudMode::Focus;
    let display = if hidden { Display::None } else { Display::Flex };
    if row.display != display {
        row.display = display;
    }
    for (&action, mut node) in &mut buttons {
        let visible = !hidden && action.title(v, h, travel.is_tour()).is_some();
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    for (Caption(action), mut label, mut color) in &mut titles {
        let Some(title) = action.title(v, h, travel.is_tour()) else {
            continue;
        };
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
            Some(_) if bag.slots.len() == crate::inventory::CAPACITY => {
                Color::srgb_u8(255, 145, 116)
            }
            Some(_) => GOLD,
            None => PAPER,
        }));
    }
    if settings.is_changed() {
        for (Binding(action), mut label, mut font) in &mut labels {
            label.0 = action
                .binding()
                .map_or_else(|| "Esc".into(), |i| settings.key_label(i));
            // Fit long modifier names beside the caption.
            let units: f32 = label
                .chars()
                .map(|c| if c.is_ascii() { 0.65 } else { 1. })
                .sum();
            font.font_size = bevy::text::FontSize::Px(
                (f32::from(bar::SHORTCUT_LABEL_WIDTH) / units.max(1.)).clamp(8., 13.),
            );
        }
    }
}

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
    (settings, mut controls): (Res<crate::settings::Settings>, ResMut<Controls>),
    mut buttons: Query<ButtonHit>,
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
    controls.edit_binding = None;
    if enabled && !visit.map && mouse.just_pressed(MouseButton::Right) {
        controls.edit_binding = actions
            .iter()
            .find_map(|(slot, cursor)| cursor.cursor_over.then(|| bar::BINDINGS[slot.0]));
    }
    if !enabled || visit.map || !mouse.pressed(MouseButton::Left) {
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
    for (text, cursor, mut edge) in &mut prompts {
        // Only the leading, displayed binding is actionable. Do not make
        // encounter warnings, combat results or general notes clickable.
        let binding = 10;
        let over = enabled
            && cursor.cursor_over
            && !visit.map
            && text.starts_with(&format!("{} ", settings.key_label(binding)));
        edge.set_if_neq(BorderColor::all(if over { JADE } else { GOLD }));
        if over && mouse.just_pressed(MouseButton::Left) {
            controls.shortcut = settings.bindings().nth(binding);
        }
    }
    for (&action, node, cursor, mut edge) in &mut buttons {
        let over = enabled && node.display != Display::None && cursor.cursor_over;
        if over && mouse.just_pressed(MouseButton::Left) {
            controls.shortcut = Some(
                action
                    .binding()
                    .and_then(|i| settings.bindings().nth(i))
                    .unwrap_or(KeyCode::Escape),
            );
        }
        if over && mouse.just_pressed(MouseButton::Right) {
            controls.edit_binding = action.binding();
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

#[test]
fn actions_follow_the_scene_and_the_court_entrance() {
    let town = Visit::start();
    let spawn = Hero::in_town(crate::town::SPAWN);
    assert_eq!(Interact.title(&town, &spawn, false), Some("交互"));
    let hero = Hero::in_town(crate::town::COURT);
    assert_eq!(Interact.title(&town, &hero, false), Some("挑战"));
    assert_eq!(Leave.title(&town, &hero, false), None);
    let court = Visit::default();
    assert_eq!(Leave.title(&court, &hero, false), Some("回镇"));
    assert_eq!(Map.title(&court, &hero, false), None);
    assert_eq!(Map.title(&court, &hero, true), Some("地图"));
    let field = Visit {
        scene: Scene::Field(crate::scene::Region::Chama),
        ..default()
    };
    for (visit, player) in [(&town, &spawn), (&town, &hero), (&field, &hero)] {
        let visible: Vec<_> = BUTTONS
            .into_iter()
            .filter(|action| action.title(visit, player, false).is_some())
            .collect();
        assert!(
            visible
                == [
                    Interact, Character, Skills, Bag, Map, Training, Tasks, Settings
                ]
        );
    }
    assert!(!bar::can_pickup_or_practice(&town, &spawn));
    assert!(bar::can_pickup_or_practice(&town, &hero));
    assert!(bar::can_pickup_or_practice(&field, &hero));
}

#[test]
fn clicks_follow_remaps_and_never_press_physical_keys() {
    use crate::{input, panels, settings, waypoints};

    let mut app = crate::tests::simulation();
    app.add_plugins(input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<panels::Panels>()
        .init_resource::<waypoints::Travel>()
        .add_systems(PreUpdate, (pointer, panels::input).chain())
        .add_systems(Update, sync);
    input::start_in_town(&mut app);
    let actor = app.world().resource_entity::<LocalPlayer>().unwrap();
    let window = app
        .world_mut()
        .spawn(Window {
            focused: true,
            ..default()
        })
        .id();
    let row = app.world_mut().spawn((Row, bar::framed_row())).id();
    let button = app
        .world_mut()
        .spawn((
            Map,
            bar::shortcut_slot(),
            RelativeCursorPosition {
                cursor_over: true,
                ..default()
            },
        ))
        .id();
    let caption = app.world_mut().spawn((Binding(Bag), Text::default())).id();
    app.finish();
    app.cleanup();
    app.update();
    app.world_mut()
        .resource_mut::<settings::Settings>()
        .extra
        .swap(5, 9);
    let click = |app: &mut App, action| {
        app.world_mut().entity_mut(button).insert(action);
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        mouse.press(MouseButton::Left);
        app.update();
        assert!(
            app.world()
                .resource::<ButtonInput<KeyCode>>()
                .get_pressed()
                .next()
                .is_none()
        );
    };
    click(&mut app, Map);
    assert!(app.world().get::<Visit>(actor).unwrap().map);
    assert_eq!(app.world().get::<Node>(row).unwrap().display, Display::None);
    assert_eq!(app.world().get::<Text>(caption).unwrap().0, "M");
    assert_eq!(
        app.world().get::<Node>(button).unwrap().display,
        Display::None
    );
    app.world_mut().get_mut::<Visit>(actor).unwrap().map = false;
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    click(&mut app, Bag);
    assert!(!app.world().resource::<panels::Panels>().blocks());
    assert_eq!(app.world().get::<Node>(row).unwrap().display, Display::Flex);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    click(&mut app, Interact);
    assert!(app.world().get::<Visit>(actor).unwrap().reading);
    click(&mut app, Bag);
    assert!(app.world().resource::<panels::Panels>().bag_open());
    assert!(app.world().resource::<input::InputQueue>().paused);
}

#[test]
fn pickup_and_recall_clicks_follow_their_action_bar_bindings() {
    let mut app = App::new();
    let mut settings = crate::settings::Settings::default();
    settings.extra.swap(1, 3);
    app.insert_resource(settings)
        .insert_resource(LocalPlayer)
        .init_resource::<Controls>()
        .init_resource::<crate::panels::Panels>()
        .init_resource::<crate::settings::Menu>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(Update, pointer);
    crate::input::start_in_town(&mut app);
    let actor = app.world().resource_entity::<LocalPlayer>().unwrap();
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    let button = app
        .world_mut()
        .spawn(RelativeCursorPosition {
            cursor_over: true,
            ..default()
        })
        .id();
    let click = |app: &mut App, index| {
        app.world_mut()
            .entity_mut(button)
            .insert(super::Slot(index));
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        mouse.press(MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<Controls>().shortcut.take()
    };
    assert_eq!(click(&mut app, 1), None);
    assert_eq!(app.world().resource::<Controls>().held_slot, Some(1));
    app.world_mut()
        .get_mut::<RelativeCursorPosition>(button)
        .unwrap()
        .cursor_over = false;
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    app.update();
    assert_eq!(app.world().resource::<Controls>().held_slot, Some(1));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert_eq!(app.world().resource::<Controls>().held_slot, None);
    app.world_mut()
        .get_mut::<RelativeCursorPosition>(button)
        .unwrap()
        .cursor_over = true;
    assert_eq!(click(&mut app, bar::PICKUP), None);
    app.world_mut()
        .entity_mut(actor)
        .insert(Hero::in_town(crate::town::COURT));
    assert_eq!(click(&mut app, bar::PICKUP), Some(KeyCode::KeyR));
    app.world_mut().get_mut::<Visit>(actor).unwrap().scene =
        Scene::Field(crate::scene::Region::Chama);
    assert_eq!(click(&mut app, bar::PICKUP), Some(KeyCode::KeyR));
    assert_eq!(click(&mut app, bar::RECALL), Some(KeyCode::KeyF));
    app.world_mut().get_mut::<Visit>(actor).unwrap().map = true;
    assert_eq!(click(&mut app, bar::PICKUP), None);
    assert_eq!(click(&mut app, bar::RECALL), None);
}
