//! Layout coordinates are measured on the 1344 x 756 design reference.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    text::TextCursorStyle,
    ui::FocusPolicy,
    ui_widgets::TextInput,
};

const PAPER: Color = Color::srgb_u8(255, 241, 212);
const GOLD: Color = Color::srgb_u8(243, 197, 125);
const JADE: Color = Color::srgb_u8(144, 234, 213);
const MUTED: Color = Color::srgb_u8(189, 211, 203);
const ALERT: Color = Color::srgb_u8(255, 183, 147);
const INK: Color = Color::srgb_u8(15, 44, 48);

#[derive(Component)]
pub(super) struct NameField;

#[derive(Component)]
pub(crate) enum Caption {
    Title,
    Secondary,
    Count,
    Name,
    Hint,
    Submit,
    Note,
}

#[derive(Component)]
pub(super) enum Region {
    FieldTitle,
    Input,
    Placeholder,
    Identity,
    Option,
}

pub(crate) fn unit(px: f32) -> Val {
    vmin(px / 7.56)
}

pub(crate) fn at(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: unit(x),
        top: unit(y),
        width: unit(w),
        height: unit(h),
        align_items: AlignItems::Center,
        ..default()
    }
}

fn font(source: &FontSource, size: f32) -> TextFont {
    TextFont {
        font: source.clone(),
        font_size: FontSize::VMin(size / 7.56),
        ..default()
    }
}

pub(crate) fn label(value: &str, source: &FontSource, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        font(source, size),
        TextColor(color),
        TextLayout::no_wrap(),
        FocusPolicy::Pass,
        Pickable::IGNORE,
    )
}

// Two-pixel sampling keeps the clipped corners and fine rim crisp on Retina.
pub(crate) fn button_face() -> Image {
    let (w, h) = (792, 124);
    let mut pixels = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        for col in 0..w {
            let x = col.min(w - 1 - col) as f32 + 0.5;
            let y = row.min(h - 1 - row) as f32 + 0.5;
            let edge = x
                .min(y)
                .min((x + y - 21.) * std::f32::consts::FRAC_1_SQRT_2);
            let t = x / (w as f32 * 0.5);
            let rgba = if edge < 0. {
                [0; 4]
            } else if edge < 2. {
                [255, 239, 193, 255]
            } else if edge < 6. {
                [115, 80, 50, 255]
            } else {
                [
                    (241. + t * 14.) as u8,
                    (186. + t * 49.) as u8,
                    (106. + t * 79.) as u8,
                    255,
                ]
            };
            pixels.extend(rgba);
        }
    }
    Image::new(
        Extent3d {
            width: w as u32,
            height: h as u32,
            ..default()
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub(crate) fn diamond(
    ui: &mut ChildSpawnerCommands,
    x: f32,
    y: f32,
    size: f32,
    border: Color,
    fill: Color,
) {
    ui.spawn((
        Node {
            border: UiRect::all(unit(1.)),
            ..at(x - size / 2., y - size / 2., size, size)
        },
        UiTransform::from_rotation(Rot2::degrees(45.)),
        BackgroundColor(fill),
        BorderColor::all(border),
    ));
}

pub(crate) fn header(ui: &mut ChildSpawnerCommands, serif: &FontSource, brand: &FontSource) {
    diamond(ui, 20., 20., 27., GOLD, Color::NONE);
    diamond(ui, 20., 20., 21., JADE, Color::srgb_u8(21, 88, 83));
    ui.spawn((at(18., 2., 4., 24.), BackgroundColor(PAPER)));
    ui.spawn((at(9., 22., 22., 3.), BackgroundColor(GOLD)));
    ui.spawn((at(18., 23., 4., 16.), BackgroundColor(GOLD)));
    diamond(ui, 20., 24., 6., GOLD, Color::srgb_u8(228, 89, 53));
    ui.spawn(at(52., 0., 300., 42.))
        .with_child(label("S W O R D M A N", brand, 18., GOLD));
    ui.spawn(at(0., 59., 315., 99.)).with_child((
        Caption::Title,
        label("", serif, 72., PAPER),
        TextShadow {
            offset: vec2(1., 1.),
            color: PAPER,
        },
    ));
    ui.spawn((
        Node {
            border: UiRect::all(unit(1.5)),
            border_radius: BorderRadius::all(unit(3.)),
            justify_content: JustifyContent::Center,
            ..at(318., 87., 29., 50.)
        },
        UiTransform::from_rotation(Rot2::degrees(4.)),
        BorderColor::all(Color::srgb_u8(246, 150, 98)),
        BackgroundColor(Color::srgb_u8(184, 64, 36)),
    ))
    .with_child(label("青\n墨", serif, 16., PAPER));
    ui.spawn((at(0., 179., 46., 1.), BackgroundColor(GOLD)));
    diamond(
        ui,
        59.,
        179.,
        13.,
        Color::srgba_u8(243, 197, 125, 100),
        Color::NONE,
    );
    diamond(ui, 59., 179., 7., GOLD, Color::NONE);
    ui.spawn((
        at(72., 179., 324., 1.),
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
            GOLD.into(),
            Color::srgba_u8(243, 197, 125, 15).into(),
        ]))]),
    ));
}

