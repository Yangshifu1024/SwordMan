//! Visual layout for the 2D launcher on the 1344 x 756 design reference.
//! Strictly follows the "ink left, painting right" composition of login.html.
use super::{Control, Launcher, NoticeTone, UpdatePhase};
use crate::{
    hud,
    login::ui::{at, button_face, diamond, label, unit},
    updater::{self, LaunchMode, UpdateDelivery},
};
use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

const PAPER: Color = Color::srgb_u8(255, 241, 212);
const GOLD: Color = Color::srgb_u8(243, 197, 125);
const GOLD_SOFT: Color = Color::srgb_u8(248, 212, 153);
const JADE: Color = Color::srgb_u8(144, 234, 213);
const MUTED: Color = Color::srgb_u8(189, 211, 203);
const ALERT: Color = Color::srgb_u8(255, 179, 138);
const ALERT_SUB: Color = Color::srgb_u8(255, 211, 186);
const INK: Color = Color::srgb_u8(18, 39, 44);
const BRONZE: Color = Color::srgb_u8(129, 84, 43);
const CARD_IDLE_BG: Color = Color::srgba_u8(6, 28, 38, 214);
const CARD_IDLE_EDGE: Color = Color::srgba_u8(107, 142, 143, 173);
const CARD_HOVER_BG: Color = Color::srgba_u8(12, 52, 58, 232);
const CARD_SEL_BG: Color = Color::srgba_u8(16, 78, 80, 240);
const CARD_WARN_BG: Color = Color::srgba_u8(46, 31, 30, 237);
const UPDATE_BG: Color = Color::srgba_u8(6, 27, 36, 236);
const UPDATE_EDGE: Color = Color::srgba_u8(243, 197, 125, 118);
const UPDATE_WARN_EDGE: Color = Color::srgba_u8(255, 179, 138, 128);
const SEC_BTN_BG: Color = Color::srgba_u8(12, 42, 50, 235);
const SEC_BTN_EDGE: Color = Color::srgba_u8(144, 234, 213, 108);
const SKIP_BTN_BG: Color = Color::srgba_u8(12, 38, 46, 178);
const SKIP_BTN_EDGE: Color = Color::srgba_u8(189, 211, 203, 72);

#[derive(Component)]
pub(super) struct Backdrop(Vec2);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum UiPart {
    ModeDiamond(LaunchMode),
    ModeBadge(LaunchMode),
    StartKeyBadge,
    UpdateCard,
    UpdateDiamond,
    UpdateActionsRow,
    ProgressTrack,
    ProgressFill,
    FooterSwitchHint,
    FooterCheckDot,
}

#[derive(Component)]
pub(super) enum DynamicText {
    ModeTitle(LaunchMode),
    ModeBadge(LaunchMode),
    ModeSub(LaunchMode),
    ModeHint,
    StartLabel,
    UpdateHeading,
    UpdateSummary,
    UpdateReason,
    UpdateAutoLabel,
    OpenDownloadLabel,
    ProgressText,
    FooterStatus,
}

fn font_style(source: &FontSource, size: f32) -> TextFont {
    TextFont {
        font: source.clone(),
        font_size: FontSize::VMin(size / 7.56),
        ..default()
    }
}

fn wrapped_label(
    value: &str,
    source: &FontSource,
    size: f32,
    color: Color,
    max_width: f32,
) -> impl Bundle {
    (
        Text::new(value),
        font_style(source, size),
        TextColor(color),
        TextLayout::linebreak(LineBreak::WordOrCharacter),
        Node {
            max_width: unit(max_width),
            ..default()
        },
        FocusPolicy::Pass,
        Pickable::IGNORE,
    )
}

