//! The always-on display uses a single logical coordinate system.
use super::*;
use bevy::ui::{FocusPolicy, RelativeCursorPosition};

const TRIM: Color = Color::srgb_u8(159, 132, 86);
pub(super) const LINE: Color = Color::srgb_u8(62, 108, 108);
const DEEP: Color = Color::srgb_u8(5, 23, 30);
pub(super) const PICKUP: usize = 5;
pub(super) const RECALL: usize = 6;
const WIDTHS: [u16; 7] = [108, 108, 108, 108, 132, 96, 96];
pub(super) const BINDINGS: [usize; 7] = [5, 6, 7, 4, 8, 11, 9];
const ICON: u16 = 42;
const SLOT_HEIGHT: u16 = 50;
const SLOT_PADDING: u16 = 2;
const LABEL_GAP: u16 = 2;
const SLOT_OVERHEAD: u16 = ICON + 2 * (SLOT_PADDING + EDGE) + LABEL_GAP;
const GAP: u16 = 3;
const GEM: u16 = 6;
const INSET: u16 = 5;
const EDGE: u16 = 1;
const ROW_HEIGHT: u16 = SLOT_HEIGHT + 2 * (INSET + EDGE);
const XP_HEIGHT: u16 = 17;
const BOTTOM: u16 = 8;
pub(super) const SHORTCUT_LABEL_WIDTH: u16 = 32;

// The separator adds one gap to the spaces between actions.
pub(super) fn bar_width() -> u16 {
    WIDTHS.iter().sum::<u16>() + GAP * WIDTHS.len() as u16 + GEM + 2 * (INSET + EDGE)
}

pub(super) fn framed_row() -> impl Bundle {
    (
        Node {
            width: percent(100),
            align_items: AlignItems::Center,
            padding: UiRect::all(px(INSET)),
            column_gap: px(GAP),
            border: UiRect::all(px(EDGE)),
            ..default()
        },
        BorderColor::all(TRIM),
        BackgroundColor(DEEP),
    )
}

fn slot(width: u16) -> impl Bundle {
    (
        Node {
            flex_basis: px(width),
            min_width: px(width),
            flex_grow: 1.,
            height: px(SLOT_HEIGHT),
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(SLOT_PADDING)),
            column_gap: px(LABEL_GAP),
            border: UiRect::all(px(EDGE)),
            overflow: Overflow::clip(),
            ..default()
        },
        BorderColor::all(LINE),
        trim(),
    )
}

pub(super) fn shortcut_slot() -> impl Bundle {
    // Reserve room for a two-character name and the binding above it.
    slot(SLOT_OVERHEAD + SHORTCUT_LABEL_WIDTH)
}

pub(super) fn slot_icon(icon: Handle<Image>) -> impl Bundle {
    (
        ImageNode::new(icon).with_mode(NodeImageMode::Stretch),
        Node {
            width: px(ICON),
            height: px(ICON),
            flex_shrink: 0.,
            ..default()
        },
    )
}

pub(super) fn slot_labels() -> Node {
    Node {
        flex_grow: 1.,
        min_width: px(0),
        align_items: AlignItems::Center,
        flex_direction: FlexDirection::Column,
        row_gap: px(2),
        ..default()
    }
}

pub(super) fn countdown(ticks: u16) -> String {
    if ticks == 0 {
        return String::new();
    }
    // At 60 Hz even the last tick must read 0.1s, never 0.0s.
    let tenths = ticks.div_ceil(6);
    format!("{}.{}s", tenths / 10, tenths % 10)
}

pub(super) fn can_pickup_or_practice(visit: &Visit, hero: &Hero) -> bool {
    !visit.in_town() || Visit::entrance(visit.position(hero))
}

pub(super) fn caption(
    slot: usize,
    settings: &Settings,
    hero: &Hero,
    chain: bool,
    stock: u32,
) -> String {
    let key = settings.key_label(BINDINGS[slot]);
    match slot {
        0 => {
            let step = if hero.grounded {
                match hero.combat.swing.as_ref().map(|s| s.kind) {
                    Some(Strike::Light) => 1,
                    Some(Strike::Return) => 2,
                    Some(Strike::Rising) => 3,
                    _ => 0,
                }
            } else {
                hero.combat.air_count
            };
            let hint = match (chain, hero.grounded) {
                (true, _) => "  续",
                (false, false) => "  空",
                _ => "",
            };
            if step > 0 {
                format!("{key}{hint} {step}/3")
            } else {
                format!("{key}{hint}")
            }
        }
        1 if !hero.grounded => format!("{key}  震地"),
        4 if stock > 0 => format!("{key}  ×{stock}"),
        _ => key,
    }
}

