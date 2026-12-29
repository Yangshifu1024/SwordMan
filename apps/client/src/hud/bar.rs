//! The always-on display uses a single logical coordinate system.
use super::*;
use bevy::ui::{FocusPolicy, RelativeCursorPosition};

const TRIM: Color = Color::srgb_u8(159, 132, 86);
pub(super) const LINE: Color = Color::srgb_u8(62, 108, 108);
const DEEP: Color = Color::srgb_u8(5, 23, 30);
pub(super) const PICKUP: usize = 5;
pub(super) const RECALL: usize = 6;
const WIDTHS: [u16; 7] = [112, 112, 112, 105, 106, 78, 92];
pub(super) const BINDINGS: [usize; 7] = [5, 6, 7, 4, 8, 11, 9];
const ICON: u16 = 36;
const SMALL: u16 = 30;
const SLOT_HEIGHT: u16 = 46;
const SLOT_PADDING: u16 = 2;
const LABEL_GAP: u16 = 2;
const SLOT_OVERHEAD: u16 = ICON + 2 * (SLOT_PADDING + EDGE) + LABEL_GAP;
const GAP: u16 = 4;
const GEM: u16 = 6;
const INSET: u16 = 5;
const EDGE: u16 = 1;
const ROW_HEIGHT: u16 = SLOT_HEIGHT + 2 * (INSET + EDGE);
const XP_HEIGHT: u16 = 17;
pub(super) const ACTION_HEIGHT: u16 = ROW_HEIGHT + XP_HEIGHT;
const BOTTOM: u16 = 8;
pub(super) const SHORTCUT_LABEL_WIDTH: u16 = 31;

// 主招居中，两侧各一组辅助动作。保留动作编号，鼠标操作和键位绑定共用原索引。
const ORDER: [usize; 7] = [3, 4, 0, 1, 2, PICKUP, RECALL];

pub(super) fn bar_width() -> u16 {
    WIDTHS.iter().sum::<u16>() + GAP * 8 + 2 * GEM + 2 * (INSET + EDGE)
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

fn slot(width: u16, height: u16) -> impl Bundle {
    (
        Node {
            flex_basis: px(width),
            min_width: px(width),
            flex_grow: 1.,
            height: px(height),
            border_radius: BorderRadius::all(px(5)),
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(SLOT_PADDING)),
            justify_content: JustifyContent::Center,
            column_gap: px(LABEL_GAP),
            border: UiRect::all(px(EDGE)),
            overflow: Overflow::clip(),
            ..default()
        },
        BorderColor::all(LINE),
        trim(),
    )
}

pub(super) fn shortcut_slot(corner: bool) -> impl Bundle {
    let offset = if corner {
        px(layout::PAD - 1.)
    } else {
        Val::Auto
    };
    (
        Node {
            position_type: if corner {
                PositionType::Absolute
            } else {
                PositionType::Relative
            },
            right: offset,
            bottom: offset,
            width: if corner { px(layout::TILE) } else { Val::Auto },
            flex_basis: px(0),
            min_width: px(0),
            flex_grow: 1.,
            height: px(layout::TILE_HEIGHT),
            overflow: Overflow::clip(),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: px(4),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BorderColor::all(LINE),
        BackgroundColor(Color::srgba_u8(11, 39, 48, 236)),
    )
}

pub(super) fn nav_frame(online: bool) -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            right: px(layout::MARGIN),
            bottom: px(layout::BASE),
            width: px(layout::dock_width(online)),
            height: px(layout::dock_height(online)),
            padding: UiRect::all(px(layout::PAD - 1.)),
            column_gap: px(layout::GUTTER),
            align_items: AlignItems::Start,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BorderColor::all(TRIM),
        BackgroundColor(INK),
    )
}