fn spawn_mode_card(
    parent: &mut ChildSpawnerCommands,
    mode: LaunchMode,
    control: Control,
    title: &str,
    subtitle: &str,
    body: &FontSource,
) {
    parent
        .spawn((
            control,
            RelativeCursorPosition::default(),
            Node {
                width: unit(220.),
                height: unit(84.),
                padding: UiRect::axes(unit(16.), unit(14.)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect {
                    left: unit(2.),
                    ..UiRect::all(unit(1.))
                },
                ..default()
            },
            BackgroundColor(CARD_IDLE_BG),
            BorderColor::all(CARD_IDLE_EDGE),
        ))
        .with_children(|card| {
            card.spawn((
                Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ))
            .with_children(|top| {
                top.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: unit(7.),
                        ..default()
                    },
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_children(|left| {
                    left.spawn((
                        UiPart::ModeDiamond(mode),
                        Node {
                            width: unit(8.),
                            height: unit(8.),
                            display: Display::None,
                            ..default()
                        },
                        UiTransform::from_rotation(Rot2::degrees(45.)),
                        BackgroundColor(GOLD),
                        Pickable::IGNORE,
                        FocusPolicy::Pass,
                    ));
                    left.spawn((
                        DynamicText::ModeTitle(mode),
                        label(title, body, 19.5, PAPER),
                    ));
                });
                top.spawn((
                    UiPart::ModeBadge(mode),
                    Node {
                        padding: UiRect::axes(unit(6.), unit(3.)),
                        border: UiRect::all(unit(1.)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(5, 22, 30, 140)),
                    BorderColor::all(Color::srgba_u8(189, 211, 203, 87)),
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_child((DynamicText::ModeBadge(mode), label("", body, 11.5, MUTED)));
            });
            card.spawn((
                DynamicText::ModeSub(mode),
                label(subtitle, body, 13., MUTED),
            ));
        });
}

fn spawn_action_button(
    parent: &mut ChildSpawnerCommands,
    control: Control,
    text_kind: Option<DynamicText>,
    default_text: &str,
    font: &FontSource,
    primary: bool,
) {
    let (bg, edge, fg) = if primary {
        (GOLD, PAPER, INK)
    } else {
        (SEC_BTN_BG, SEC_BTN_EDGE, JADE)
    };
    parent
        .spawn((
            control,
            RelativeCursorPosition::default(),
            Node {
                height: unit(34.),
                padding: UiRect::horizontal(unit(14.)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(unit(1.)),
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(edge),
        ))
        .with_children(|b| {
            if let Some(kind) = text_kind {
                b.spawn((kind, label(default_text, font, 13.5, fg)));
            } else {
                b.spawn(label(default_text, font, 13.5, fg));
            }
        });
}

pub(super) fn spawn(
    mut cmd: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
) {
    cmd.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera));
    let body_handle = hud::body_font()
        .map(|b| fonts.add(Font::from_bytes(b)))
        .unwrap_or_default();
    let serif_handle = hud::serif_font()
        .map(|b| fonts.add(Font::from_bytes(b)))
        .unwrap_or_else(|| body_handle.clone());
    let body = FontSource::Handle(body_handle);
    let serif = FontSource::Handle(serif_handle);
    let dawn = hud::dawn_image();
    let dawn_size = dawn.size().as_vec2();
    let dawn_handle = images.add(dawn);
    let button_tex = images.add(button_face());

    cmd.spawn((
        Backdrop(dawn_size),
        ImageNode::new(dawn_handle).with_mode(NodeImageMode::Stretch),
        BackgroundColor(Color::srgb_u8(7, 27, 41)),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            ..default()
        },
    ))
    .with_children(|root| {
        // Ink wash gradient limited to the left side so Kestrel and Qingmo town stay unobstructed.
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundGradient(vec![
                Gradient::Linear(LinearGradient::to_right(vec![
                    ColorStop::percent(Color::srgba_u8(3, 19, 31, 210), 0.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 158), 38.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 0), 62.),
                ])),
                Gradient::Linear(LinearGradient::to_top(vec![
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 122), 0.),
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 0), 22.),
                ])),
            ]),
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ));

        // Left primary interactive column (452 px on the 1344 x 756 reference canvas).
        root.spawn((
            Node {
                width: unit(452.),
                margin: UiRect::left(vw(8.)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ))
        .with_children(|col| {
            // 1. Ceremonial header with emblem, title, seal, and diamond divider.
            col.spawn((
                Node {
                    width: unit(452.),
                    height: unit(172.),
                    ..default()
                },
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ))
            .with_children(|head| {
                diamond(head, 20., 20., 27., GOLD, Color::NONE);
                diamond(head, 20., 20., 21., JADE, Color::srgb_u8(21, 88, 83));
                head.spawn((at(18., 2., 4., 24.), BackgroundColor(PAPER)));
                head.spawn((at(9., 22., 22., 3.), BackgroundColor(GOLD)));
                head.spawn((at(18., 23., 4., 16.), BackgroundColor(GOLD)));
                diamond(head, 20., 24., 6., GOLD, Color::srgb_u8(228, 89, 53));
                head.spawn(at(52., 0., 360., 40.)).with_child(label(
                    "青 墨 行  ·  千 丝 引",
                    &serif,
                    18.5,
                    GOLD,
                ));

                head.spawn(at(0., 50., 312., 94.)).with_child((
                    label("江湖启程", &serif, 70., PAPER),
                    TextShadow {
                        offset: vec2(0.55, 0.),
                        color: PAPER,
                    },
                ));
                head.spawn((
                    Node {
                        border: UiRect::all(unit(1.5)),
                        border_radius: BorderRadius::all(unit(3.)),
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        row_gap: unit(1.),
                        ..at(306., 75., 30., 52.)
                    },
                    UiTransform::from_rotation(Rot2::degrees(4.)),
                    BorderColor::all(Color::srgb_u8(246, 150, 98)),
                    BackgroundColor(Color::srgb_u8(185, 69, 43)),
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_children(|seal| {
                    seal.spawn(label("青", &serif, 15.5, PAPER));
                    seal.spawn(label("墨", &serif, 15.5, PAPER));
                });

                head.spawn((
                    Node {
                        min_height: px(1.),
                        ..at(0., 160., 46., 1.5)
                    },
                    BackgroundColor(GOLD),
                ));
                diamond(
                    head,
                    59.,
                    160.,
                    12.,
                    Color::srgba_u8(243, 197, 125, 118),
                    Color::NONE,
                );
                diamond(head, 59., 160., 6., GOLD, Color::NONE);
                head.spawn((
                    Node {
                        min_height: px(1.),
                        ..at(72., 160., 380., 1.5)
                    },
                    BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
                        Color::srgba_u8(243, 197, 125, 230).into(),
                        Color::srgba_u8(243, 197, 125, 15).into(),
                    ]))]),
                ));
            });

            // 2. Symmetric mode selection cards.
            col.spawn((
                Node {
                    width: percent(100),
                    margin: UiRect::top(unit(16.)),
                    column_gap: unit(12.),
                    ..default()
                },
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ))
            .with_children(|row| {
                spawn_mode_card(
                    row,
                    LaunchMode::Offline,
                    Control::Offline,
                    "单机江湖",
                    "本地存档 · 四城十七野",
                    &body,
                );
                spawn_mode_card(
                    row,
                    LaunchMode::Online,
                    Control::Online,
                    "联网江湖",
                    "多人同服 · 组队与交易",
                    &body,
                );
            });

            // 3. Mode explanation / dynamic notice line.
            col.spawn((
                Node {
                    width: percent(100),
                    min_height: unit(20.),
                    margin: UiRect::top(unit(12.)),
                    ..default()
                },
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ))
            .with_child((
                DynamicText::ModeHint,
                wrapped_label("", &body, 13.5, MUTED, 452.),
            ));

            // 4. Pure octagonal beveled gold primary button (zero border/padding on ImageNode).
            col.spawn((
                Control::Start,
                RelativeCursorPosition::default(),
                ImageNode::new(button_tex).with_mode(NodeImageMode::Stretch),
                Node {
                    width: unit(452.),
                    height: unit(58.),
                    margin: UiRect::top(unit(14.)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|btn| {
                diamond(btn, 26., 29., 7., BRONZE, Color::NONE);
                diamond(btn, 426., 29., 7., BRONZE, Color::NONE);
                btn.spawn((
                    DynamicText::StartLabel,
                    label("踏 入 江 湖", &serif, 22., INK),
                    TextShadow {
                        offset: vec2(0.45, 0.),
                        color: INK,
                    },
                ));
                btn.spawn((
                    UiPart::StartKeyBadge,
                    Node {
                        position_type: PositionType::Absolute,
                        right: unit(48.),
                        padding: UiRect::axes(unit(6.), unit(3.)),
                        border: UiRect::all(unit(1.)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(255, 241, 212, 90)),
                    BorderColor::all(Color::srgba_u8(115, 80, 50, 115)),
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_child(label(
                    "Enter",
                    &body,
                    11.5,
                    Color::srgb_u8(90, 60, 34),
                ));
            });

            // 5. On-demand update card (hidden when up to date / checking / idle error).
            col.spawn((
                UiPart::UpdateCard,
                Node {
                    display: Display::None,
                    width: unit(452.),
                    margin: UiRect::top(unit(16.)),
                    padding: UiRect::axes(unit(18.), unit(14.)),
                    flex_direction: FlexDirection::Column,
                    row_gap: unit(9.),
                    border: UiRect {
                        left: unit(3.5),
                        ..UiRect::all(unit(1.))
                    },
                    ..default()
                },
                BackgroundColor(UPDATE_BG),
                BorderColor::all(UPDATE_EDGE),
            ))
            .with_children(|card| {
                card.spawn((
                    Node {
                        width: percent(100),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        column_gap: unit(12.),
                        ..default()
                    },
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_children(|top| {
                    top.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: unit(8.),
                            ..default()
                        },
                        Pickable::IGNORE,
                        FocusPolicy::Pass,
                    ))
                    .with_children(|left| {
                        left.spawn((
                            UiPart::UpdateDiamond,
                            Node {
                                width: unit(7.),
                                height: unit(7.),
                                ..default()
                            },
                            UiTransform::from_rotation(Rot2::degrees(45.)),
                            BackgroundColor(GOLD),
                            Pickable::IGNORE,
                            FocusPolicy::Pass,
                        ));
                        left.spawn((DynamicText::UpdateHeading, label("", &body, 15.5, GOLD)));
                    });
                    top.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: unit(8.),
                            ..default()
                        },
                        Pickable::IGNORE,
                        FocusPolicy::Pass,
                    ))
                    .with_children(|right| {
                        right.spawn((DynamicText::ProgressText, label("", &body, 14.5, JADE)));
                        right
                            .spawn((
                                Control::Skip,
                                RelativeCursorPosition::default(),
                                Node {
                                    padding: UiRect::axes(unit(8.), unit(4.)),
                                    border: UiRect::all(unit(1.)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(SKIP_BTN_BG),
                                BorderColor::all(SKIP_BTN_EDGE),
                            ))
                            .with_child(label("跳过此版", &body, 12.5, MUTED));
                    });
                });

                card.spawn((
                    DynamicText::UpdateSummary,
                    wrapped_label("", &body, 13., MUTED, 412.),
                ));
                card.spawn((
                    DynamicText::UpdateReason,
                    wrapped_label("", &body, 12.5, ALERT, 412.),
                ));

                card.spawn((
                    UiPart::ProgressTrack,
                    Node {
                        display: Display::None,
                        width: percent(100),
                        height: unit(9.),
                        min_height: px(8.),
                        border: UiRect::all(px(1.)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba_u8(16, 44, 52, 240)),
                    BorderColor::all(Color::srgba_u8(243, 197, 125, 112)),
                ))
                .with_child((
                    UiPart::ProgressFill,
                    Node {
                        width: percent(0),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
                        JADE.into(),
                        GOLD.into(),
                    ]))]),
                ));

                card.spawn((
                    UiPart::UpdateActionsRow,
                    Node {
                        width: percent(100),
                        margin: UiRect::top(unit(2.)),
                        column_gap: unit(10.),
                        row_gap: unit(8.),
                        flex_wrap: FlexWrap::Wrap,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_children(|actions| {
                    spawn_action_button(
                        actions,
                        Control::UpdateAuto,
                        Some(DynamicText::UpdateAutoLabel),
                        "立即更新",
                        &body,
                        true,
                    );
                    spawn_action_button(
                        actions,
                        Control::OpenDownload,
                        Some(DynamicText::OpenDownloadLabel),
                        "下载安装包",
                        &body,
                        true,
                    );
                    spawn_action_button(
                        actions,
                        Control::OpenHomepage,
                        None,
                        "官网下载页",
                        &body,
                        false,
                    );
                    spawn_action_button(actions, Control::CopyLink, None, "复制链接", &body, false);
                });
            });

            // 6. Minimal footer bar.
            col.spawn((
                Node {
                    width: unit(452.),
                    margin: UiRect::top(unit(18.)),
                    padding: UiRect::top(unit(11.)),
                    border: UiRect::top(px(1.)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(Color::srgba_u8(243, 197, 125, 62)),
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ))
            .with_children(|bar| {
                bar.spawn((DynamicText::FooterStatus, label("", &body, 12.5, MUTED)));
                bar.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: unit(9.),
                        ..default()
                    },
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ))
                .with_children(|links| {
                    links
                        .spawn((
                            UiPart::FooterSwitchHint,
                            Node {
                                align_items: AlignItems::Center,
                                column_gap: unit(9.),
                                ..default()
                            },
                            Pickable::IGNORE,
                            FocusPolicy::Pass,
                        ))
                        .with_children(|sw| {
                            sw.spawn(label("← → 切换", &body, 12.5, MUTED));
                            sw.spawn(label("·", &body, 12.5, Color::srgba_u8(189, 211, 203, 115)));
                        });
                    links
                        .spawn((
                            Control::CheckNow,
                            RelativeCursorPosition::default(),
                            Node {
                                padding: UiRect::axes(unit(2.), unit(2.)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                        ))
                        .with_child(label("检查更新", &body, 12.5, JADE));
                    links.spawn((
                        UiPart::FooterCheckDot,
                        label("·", &body, 12.5, Color::srgba_u8(189, 211, 203, 115)),
                    ));
                    links
                        .spawn((
                            Control::Quit,
                            RelativeCursorPosition::default(),
                            Node {
                                padding: UiRect::axes(unit(2.), unit(2.)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(Color::NONE),
                        ))
                        .with_child(label("退出 Esc", &body, 12.5, MUTED));
                });
            });
        });

        // Bottom-right cliff inscription echoing first-visit.png.
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                right: unit(48.),
                bottom: unit(32.),
                align_items: AlignItems::Center,
                column_gap: unit(12.),
                ..default()
            },
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ))
        .with_children(|ins| {
            ins.spawn((
                label("千 丝 引", &serif, 13., GOLD_SOFT),
                TextShadow {
                    offset: vec2(0., 2.),
                    color: Color::srgba_u8(4, 22, 30, 230),
                },
            ));
            ins.spawn((
                Node {
                    width: unit(6.),
                    height: unit(6.),
                    ..default()
                },
                UiTransform::from_rotation(Rot2::degrees(45.)),
                BackgroundColor(GOLD),
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ));
            ins.spawn((
                label("青 墨 镇", &serif, 18., PAPER),
                TextShadow {
                    offset: vec2(0., 2.),
                    color: Color::srgba_u8(4, 22, 30, 230),
                },
            ));
        });
    });
}