pub(super) fn key_size(slot: usize, caption: &str) -> f32 {
    // A rebound key can be considerably wider than J/K/L.
    let units: f32 = caption
        .chars()
        .map(|ch| match ch {
            ' ' => 0.3,
            _ if ch.is_ascii() => 0.62,
            _ => 1.,
        })
        .sum();
    ((WIDTHS[slot] - SLOT_OVERHEAD) as f32 / units.max(1.)).clamp(8., 13.)
}

#[test]
fn air_and_medicine_cues_keep_the_rebound_keys_and_last_cooldown_tick() {
    let mut settings = Settings::default();
    settings.keys[4] = KeyCode::ShiftLeft;
    settings.keys[5] = KeyCode::KeyU;
    settings.keys[6] = KeyCode::KeyI;
    settings.extra[0] = KeyCode::KeyO;
    let mut hero = Hero::default();
    assert_eq!(caption(0, &settings, &hero, false, 0), "U");
    hero.grounded = false;
    hero.combat.air_count = 2;
    assert_eq!(caption(0, &settings, &hero, true, 0), "U  续 2/3");
    assert_eq!(caption(1, &settings, &hero, false, 0), "I  震地");
    assert_eq!(caption(3, &settings, &hero, false, 0), "L Shift");
    assert_eq!(caption(4, &settings, &hero, false, 9900), "O  ×9900");
    settings.extra.swap(1, 3);
    assert_eq!(caption(PICKUP, &settings, &hero, false, 0), "R");
    assert_eq!(caption(RECALL, &settings, &hero, false, 0), "F");
    assert_eq!(countdown(MEDICINE_TICKS), "3.0s");
    assert_eq!(countdown(crate::combat::COOLDOWN.into()), "0.5s");
    assert_eq!(countdown(1), "0.1s");
    assert_eq!(countdown(0), "");
}

#[derive(Component)]
pub(super) struct DisplayArea;

#[derive(Component)]
pub(super) struct ActionStack;

pub(super) type StackFilter = (With<ActionStack>, Without<DisplayArea>);
pub(super) fn fit(
    hall: Option<Res<crate::multiplayer::hall::Hall>>,
    stack: Single<(&mut Node, &mut UiTransform), StackFilter>,
    window: Single<&Window>,
    panels: Res<crate::panels::Panels>,
    menu: Res<crate::settings::Menu>,
    area: Single<(&mut Node, &mut UiTransform), With<DisplayArea>>,
) {
    let (mut node, mut t) = area.into_inner();
    let view = window.resolution.size();
    let unit = scale(view);
    let show = unit > 0. && !panels.blocks() && !menu.blocks_game();
    let display = if show { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    if !show {
        return;
    }
    let size = view / unit;
    let (mut stack, mut transform) = stack.into_inner();
    let bottom = layout::Bottom::new(view, hall.as_ref().map(|h| h.preferred_width()));
    stack.left = px(bottom.bar_center - size.x * 0.5);
    stack.bottom = px(BOTTOM);
    transform.scale = Vec2::splat(bottom.bar_scale);
    // Compensate for Bevy's centre pivot even when a contextual row disappears.
    transform.translation.y = percent(50. * (1. - bottom.bar_scale));
    if (node.width, node.height) != (px(size.x), px(size.y)) {
        node.width = px(size.x);
        node.height = px(size.y);
    }
    t.set_if_neq(UiTransform::from_scale(Vec2::splat(unit)));
}

fn layer() -> Node {
    Node {
        position_type: PositionType::Absolute,
        ..default()
    }
}
fn band(bottom: f32) -> Node {
    Node {
        bottom: px(bottom),
        width: percent(100),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..layer()
    }
}
// Overlay the same bevel on both rows, independently of the action cooldown.
pub(super) fn icon_frame() -> impl Bundle {
    (
        Node {
            width: percent(100),
            height: percent(100),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::End,
            ..layer()
        },
        BorderColor {
            top: Color::srgb_u8(225, 193, 129),
            left: Color::srgb_u8(181, 155, 100),
            bottom: Color::srgb_u8(119, 95, 65),
            right: TRIM,
        },
    )
}

fn trim() -> BackgroundGradient {
    LinearGradient::to_right(vec![
        Color::srgba_u8(18, 63, 67, 248).into(),
        Color::srgba_u8(6, 25, 33, 235).into(),
    ])
    .into()
}
fn gem(ui: &mut ChildSpawnerCommands, size: f32, color: Color) {
    ui.spawn((
        Node {
            width: px(size),
            height: px(size),
            ..default()
        },
        UiTransform::from_rotation(Rot2::degrees(45.)),
        BackgroundColor(color),
    ));
}
fn meter(ui: &mut ChildSpawnerCommands, role: Meter, height: f32, color: Color) {
    ui.spawn((
        Node {
            width: percent(100),
            height: px(height),
            ..default()
        },
        BackgroundColor(DEEP),
    ))
    .with_child((
        role,
        Node {
            width: percent(0),
            height: percent(100),
            ..default()
        },
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
            color.with_alpha(0.62).into(),
            color.into(),
        ]))]),
    ));
}