pub(super) fn slot_icon(icon: Handle<Image>, size: u16) -> impl Bundle {
    (
        ImageNode::new(icon).with_mode(NodeImageMode::Stretch),
        Node {
            width: px(size),
            height: px(size),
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
    let key = settings.key_text(BINDINGS[slot]);
    match slot {
        0 => {
            let step = if let Some(draw) = hero
                .combat
                .bow
                .as_ref()
                .and_then(|b| b.draw)
                .filter(|d| d.kind.slot() == 0)
            {
                usize::from(draw.segment) + 1
            } else if hero.grounded {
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
            } else if !hint.is_empty() {
                format!("{key}{hint}")
            } else {
                key.into_owned()
            }
        }
        1 if !hero.grounded && hero.combat.bow.is_none() => format!("{key}  震地"),
        4 if stock > 0 => format!("{key}  ×{stock}"),
        _ => key.into_owned(),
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
    let left = px(bottom.bar_center - size.x * 0.5);
    if stack.left != left {
        stack.left = left;
    }
    if stack.bottom != px(BOTTOM) {
        stack.bottom = px(BOTTOM);
    }
    let bar_scale = bottom.bar_scale;
    let mut next_transform = *transform;
    next_transform.scale = Vec2::splat(bar_scale);
    // Compensate for Bevy's centre pivot even when a contextual row disappears.
    next_transform.translation.y = percent(50. * (1. - bar_scale));
    transform.set_if_neq(next_transform);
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

pub(super) fn spawn(
    cmd: &mut Commands,
    ink: &Ink,
    icons: &Emblems,
    images: &mut Assets<Image>,
    online: bool,
) {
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
        .with_children(|ui| build(ui, ink, icons, images, online));
    });
}
fn build(
    ui: &mut ChildSpawnerCommands,
    ink: &Ink,
    icons: &Emblems,
    images: &mut Assets<Image>,
    online: bool,
) {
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
    ui.spawn((
        Node {
            left: px(14),
            top: px(12),
            width: px(216),
            height: px(76),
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
        ui.spawn(Node {
            width: px(196),
            row_gap: px(5),
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|ui| {
            ui.spawn(Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            })
            .with_children(|ui| {
                ui.spawn((Field::Name, label(17., PAPER)));
                ui.spawn((
                    Field::School,
                    label(13., GOLD),
                    Node {
                        padding: UiRect::horizontal(px(6)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb_u8(104, 49, 34)),
                ));
            });
            meter(ui, Meter::Life, 10., JADE);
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
    ui.spawn(Node {
        left: px(14),
        top: px(92),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::FlexStart,
        row_gap: px(4),
        ..layer()
    })
    .with_children(|col| {
        col.spawn((
            Fps,
            bevy::ui::RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(8), px(3)),
                ..default()
            },
            BackgroundColor(INK),
            label(13., PAPER),
        ))
        .insert(Text::new("-- FPS"));
        col.spawn((
            Field::SaveError,
            Node {
                display: Display::None,
                padding: UiRect::axes(px(8), px(4)),
                border: UiRect::left(px(2)),
                ..default()
            },
            BackgroundColor(INK),
            BorderColor::all(RED),
            label(13., RED),
        ));
    });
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
            bottom: px(BOTTOM + ACTION_HEIGHT + 6),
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
            for i in ORDER {
                let icon = actions[i];
                if i == 0 || i == PICKUP {
                    gem(ui, GEM as f32, GOLD);
                }
                let main = i < 3;
                ui.spawn((
                    Slot(i),
                    Rebind(BINDINGS[i]),
                    slot(WIDTHS[i], if main { SLOT_HEIGHT } else { 42 }),
                    RelativeCursorPosition::default(),
                ))
                .with_children(|ui| {
                    ui.spawn((
                        Symbol(i),
                        slot_icon(icon.clone(), if main { ICON } else { SMALL }),
                    ))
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
                        ui.spawn((
                            Field::Key(i),
                            label(13., GOLD),
                            Node {
                                border_radius: BorderRadius::all(px(3)),
                                min_width: px(15),
                                padding: UiRect::horizontal(px(3)),
                                ..default()
                            },
                            BackgroundColor(DEEP),
                        ));
                        ui.spawn((Field::Skill(i), label(if main { 15. } else { 14. }, PAPER)));
                    });
                    if main {
                        ui.spawn((
                            Node {
                                height: px(3),
                                left: px(3),
                                right: px(3),
                                bottom: px(0),
                                ..layer()
                            },
                            BackgroundColor(DEEP),
                        ))
                        .with_child((
                            Meter::Skill(i),
                            Node {
                                height: percent(100),
                                ..default()
                            },
                            BackgroundColor([JADE, GOLD, Color::srgb_u8(176, 171, 255)][i]),
                        ));
                    }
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
        ui.spawn((
            Field::Tip,
            card(),
            BackgroundColor(INK),
            BorderColor::all(JADE),
            label(15., PAPER),
        ));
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
            shortcuts::Prompt,
            RelativeCursorPosition::default(),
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
        });
    });
    shortcuts::spawn(ui, ink, images, online);
}
fn layer_with_padding() -> Node {
    Node {
        padding: UiRect::axes(px(10), px(5)),
        border: UiRect::left(px(2)),
        ..layer()
    }
}

#[cfg(test)]
mod tests;