type ButtonQueryItem<'w> = (
    &'w Control,
    &'w RelativeCursorPosition,
    &'w mut Node,
    &'w mut BackgroundColor,
    &'w mut BorderColor,
    Option<&'w mut ImageNode>,
    &'w Children,
);

type PartQueryItem<'w> = (
    &'w UiPart,
    &'w mut Node,
    Option<&'w mut BackgroundColor>,
    Option<&'w mut BorderColor>,
);

type DynamicTextItem<'w> = (
    &'w DynamicText,
    &'w mut Text,
    &'w mut TextColor,
    &'w mut Node,
);

type ButtonFilter = (Without<Backdrop>, Without<UiPart>, Without<DynamicText>);
type PartFilter = (Without<Control>, Without<DynamicText>);
type TextFilter = (Without<Control>, Without<UiPart>);
type PlainLabelFilter = (Without<DynamicText>, Without<Control>, Without<UiPart>);

#[derive(SystemParam)]
pub(super) struct LauncherUi<'w, 's> {
    backdrop: Single<'w, 's, (&'static Backdrop, &'static mut ImageNode), Without<Control>>,
    buttons: Query<'w, 's, ButtonQueryItem<'static>, ButtonFilter>,
    parts: Query<'w, 's, PartQueryItem<'static>, PartFilter>,
    texts: Query<'w, 's, DynamicTextItem<'static>, TextFilter>,
    plain_labels: Query<'w, 's, &'static mut TextColor, PlainLabelFilter>,
}