pub(super) fn spawn(cmd: &mut Commands, ink: &Ink, icons: &Emblems, images: &mut Assets<Image>) {
    cmd.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
        FocusPolicy::Pass,
    ))
    .with_children(|root| {
        root.spawn((
            DisplayArea,
            Node {
                flex_shrink: 0.,
                ..default()
            },
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ))
        .with_children(|ui| build(ui, ink, icons, images));
    });
}
fn build(ui: &mut ChildSpawnerCommands, ink: &Ink, icons: &Emblems, images: &mut Assets<Image>) {
    crate::compass::setup(ui, ink.body.clone());
    super::duel::spawn(ui, ink);
    let label = |size: f32, color: Color| {
        (
            Text::default(),
            TextColor(color),
            TextFont::from_font_size(size).with_font(ink.body.clone()),
            TextLayout::no_wrap(),
        )
    };
    let card = || Node {
        padding: UiRect::axes(px(12), px(6)),
        border: UiRect::horizontal(px(2)),
        ..default()
    };
    let mut portrait = ImageNode::new(ink.dawn.clone()).with_mode(NodeImageMode::Stretch);
    portrait.rect = Some(Rect::new(1091., 186., 1409., 504.));
    ui.spawn((
        Node {
            left: px(14),
            top: px(12),
            width: px(266),
            height: px(70),
            align_items: AlignItems::Center,
            padding: UiRect::axes(px(5), Val::ZERO),
            border: UiRect::all(px(1)),
            column_gap: px(10),
            ..layer()
        },
        BorderColor::all(TRIM),
        trim(),
    ))
    .with_children(|ui| {
        ui.spawn((
            portrait,
            Node {
                width: px(58),
                height: px(58),
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(GOLD),
        ));
        ui.spawn(Node {
            width: px(178),
            row_gap: px(5),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|ui| {
            ui.spawn((Field::Name, label(16., PAPER)));
            meter(ui, Meter::Life, 7., JADE);
            ui.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|ui| {
                ui.spawn((Field::Level, label(13., GOLD)));
                ui.spawn((Field::Life, label(14., JADE)));
            });
        });
    });
    ui.spawn((
        Fps,
        bevy::ui::RelativeCursorPosition::default(),
        Node {
            left: px(14),
            top: px(86),
            padding: UiRect::axes(px(8), px(3)),
            ..layer()
        },
        BackgroundColor(INK),
        label(13., PAPER),
    ))
    .insert(Text::new("-- FPS"));
    ui.spawn(Node {
        top: px(12),
        bottom: Val::Auto,
        ..band(0.)
    })
    .with_children(|ui| {
        ui.spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(13),
                padding: UiRect::axes(px(17), px(7)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(TRIM),
        ))
        .with_children(|ui| {
            gem(ui, 5., GOLD);
            ui.spawn((
                Field::Action,
                crate::panels::ChallengeButton,
                RelativeCursorPosition::default(),
                label(16., PAPER),
            ));
            gem(ui, 5., GOLD);
        });
    });
    ui.spawn(Node {
        top: percent(23),
        bottom: Val::Auto,
        ..band(0.)
    })
    .with_child((
        Field::Result,
        card(),
        trim(),
        BorderColor::all(GOLD),
        label(19., GOLD),
    ));
    ui.spawn((
        Field::History,
        Node {
            left: px(14),
            bottom: px(BOTTOM + 2 * ROW_HEIGHT + XP_HEIGHT + 6),
            ..layer_with_padding()
        },
        trim(),
        BorderColor::all(JADE),
        label(13., PAPER),
    ));
    let pickup = images.add(icons::pickup());
    let actions = |ui: &mut ChildSpawnerCommands| {
        ui.spawn(framed_row()).with_children(|ui| {
            // The last two cached emblems are reserved for aerial attacks.
            let [first, second, third, jump, medicine, recall, ..] = &icons.0[0];
            let actions = [first, second, third, jump, medicine, &pickup, recall];
            for (i, icon) in actions.into_iter().enumerate() {
                if i == 3 {
                    gem(ui, GEM as f32, GOLD);
                }
                let mut button = ui.spawn((Slot(i), slot(WIDTHS[i])));
                if matches!(i, PICKUP | RECALL) {
                    button.insert(RelativeCursorPosition::default());
                }
                button.with_children(|ui| {
                    ui.spawn((Symbol(i), slot_icon(icon.clone())))
                        .with_children(|ui| {
                            // The opaque miniature sits under its radial wipe. Keep
                            // the countdown above both, clear of the binding and name.
                            ui.spawn((Shade(i), icon_frame(), mask(0.))).with_child((
                                Field::Countdown(i),
                                Node {
                                    padding: UiRect::horizontal(px(3)),
                                    margin: UiRect::bottom(px(2)),
                                    ..default()
                                },
                                BackgroundColor(INK),
                                label(13., PAPER),
                            ));
                        });
                    ui.spawn(slot_labels()).with_children(|ui| {
                        ui.spawn((Field::Key(i), label(13., GOLD)));
                        ui.spawn((Field::Skill(i), label(14., PAPER)));
                    });
                });
            }
        });
    };
    ui.spawn((
        ActionStack,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..band(f32::from(BOTTOM))
        },
    ))
    .with_children(|ui| {
        // Contextual messages follow the stack as rows appear and disappear.
        ui.spawn(Node {
            width: px(270),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|ui| {
            ui.spawn((
                Field::Recall,
                card(),
                trim(),
                BorderColor::all(JADE),
                label(16., PAPER),
            ));
            ui.spawn((
                Meter::Recall,
                Node {
                    height: px(4),
                    ..default()
                },
                BackgroundColor(GOLD),
            ));
        });
        ui.spawn((
            Field::Guide,
            card(),
            BackgroundColor(INK),
            BorderColor::all(GOLD),
            label(14., PAPER),
        ));
        ui.spawn(Node {
            width: px(bar_width()),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|ui| {
            actions(ui);
            ui.spawn((
                Node {
                    width: percent(100),
                    height: px(XP_HEIGHT),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(DEEP),
            ))
            .with_children(|ui| {
                ui.spawn((
                    Node {
                        bottom: px(0),
                        height: px(2),
                        width: percent(100),
                        ..layer()
                    },
                    BackgroundColor(LINE),
                ));
                ui.spawn((
                    Meter::Xp,
                    Node {
                        left: px(0),
                        border: UiRect::bottom(px(2)),
                        height: percent(100),
                        ..layer()
                    },
                    BackgroundGradient::from(LinearGradient::to_right(vec![
                        Color::srgb_u8(111, 70, 28).into(),
                        Color::srgb_u8(191, 132, 46).into(),
                    ])),
                    BorderColor::all(GOLD),
                ));
                for mark in [10, 20, 30, 40, 60, 70, 80, 90] {
                    ui.spawn((
                        Node {
                            left: percent(mark),
                            bottom: px(0),
                            width: px(1),
                            height: px(5),
                            ..layer()
                        },
                        BackgroundColor(TRIM),
                    ));
                }
                ui.spawn((
                    Field::Xp,
                    label(12., PAPER),
                    TextShadow {
                        offset: Vec2::ONE,
                        color: INK,
                    },
                ));
            });
            shortcuts::spawn(ui, ink, images);
        });
    });
}
fn layer_with_padding() -> Node {
    Node {
        padding: UiRect::axes(px(10), px(5)),
        border: UiRect::left(px(2)),
        ..layer()
    }
}

#[test]
fn action_and_shortcut_rows_share_slot_height_art_size_and_gradient() {
    let mut app = App::new();
    app.add_systems(Startup, |mut cmd: Commands| {
        let ink = Ink {
            body: default(),
            serif: default(),
            dawn: default(),
            size: vec2(1600., 960.),
        };
        spawn(&mut cmd, &ink, &Emblems(default()), &mut Assets::default());
    });
    app.update();
    let world = app.world_mut();
    let mut buttons = world.query_filtered::<(&Node, &BackgroundGradient, &Children), Or<(With<Slot>, With<shortcuts::Shortcut>)>>();
    let mut count = 0;
    let gradient = trim();
    for (button, background, children) in buttons.iter(world) {
        assert_eq!(button.height, px(50));
        assert_eq!(background, &gradient);
        let image = children
            .iter()
            .find(|&child| world.get::<ImageNode>(child).is_some())
            .unwrap();
        let icon = world.get::<Node>(image).unwrap();
        assert_eq!((icon.width, icon.height), (px(42), px(42)));
        count += 1;
    }
    assert_eq!(count, 7 + 9); // 回镇 replaces 交互 in the court.
    let mut clickable = world.query_filtered::<&Slot, With<RelativeCursorPosition>>();
    let mut slots: Vec<_> = clickable.iter(world).map(|slot| slot.0).collect();
    slots.sort_unstable();
    assert_eq!(slots, [5, 6]);
}
