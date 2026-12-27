//! Visual layout for the 2D launcher on the 1344 x 756 design reference.
use super::{Control, Launcher, NoticeTone, UpdatePhase};
use crate::{
    hud,
    login::ui::{at, button_face, diamond, label, unit},
    updater::{self, UpdateDelivery},
};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

const PAPER: Color = Color::srgb_u8(255, 241, 212);
const GOLD: Color = Color::srgb_u8(243, 197, 125);
const JADE: Color = Color::srgb_u8(144, 234, 213);
const MUTED: Color = Color::srgb_u8(189, 211, 203);
const ALERT: Color = Color::srgb_u8(255, 179, 138);
const INK: Color = Color::srgb_u8(18, 39, 44);
const PANEL_BG: Color = Color::srgba_u8(7, 25, 34, 224);
const CARD_BG: Color = Color::srgba_u8(10, 34, 42, 232);
const CARD_EDGE: Color = Color::srgba_u8(243, 197, 125, 118);

#[derive(Component)]
pub(super) struct Backdrop(Vec2);

#[derive(Component)]
pub(super) enum DynamicText {
    UpdateHeading,
    UpdateTitle,
    UpdateSummary,
    UpdateReason,
    UpdateActionLabel,
    OnlineBadge,
    Notice,
    ProgressText,
}

#[derive(Component)]
pub(super) struct ProgressTrack;