pub(super) fn spawn(
    mut cmd: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
    ink: Res<crate::hud::Ink>,
    mut login: ResMut<Login>,
    session: Res<Session>,
    mut focus: ResMut<InputFocus>,
) {
    login.sync(&session);
    let body = FontSource::Handle(ink.body.clone());
    let mut load = |paths: &[&str]| {
        paths
            .iter()
            .find_map(|path| std::fs::read(path).ok())
            .map(|data| FontSource::Handle(fonts.add(Font::from_bytes(data))))
            .unwrap_or_else(|| body.clone())
    };
    let serif = FontSource::Handle(ink.serif.clone());
    let brand = load(&[
        "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
        "C:/Windows/Fonts/georgiab.ttf",
    ]);
    let full = || Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    // Leave UiTargetCamera unset so this node follows the chapter camera
    // switch. The loading illustration underneath has GlobalZIndex(500).
    cmd.spawn((
        Screen(ink.size),
        GlobalZIndex(600),
        ImageNode::new(ink.dawn.clone()).with_mode(NodeImageMode::Stretch),
        BackgroundColor(Color::srgb_u8(7, 27, 41)),
        FocusPolicy::Block,
        Node {
            align_items: AlignItems::Center,
            ..full()
        },
    ))
    .with_children(|root| {
        root.spawn((
            full(),
            BackgroundGradient(vec![
                Gradient::Linear(LinearGradient::to_right(vec![
                    ColorStop::percent(Color::srgba_u8(3, 19, 31, 143), 0.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 62), 32.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 0), 58.),
                ])),
                Gradient::Linear(LinearGradient::to_top(vec![
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 120), 0.),
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 0), 21.),
                ])),
            ]),
        ));
        #[cfg(not(target_arch = "wasm32"))]
        root.spawn((
            OnlineEntry,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: unit(32.),
                right: unit(40.),
                width: unit(170.),
                height: unit(48.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(unit(1.)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(6, 34, 40, 224)),
            BorderColor::all(GOLD),
        ))
        .with_child(label("联网江湖　›", &serif, 20., GOLD));
        root.spawn(Node {
            width: unit(396.),
            height: unit(516.),
            margin: UiRect::left(vw(8)),
            ..default()
        })
        .with_children(|panel| {
            header(panel, &serif, &brand);
            panel
                .spawn((Region::FieldTitle, at(0., 213., 200., 38.)))
                .with_child(label("江 湖 名 号", &serif, 20., PAPER));
            panel
                .spawn((
                    Region::Option,
                    Control::Secondary,
                    RelativeCursorPosition::default(),
                    Node {
                        justify_content: JustifyContent::End,
                        ..at(273., 213., 123., 38.)
                    },
                ))
                .with_child((Caption::Secondary, label("", &body, 15., MUTED)));
            panel
                .spawn((
                    Region::Input,
                    Control::Field,
                    RelativeCursorPosition::default(),
                    Node {
                        border: UiRect {
                            left: unit(4.),
                            ..UiRect::all(unit(1.))
                        },
                        padding: UiRect::horizontal(unit(14.)),
                        justify_content: JustifyContent::SpaceBetween,
                        ..at(0., 260., 396., 63.)
                    },
                    BackgroundColor(Color::srgba_u8(7, 31, 40, 182)),
                    BorderColor::all(JADE),
                ))
                .with_children(|field| {
                    field
                        .spawn((
                            Region::Placeholder,
                            at(16., 0., 260., 61.),
                            Pickable::IGNORE,
                        ))
                        .with_child(label(
                            "请写下你的名字",
                            &body,
                            17.,
                            Color::srgb_u8(145, 170, 169),
                        ));
                    let input = field
                        .spawn((
                            NameField,
                            TextInput,
                            EditableText {
                                cursor_width: 0.06,
                                ..default()
                            },
                            TextLayout::no_wrap(),
                            font(&body, 22.),
                            TextColor(PAPER),
                            TextCursorStyle {
                                color: JADE,
                                selection_color: JADE,
                                selected_text_color: Some(INK),
                                ..default()
                            },
                            Node {
                                width: unit(280.),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                        ))
                        .id();
                    if login.mode.editing() {
                        focus.set(input, FocusCause::Auto);
                    }
                    field.spawn((Caption::Count, label("0 / 8", &body, 14., MUTED)));
                });
            panel
                .spawn((
                    Region::Identity,
                    Node {
                        border: UiRect::vertical(unit(1.)),
                        ..at(0., 260., 396., 63.)
                    },
                    BorderColor::all(Color::srgba_u8(154, 187, 178, 106)),
                ))
                .with_child((Caption::Name, label("", &serif, 34., GOLD)));
            panel
                .spawn((Node {
                    align_items: AlignItems::Start,
                    ..at(0., 334., 396., 49.)
                },))
                .with_child((
                    Caption::Hint,
                    Text::default(),
                    font(&body, 14.5),
                    TextColor(MUTED),
                ));
            panel
                .spawn((
                    Control::Submit,
                    RelativeCursorPosition::default(),
                    ImageNode::new(images.add(button_face())).with_mode(NodeImageMode::Stretch),
                    Node {
                        justify_content: JustifyContent::Center,
                        ..at(0., 385., 396., 62.)
                    },
                ))
                .with_children(|button| {
                    for x in [28., 368.] {
                        diamond(button, x, 31., 7., Color::srgb_u8(129, 84, 43), Color::NONE);
                    }
                    button.spawn((
                        Caption::Submit,
                        label("", &serif, 22., INK),
                        TextShadow {
                            offset: vec2(0.55, 0.),
                            color: INK,
                        },
                    ));
                });
            panel
                .spawn((
                    Control::Cancel,
                    RelativeCursorPosition::default(),
                    Node {
                        justify_content: JustifyContent::Center,
                        ..at(0., 461., 396., 36.)
                    },
                ))
                .with_child((Caption::Note, label("", &body, 14., MUTED)));
        });
        root.spawn(Node {
            position_type: PositionType::Absolute,
            right: percent(4),
            bottom: percent(5),
            align_items: AlignItems::Center,
            column_gap: unit(18.),
            ..default()
        })
        .with_children(|footer| {
            footer.spawn(label("第 一 章　 ◆", &serif, 14., GOLD));
            footer.spawn(label("青 墨 镇", &serif, 19., PAPER));
        });
    });
}