fn mode_card_border(left: f32) -> UiRect {
    UiRect {
        left: unit(left),
        ..UiRect::all(unit(1.))
    }
}

pub(super) fn draw(launcher: Res<Launcher>, window: Single<&Window>, mut ui: LauncherUi) {
    let view = window.resolution.size().max(Vec2::ONE);
    let size = view * (ui.backdrop.0.0 / view).min_element();
    let start = (ui.backdrop.0.0 - size) * vec2(0.64, 0.5);
    let rect = Some(Rect::from_corners(start, start + size));
    if ui.backdrop.1.rect != rect {
        ui.backdrop.1.rect = rect;
    }

    let selected_mode = launcher.state.last_mode;
    let busy = matches!(
        launcher.phase,
        UpdatePhase::Downloading { .. } | UpdatePhase::Applying { .. }
    );
    let start_dimmed = busy || (selected_mode == LaunchMode::Online && launcher.online_required);
    let visible = launcher.visible_controls();
    let show_check = visible.contains(&Control::CheckNow);

    for (&control, cursor, mut node, mut bg, mut border, face, children) in &mut ui.buttons {
        let interactive = visible.contains(&control);
        let show =
            interactive || matches!(control, Control::Offline | Control::Online | Control::Start);
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        if !show {
            continue;
        }
        let focused = interactive && (launcher.focus == control || cursor.cursor_over);
        match control {
            Control::Offline | Control::Online => {
                let mode = if control == Control::Offline {
                    LaunchMode::Offline
                } else {
                    LaunchMode::Online
                };
                let chosen = selected_mode == mode;
                let warn = mode == LaunchMode::Online && launcher.online_required;
                if chosen && warn {
                    node.border = mode_card_border(3.5);
                    bg.set_if_neq(BackgroundColor(CARD_WARN_BG));
                    border.set_if_neq(BorderColor::all(if focused { PAPER } else { ALERT }));
                } else if chosen {
                    node.border = mode_card_border(3.5);
                    bg.set_if_neq(BackgroundColor(CARD_SEL_BG));
                    border.set_if_neq(BorderColor::all(if focused { PAPER } else { GOLD }));
                } else {
                    node.border = mode_card_border(2.);
                    bg.set_if_neq(BackgroundColor(if focused {
                        CARD_HOVER_BG
                    } else {
                        CARD_IDLE_BG
                    }));
                    border.set_if_neq(BorderColor::all(if focused {
                        JADE
                    } else {
                        CARD_IDLE_EDGE
                    }));
                }
            }
            Control::Start => {
                if let Some(mut image) = face {
                    image.color = if start_dimmed {
                        Color::srgba_u8(175, 165, 148, 160)
                    } else if focused {
                        Color::WHITE
                    } else {
                        Color::srgb_u8(245, 238, 224)
                    };
                }
            }
            Control::UpdateAuto | Control::OpenDownload => {
                bg.set_if_neq(BackgroundColor(if focused { PAPER } else { GOLD }));
                border.set_if_neq(BorderColor::all(PAPER));
            }
            Control::OpenHomepage | Control::CopyLink => {
                bg.set_if_neq(BackgroundColor(if focused {
                    Color::srgba_u8(22, 64, 72, 245)
                } else {
                    SEC_BTN_BG
                }));
                border.set_if_neq(BorderColor::all(if focused { GOLD } else { SEC_BTN_EDGE }));
            }
            Control::Skip => {
                bg.set_if_neq(BackgroundColor(if focused {
                    Color::srgba_u8(22, 64, 72, 230)
                } else {
                    SKIP_BTN_BG
                }));
                border.set_if_neq(BorderColor::all(if focused { JADE } else { SKIP_BTN_EDGE }));
                if let Some(&child) = children.first()
                    && let Ok(mut tc) = ui.plain_labels.get_mut(child)
                {
                    tc.0 = if focused { PAPER } else { MUTED };
                }
            }
            Control::CheckNow => {
                if let Some(&child) = children.first()
                    && let Ok(mut tc) = ui.plain_labels.get_mut(child)
                {
                    tc.0 = if focused { GOLD } else { JADE };
                }
            }
            Control::Quit => {
                if let Some(&child) = children.first()
                    && let Ok(mut tc) = ui.plain_labels.get_mut(child)
                {
                    tc.0 = if focused { PAPER } else { MUTED };
                }
            }
        }
    }

    let version_tag = updater::current_version_tag();
    let (
        show_card,
        show_actions,
        heading,
        heading_color,
        summary,
        summary_color,
        reason,
        auto_label,
        pct_opt,
        footer_status,
        footer_color,
    ) = match &launcher.phase {
        UpdatePhase::Checking => (
            false,
            false,
            String::new(),
            PAPER,
            String::new(),
            MUTED,
            String::new(),
            "立即更新",
            None,
            format!("当前版本 {version_tag}  ·  正在检查更新…"),
            MUTED,
        ),
        UpdatePhase::UpToDate => (
            false,
            false,
            String::new(),
            JADE,
            String::new(),
            MUTED,
            String::new(),
            "立即更新",
            None,
            format!("当前版本 {version_tag}  ·  已是最新"),
            MUTED,
        ),
        UpdatePhase::Error => (
            false,
            false,
            String::new(),
            ALERT,
            String::new(),
            MUTED,
            String::new(),
            "立即更新",
            None,
            format!("当前版本 {version_tag}  ·  暂未连接更新源"),
            ALERT,
        ),
        UpdatePhase::Available(report) => {
            let head = if report.online_required {
                format!("联网需更新至 v{}", report.target_version)
            } else {
                format!("发现新版本 v{}", report.target_version)
            };
            let (reason_text, action) = match report.delivery {
                UpdateDelivery::Auto => (String::new(), "立即更新"),
                UpdateDelivery::PendingRestart => (
                    "新版更新包已准备就绪，点击后将退出并安装重启。".to_owned(),
                    "重启更新",
                ),
                UpdateDelivery::Manual(r) => (r.message().to_owned(), "立即更新"),
            };
            let (status, status_color) = if report.online_required {
                (
                    format!(
                        "当前版本 {version_tag}  →  需更新至 v{}",
                        report.target_version
                    ),
                    ALERT,
                )
            } else {
                (
                    format!(
                        "当前版本 {version_tag}  →  可更新至 v{}",
                        report.target_version
                    ),
                    GOLD,
                )
            };
            (
                true,
                true,
                head,
                if report.online_required { ALERT } else { GOLD },
                report.summary.clone(),
                if report.online_required {
                    Color::srgb_u8(228, 235, 232)
                } else {
                    MUTED
                },
                reason_text,
                action,
                None,
                status,
                status_color,
            )
        }
        UpdatePhase::Downloading { report, percent } => (
            true,
            false,
            format!("正在下载并校验 v{}…", report.target_version),
            JADE,
            "校验完成后将自动退出并替换重启，请保持网络连接。".to_owned(),
            MUTED,
            String::new(),
            "下载中…",
            Some(*percent),
            format!("当前版本 {version_tag}  ·  正在更新客户端"),
            JADE,
        ),
        UpdatePhase::Applying { report } => (
            true,
            false,
            format!("正在应用 v{}…", report.target_version),
            JADE,
            "即将关闭启动器并完成版本替换，请稍候。".to_owned(),
            MUTED,
            String::new(),
            "安装中…",
            Some(100),
            format!("当前版本 {version_tag}  ·  正在更新客户端"),
            JADE,
        ),
    };

    for (&part, mut node, bg, border) in &mut ui.parts {
        match part {
            UiPart::ModeDiamond(mode) => {
                let chosen = mode == selected_mode;
                node.display = if chosen { Display::Flex } else { Display::None };
                let warn = mode == LaunchMode::Online && launcher.online_required;
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(if warn { ALERT } else { GOLD }));
                }
            }
            UiPart::ModeBadge(mode) => {
                let chosen = mode == selected_mode;
                let warn = mode == LaunchMode::Online && launcher.online_required;
                let (bg_color, edge_color) = if warn {
                    (
                        Color::srgba_u8(66, 26, 22, 191),
                        Color::srgba_u8(255, 179, 138, 184),
                    )
                } else if chosen {
                    (
                        Color::srgba_u8(8, 36, 40, 178),
                        Color::srgba_u8(243, 197, 125, 166),
                    )
                } else {
                    (
                        Color::srgba_u8(5, 22, 30, 140),
                        Color::srgba_u8(189, 211, 203, 87),
                    )
                };
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(bg_color));
                }
                if let Some(mut border) = border {
                    border.set_if_neq(BorderColor::all(edge_color));
                }
            }
            UiPart::StartKeyBadge => {
                node.display = if launcher.focus == Control::Start && !start_dimmed {
                    Display::Flex
                } else {
                    Display::None
                };
            }
            UiPart::UpdateCard => {
                node.display = if show_card {
                    Display::Flex
                } else {
                    Display::None
                };
                if let Some(mut border) = border {
                    border.set_if_neq(BorderColor::all(if launcher.online_required && show_card {
                        UPDATE_WARN_EDGE
                    } else {
                        UPDATE_EDGE
                    }));
                }
            }
            UiPart::UpdateDiamond => {
                if let Some(mut bg) = bg {
                    bg.set_if_neq(BackgroundColor(heading_color));
                }
            }
            UiPart::UpdateActionsRow => {
                node.display = if show_actions {
                    Display::Flex
                } else {
                    Display::None
                };
            }
            UiPart::ProgressTrack => {
                node.display = if pct_opt.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
            }
            UiPart::ProgressFill => {
                if let Some(pct) = pct_opt {
                    node.width = percent(pct.clamp(0, 100) as f32);
                }
            }
            UiPart::FooterSwitchHint => {
                node.display = if busy { Display::None } else { Display::Flex };
            }
            UiPart::FooterCheckDot => {
                node.display = if show_check {
                    Display::Flex
                } else {
                    Display::None
                };
            }
        }
    }

    let (hint_text, hint_color) = if !launcher.notice.is_empty() {
        (
            launcher.notice.as_str(),
            match launcher.notice_tone {
                NoticeTone::Info => MUTED,
                NoticeTone::Ok => JADE,
                NoticeTone::Warn => ALERT,
            },
        )
    } else if selected_mode == LaunchMode::Online && launcher.online_required {
        (
            "当前客户端协议已过期，请先更新后再联机（单机仍可进入）。",
            ALERT,
        )
    } else if selected_mode == LaunchMode::Online {
        ("连接官方服务器，体验多人同服、组队秘境与自由交易。", MUTED)
    } else {
        ("独立本机存档，离线亦可畅游青墨镇至天阙城全章江湖。", MUTED)
    };

    let auto_focused_label = if launcher.focus == Control::UpdateAuto {
        format!("{auto_label}  Enter")
    } else {
        auto_label.to_owned()
    };
    let download_focused_label = if launcher.focus == Control::OpenDownload {
        "下载安装包  Enter"
    } else {
        "下载安装包"
    };

    for (kind, mut text, mut color, mut node) in &mut ui.texts {
        match *kind {
            DynamicText::ModeTitle(mode) => {
                let chosen = mode == selected_mode;
                let warn = mode == LaunchMode::Online && launcher.online_required;
                text.set_if_neq(Text::new(match mode {
                    LaunchMode::Offline => "单机江湖",
                    LaunchMode::Online => "联网江湖",
                }));
                color.0 = if chosen && warn {
                    ALERT
                } else if chosen {
                    GOLD
                } else {
                    PAPER
                };
            }
            DynamicText::ModeBadge(mode) => {
                let chosen = mode == selected_mode;
                let warn = mode == LaunchMode::Online && launcher.online_required;
                let badge = if warn {
                    "需更新"
                } else if chosen {
                    "已选"
                } else if mode == LaunchMode::Offline {
                    "按 1"
                } else {
                    "按 2"
                };
                text.set_if_neq(Text::new(badge));
                color.0 = if warn {
                    ALERT
                } else if chosen {
                    GOLD
                } else {
                    MUTED
                };
            }
            DynamicText::ModeSub(mode) => {
                let chosen = mode == selected_mode;
                let warn = mode == LaunchMode::Online && launcher.online_required;
                color.0 = if chosen && warn {
                    ALERT_SUB
                } else if chosen {
                    JADE
                } else {
                    MUTED
                };
            }
            DynamicText::ModeHint => {
                text.set_if_neq(Text::new(hint_text));
                color.0 = hint_color;
            }
            DynamicText::StartLabel => {
                text.set_if_neq(Text::new(if selected_mode == LaunchMode::Online {
                    "登 录 江 湖"
                } else {
                    "踏 入 江 湖"
                }));
                color.0 = INK;
            }
            DynamicText::UpdateHeading => {
                text.set_if_neq(Text::new(heading.as_str()));
                color.0 = heading_color;
            }
            DynamicText::UpdateSummary => {
                text.set_if_neq(Text::new(summary.as_str()));
                color.0 = summary_color;
            }
            DynamicText::UpdateReason => {
                node.display = if reason.is_empty() {
                    Display::None
                } else {
                    Display::Flex
                };
                text.set_if_neq(Text::new(reason.as_str()));
                color.0 = ALERT;
            }
            DynamicText::UpdateAutoLabel => {
                text.set_if_neq(Text::new(auto_focused_label.as_str()));
                color.0 = INK;
            }
            DynamicText::OpenDownloadLabel => {
                text.set_if_neq(Text::new(download_focused_label));
                color.0 = INK;
            }
            DynamicText::ProgressText => {
                if let Some(pct) = pct_opt {
                    node.display = Display::Flex;
                    text.set_if_neq(Text::new(format!("{pct}%")));
                    color.0 = JADE;
                } else {
                    node.display = Display::None;
                }
            }
            DynamicText::FooterStatus => {
                text.set_if_neq(Text::new(footer_status.as_str()));
                color.0 = footer_color;
            }
        }
    }
}