#[derive(Component)]
pub(super) struct ProgressFill;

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
            ..default()
        },
    ))
    .with_children(|root| {
        root.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundGradient(vec![
                Gradient::Linear(LinearGradient::to_right(vec![
                    ColorStop::percent(Color::srgba_u8(3, 19, 31, 212), 0.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 178), 45.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 128), 100.),
                ])),
                Gradient::Linear(LinearGradient::to_top(vec![
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 150), 0.),
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 0), 30.),
                ])),
            ]),
        ));

        // Left column: emblem, title, version, and mode selection buttons.
        root.spawn(at(76., 74., 496., 610.)).with_children(|col| {
            diamond(col, 20., 20., 27., GOLD, Color::NONE);
            diamond(col, 20., 20., 21., JADE, Color::srgb_u8(21, 88, 83));
            col.spawn((at(18., 2., 4., 24.), BackgroundColor(PAPER)));
            col.spawn((at(9., 22., 22., 3.), BackgroundColor(GOLD)));
            col.spawn((at(18., 23., 4., 16.), BackgroundColor(GOLD)));
            diamond(col, 20., 24., 6., GOLD, Color::srgb_u8(228, 89, 53));
            col.spawn(at(52., 0., 400., 40.)).with_child(label(
                &format!("青 墨 行  ·  {}", updater::current_version_tag()),
                &serif,
                19.,
                GOLD,
            ));

            col.spawn(at(0., 62., 315., 98.)).with_child((
                label("青墨行", &serif, 74., PAPER),
                TextShadow {
                    offset: vec2(1., 1.),
                    color: PAPER,
                },
            ));
            col.spawn((
                Node {
                    border: UiRect::all(unit(1.5)),
                    border_radius: BorderRadius::all(unit(3.)),
                    justify_content: JustifyContent::Center,
                    ..at(306., 90., 29., 50.)
                },
                UiTransform::from_rotation(Rot2::degrees(4.)),
                BorderColor::all(Color::srgb_u8(246, 150, 98)),
                BackgroundColor(Color::srgb_u8(184, 64, 36)),
            ))
            .with_child(label("青\n墨", &serif, 16., PAPER));

            col.spawn((at(0., 182., 48., 1.), BackgroundColor(GOLD)));
            diamond(
                col,
                61.,
                182.,
                12.,
                Color::srgba_u8(243, 197, 125, 100),
                Color::NONE,
            );
            diamond(col, 61., 182., 6., GOLD, Color::NONE);
            col.spawn((
                at(74., 182., 360., 1.),
                BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
                    GOLD.into(),
                    Color::srgba_u8(243, 197, 125, 15).into(),
                ]))]),
            ));

            col.spawn(at(0., 208., 460., 30.)).with_child(label(
                "选择模式直接启程 · 更新与切换无需重复预热",
                &body,
                16.,
                MUTED,
            ));

            // Offline mode button.
            col.spawn((
                Control::Offline,
                RelativeCursorPosition::default(),
                ImageNode::new(button_tex.clone()).with_mode(NodeImageMode::Stretch),
                Node {
                    border: UiRect::all(unit(2.)),
                    padding: UiRect::horizontal(unit(28.)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..at(0., 268., 456., 84.)
                },
                BorderColor::all(GOLD),
            ))
            .with_children(|b| {
                b.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: unit(4.),
                    ..default()
                })
                .with_children(|t| {
                    t.spawn(label("单机江湖", &serif, 27., INK));
                    t.spawn(label("1 · 本地存档 · 四城十七野", &body, 14., INK));
                });
                b.spawn(label("启程  ›", &serif, 22., INK));
            });

            // Online mode button.
            col.spawn((
                Control::Online,
                RelativeCursorPosition::default(),
                Node {
                    border: UiRect::all(unit(1.5)),
                    padding: UiRect::horizontal(unit(28.)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..at(0., 374., 456., 84.)
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(GOLD),
            ))
            .with_children(|b| {
                b.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: unit(4.),
                    ..default()
                })
                .with_children(|t| {
                    t.spawn(label("联网江湖", &serif, 27., PAPER));
                    t.spawn(label("2 · 多人同服 · 组队秘境交易", &body, 14., MUTED));
                });
                b.spawn((
                    DynamicText::OnlineBadge,
                    label("联机  ›", &serif, 20., GOLD),
                ));
            });

            col.spawn(at(0., 486., 480., 68.)).with_child((
                DynamicText::Notice,
                wrapped_label("", &body, 15., JADE, 470.),
            ));
        });

        // Right column: update panel.
        root.spawn((
            Node {
                padding: UiRect::all(unit(30.)),
                border: UiRect::all(unit(1.)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                ..at(648., 154., 620., 430.)
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(CARD_EDGE),
        ))
        .with_children(|panel| {
            // Top bar.
            panel
                .spawn(Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    top.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: unit(4.),
                        ..default()
                    })
                    .with_children(|h| {
                        h.spawn(label("版本与更新", &serif, 24., GOLD));
                        h.spawn(label(
                            &format!(
                                "当前版本：{}  ·  {}",
                                updater::current_version_tag(),
                                updater::current_platform_key()
                            ),
                            &body,
                            13.5,
                            MUTED,
                        ));
                    });
                    spawn_small_button(top, Control::CheckNow, "检查更新", &body, 114., 38.);
                });

            panel.spawn((
                Node {
                    width: percent(100),
                    height: unit(1.),
                    margin: UiRect::vertical(unit(8.)),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(243, 197, 125, 65)),
            ));

            // Middle content.
            panel
                .spawn(Node {
                    width: percent(100),
                    flex_grow: 1.,
                    flex_direction: FlexDirection::Column,
                    row_gap: unit(10.),
                    padding: UiRect::vertical(unit(6.)),
                    ..default()
                })
                .with_children(|mid| {
                    mid.spawn((
                        DynamicText::UpdateHeading,
                        label("正在检查版本更新…", &serif, 22., PAPER),
                    ));
                    mid.spawn((
                        DynamicText::UpdateTitle,
                        wrapped_label("", &body, 16., GOLD, 552.),
                    ));
                    mid.spawn((
                        DynamicText::UpdateSummary,
                        wrapped_label("", &body, 15., MUTED, 552.),
                    ));
                    mid.spawn((
                        DynamicText::UpdateReason,
                        wrapped_label("", &body, 14., ALERT, 552.),
                    ));
                    mid.spawn((
                        ProgressTrack,
                        Node {
                            display: Display::None,
                            width: percent(100),
                            height: unit(12.),
                            margin: UiRect::top(unit(12.)),
                            border: UiRect::all(unit(1.)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba_u8(16, 44, 52, 230)),
                        BorderColor::all(Color::srgba_u8(243, 197, 125, 110)),
                    ))
                    .with_child((
                        ProgressFill,
                        Node {
                            width: percent(0),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(GOLD),
                    ));
                    mid.spawn((DynamicText::ProgressText, label("", &body, 13.5, JADE)));
                });

            // Bottom action buttons row.
            panel
                .spawn(Node {
                    width: percent(100),
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: unit(12.),
                    row_gap: unit(10.),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|actions| {
                    actions
                        .spawn((
                            Control::UpdateAuto,
                            RelativeCursorPosition::default(),
                            Node {
                                display: Display::None,
                                padding: UiRect::horizontal(unit(22.)),
                                height: unit(44.),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(unit(1.)),
                                ..default()
                            },
                            BackgroundColor(GOLD),
                            BorderColor::all(PAPER),
                        ))
                        .with_child((
                            DynamicText::UpdateActionLabel,
                            label("立即更新", &body, 16., INK),
                        ));
                    spawn_small_button(
                        actions,
                        Control::OpenDownload,
                        "直接下载安装包",
                        &body,
                        152.,
                        44.,
                    );
                    spawn_small_button(
                        actions,
                        Control::OpenHomepage,
                        "打开官网下载页",
                        &body,
                        152.,
                        44.,
                    );
                    spawn_small_button(
                        actions,
                        Control::CopyLink,
                        "复制下载链接",
                        &body,
                        136.,
                        44.,
                    );
                    spawn_small_button(actions, Control::Skip, "跳过此版本", &body, 118., 44.);
                });
        });

        // Bottom-right footer quit control.
        root.spawn((
            Control::Quit,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                right: unit(76.),
                bottom: unit(48.),
                width: unit(124.),
                height: unit(42.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(unit(1.)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(CARD_EDGE),
        ))
        .with_child(label("退出  Esc", &body, 15., MUTED));
    });
}

fn spawn_small_button(
    parent: &mut ChildSpawnerCommands,
    control: Control,
    text: &str,
    font: &FontSource,
    w: f32,
    h: f32,
) {
    parent
        .spawn((
            control,
            RelativeCursorPosition::default(),
            Node {
                width: unit(w),
                height: unit(h),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(unit(1.)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(CARD_EDGE),
        ))
        .with_child(label(text, font, 15., PAPER));
}

type ButtonQueryItem<'w> = (
    &'w Control,
    &'w RelativeCursorPosition,
    &'w mut Node,
    &'w mut BackgroundColor,
    &'w mut BorderColor,
    Option<&'w mut ImageNode>,
);
type TrackFilter = (With<ProgressTrack>, Without<Control>, Without<ProgressFill>);
type FillFilter = (With<ProgressFill>, Without<Control>, Without<ProgressTrack>);

pub(super) fn draw(
    launcher: Res<Launcher>,
    window: Single<&Window>,
    mut backdrop: Single<(&Backdrop, &mut ImageNode)>,
    mut buttons: Query<ButtonQueryItem, Without<Backdrop>>,
    mut texts: Query<(&DynamicText, &mut Text, &mut TextColor)>,
    mut track: Single<&mut Node, TrackFilter>,
    mut fill: Single<&mut Node, FillFilter>,
) {
    let view = window.resolution.size().max(Vec2::ONE);
    let size = view * (backdrop.0.0 / view).min_element();
    let start = (backdrop.0.0 - size) * vec2(0.64, 0.5);
    let rect = Some(Rect::from_corners(start, start + size));
    if backdrop.1.rect != rect {
        backdrop.1.rect = rect;
    }

    let visible = launcher.visible_controls();
    for (&control, cursor, mut node, mut bg, mut border, face) in &mut buttons {
        let show = visible.contains(&control);
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        if !show {
            continue;
        }
        let focused = launcher.focus == control || cursor.cursor_over;
        if let Some(mut image) = face {
            image.color = if focused {
                Color::WHITE
            } else {
                Color::srgb_u8(245, 240, 230)
            };
            border.set_if_neq(BorderColor::all(if focused { PAPER } else { GOLD }));
        } else if control == Control::UpdateAuto {
            bg.set_if_neq(BackgroundColor(if focused { PAPER } else { GOLD }));
            border.set_if_neq(BorderColor::all(PAPER));
        } else if control == Control::Online && launcher.online_required {
            bg.set_if_neq(BackgroundColor(Color::srgba_u8(54, 29, 26, 224)));
            border.set_if_neq(BorderColor::all(if focused { PAPER } else { ALERT }));
        } else if control == Control::OpenDownload && launcher.online_required {
            bg.set_if_neq(BackgroundColor(if focused {
                Color::srgba_u8(255, 224, 166, 255)
            } else {
                Color::srgba_u8(230, 178, 96, 240)
            }));
            border.set_if_neq(BorderColor::all(PAPER));
        } else {
            bg.set_if_neq(BackgroundColor(if focused {
                Color::srgba_u8(22, 62, 68, 240)
            } else {
                CARD_BG
            }));
            border.set_if_neq(BorderColor::all(if focused { JADE } else { CARD_EDGE }));
        }
    }

    let (heading, heading_color, title, summary, reason, action_label, pct_opt) =
        match &launcher.phase {
            UpdatePhase::Checking => (
                "正在检查版本更新…".to_owned(),
                PAPER,
                String::new(),
                "可随时直接进入游戏，检查完成后不会中断当前操作。".to_owned(),
                String::new(),
                "立即更新",
                None,
            ),
            UpdatePhase::UpToDate => (
                "当前已是最新版本".to_owned(),
                JADE,
                format!("青墨行 {}", updater::current_version_tag()),
                "三端安装包与增量更新源已就绪，点击右上角可随时重新检查。".to_owned(),
                String::new(),
                "立即更新",
                None,
            ),
            UpdatePhase::Error(err) => (
                "暂未能获取更新信息".to_owned(),
                ALERT,
                String::new(),
                format!("原因：{err}。仍可正常进入单机或联网游戏。"),
                String::new(),
                "立即更新",
                None,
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
                        "新版更新包已在本机准备就绪，点击后将退出并完成安装重启。".to_owned(),
                        "立即重启更新",
                    ),
                    UpdateDelivery::Manual(r) => (r.message().to_owned(), "立即更新"),
                };
                (
                    head,
                    if report.online_required { ALERT } else { GOLD },
                    report.title.clone(),
                    report.summary.clone(),
                    reason_text,
                    action,
                    None,
                )
            }
            UpdatePhase::Downloading { report, percent } => (
                format!("正在下载 v{}…", report.target_version),
                GOLD,
                report.title.clone(),
                "请保持网络连接，下载并校验完成后将自动退出安装并重启。".to_owned(),
                String::new(),
                "下载中…",
                Some(*percent),
            ),
            UpdatePhase::Applying { report } => (
                format!("正在应用 v{}…", report.target_version),
                JADE,
                report.title.clone(),
                "即将关闭启动器并完成版本替换，请稍候。".to_owned(),
                String::new(),
                "安装中…",
                Some(100),
            ),
        };

    if let Some(pct) = pct_opt {
        track.display = Display::Flex;
        fill.width = percent(pct.clamp(0, 100) as f32);
    } else {
        track.display = Display::None;
    }

    for (kind, mut text, mut color) in &mut texts {
        let (val, tint) = match kind {
            DynamicText::UpdateHeading => (heading.as_str(), heading_color),
            DynamicText::UpdateTitle => (title.as_str(), GOLD),
            DynamicText::UpdateSummary => (summary.as_str(), MUTED),
            DynamicText::UpdateReason => (reason.as_str(), ALERT),
            DynamicText::UpdateActionLabel => (action_label, INK),
            DynamicText::OnlineBadge => {
                if launcher.online_required {
                    ("需更新后联机", ALERT)
                } else {
                    ("联机  ›", GOLD)
                }
            }
            DynamicText::Notice => (
                launcher.notice.as_str(),
                match launcher.notice_tone {
                    NoticeTone::Info => MUTED,
                    NoticeTone::Ok => JADE,
                    NoticeTone::Warn => ALERT,
                },
            ),
            DynamicText::ProgressText => {
                if let Some(pct) = pct_opt {
                    text.set_if_neq(Text::new(format!("进度：{pct}%")));
                    color.0 = JADE;
                    continue;
                }
                ("", JADE)
            }
        };
        text.set_if_neq(Text::new(val));
        color.0 = tint;
    }
}