pub(super) fn draw(
    (login, session): (Res<Login>, Res<Session>),
    window: Single<&Window>,
    screen: Single<(&Screen, &mut ImageNode)>,
    field: Single<&EditableText, With<NameField>>,
    mut controls: Query<
        (&Control, &RelativeCursorPosition, Option<&mut ImageNode>),
        Without<Screen>,
    >,
    mut sections: Query<(&Region, &mut Node, Option<&mut BorderColor>)>,
    mut labels: Query<(&Caption, &mut Text, &mut TextColor)>,
) {
    // Match the prototype's cover crop, anchored slightly right of centre.
    let (screen, mut image) = screen.into_inner();
    let view = window.resolution.size().max(Vec2::ONE);
    let size = view * (screen.0 / view).min_element();
    let start = (screen.0 - size) * vec2(0.64, 0.5);
    let rect = Some(Rect::from_corners(start, start + size));
    if image.rect != rect {
        image.rect = rect;
    }

    let mode = login.mode;
    let quitting = login.quit_from.is_some();
    let mut hovered = None;
    for (&control, cursor, image) in &mut controls {
        if cursor.cursor_over && login.controls().contains(&control) {
            hovered = Some(control);
        }
        if let Some(mut face) = image {
            let bright = cursor.cursor_over || login.focus == control;
            let tint = if bright {
                Color::WHITE
            } else {
                Color::srgb_u8(245, 240, 230)
            };
            if face.color != tint {
                face.color = tint;
            }
        }
    }
    let active = |control| {
        if login.focus == control || hovered == Some(control) {
            JADE
        } else {
            MUTED
        }
    };
    let input = field.value().to_string();
    let n = input.trim().chars().count();
    let error = session
        .error
        .clone()
        .or_else(|| login.error.clone())
        .or_else(|| {
            (mode.editing() && !input.is_empty())
                .then(|| validate_name(&input).err())
                .flatten()
        });

    for (region, mut node, border) in &mut sections {
        let show = match region {
            Region::FieldTitle => !quitting,
            Region::Input => {
                let edge = if error.is_some() {
                    ALERT
                } else {
                    active(Control::Field)
                };
                border.unwrap().set_if_neq(BorderColor::all(edge));
                mode.editing() && !quitting
            }
            Region::Identity => quitting || !mode.editing(),
            Region::Placeholder => input.is_empty() && !field.is_composing(),
            Region::Option => !quitting && mode != Mode::Recovery,
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    let location = format!("{}　·　{}", session.chapter(), session.location_label());
    use Mode::{First, Recovery, Rename, Returning};
    for (label, mut text, mut color) in &mut labels {
        let (value, tint) = match label {
            Caption::Title if quitting => ("暂别江湖", PAPER),
            Caption::Name if quitting => ("确定退出游戏？", GOLD),
            Caption::Hint if quitting => {
                if mode.editing() && !login.draft.trim().is_empty() {
                    ("未保存的名号将被舍弃。", ALERT)
                } else if mode == First {
                    ("下次进入时可重新取名。", MUTED)
                } else {
                    ("本机存档将保留。", MUTED)
                }
            }
            Caption::Submit if quitting => (
                if login.focus == Control::Submit {
                    "Enter    确认退出"
                } else {
                    "确认退出"
                },
                INK,
            ),
            Caption::Note if quitting => ("Esc    返回登录", active(Control::Cancel)),
            Caption::Title => (
                match mode {
                    First => "初入江湖",
                    Rename => "更改名号",
                    _ => "重返江湖",
                },
                PAPER,
            ),
            Caption::Secondary => (
                if mode == Returning {
                    "◇  更改名号"
                } else {
                    "◇  随机取名"
                },
                active(Control::Secondary),
            ),
            Caption::Count => {
                let value = format!("{n} / 8");
                if text.0 != value {
                    text.0 = value;
                }
                continue;
            }
            Caption::Name => (session.name.as_deref().unwrap_or("无法读取存档"), GOLD),
            Caption::Submit => (
                match mode {
                    First => "踏 入 江 湖",
                    Rename => "保 存 名 号",
                    Returning => "继 续 闯 荡",
                    Recovery => "重 新 读 取",
                },
                INK,
            ),
            Caption::Hint => {
                if let Some(message) = &error {
                    (message.as_str(), ALERT)
                } else if mode == Returning {
                    (location.as_str(), MUTED)
                } else {
                    ("1–8 个字，可用汉字、英文字母或数字", MUTED)
                }
            }
            Caption::Note => match mode {
                #[cfg(not(target_arch = "wasm32"))]
                First | Returning => ("本机存档    ·    Esc 退出游戏", MUTED),
                #[cfg(target_arch = "wasm32")]
                First => ("名号仅保存在本机    ·    Esc 退出游戏", MUTED),
                Rename => ("Esc    取消修改", active(Control::Cancel)),
                #[cfg(target_arch = "wasm32")]
                Returning => ("本机存档    ·    Esc 退出游戏", MUTED),
                Recovery => ("保留原存档，修复后可重试    ·    Esc 退出游戏", MUTED),
            },
        };
        if text.0 != value {
            text.0 = value.to_owned();
        }
        if color.0 != tint {
            color.0 = tint;
        }
    }
}
