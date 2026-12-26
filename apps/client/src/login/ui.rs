//! Layout coordinates are measured on the 1344 x 756 design reference.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::FocusPolicy,
};

pub(super) const PAPER: Color = Color::srgb_u8(255, 241, 212);
pub(super) const GOLD: Color = Color::srgb_u8(243, 197, 125);
pub(super) const JADE: Color = Color::srgb_u8(144, 234, 213);
pub(super) const MUTED: Color = Color::srgb_u8(189, 211, 203);
#[derive(Component)]
pub(super) struct NameField;

#[derive(Component)]
pub(crate) enum Caption {
    Title,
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

pub(super) fn font(source: &FontSource, size: f32) -> TextFont {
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

pub(super) fn emblem(ui: &mut ChildSpawnerCommands, serif: &FontSource) {
    diamond(ui, 20., 20., 27., GOLD, Color::NONE);
    diamond(ui, 20., 20., 21., JADE, Color::srgb_u8(21, 88, 83));
    ui.spawn((at(18., 2., 4., 24.), BackgroundColor(PAPER)));
    ui.spawn((at(9., 22., 22., 3.), BackgroundColor(GOLD)));
    ui.spawn((at(18., 23., 4., 16.), BackgroundColor(GOLD)));
    diamond(ui, 20., 24., 6., GOLD, Color::srgb_u8(228, 89, 53));
    ui.spawn(at(52., 0., 340., 42.))
        .with_child(label("青 墨 行  ·  逐 月", serif, 19., GOLD));
}

pub(crate) fn header(ui: &mut ChildSpawnerCommands, serif: &FontSource) {
    emblem(ui, serif);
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

pub(super) fn initial_slot(cards: &[roster::Card]) -> Option<CharacterId> {
    if !matches!(cards.first(), Some(roster::Card::Empty)) {
        return None;
    }
    cards
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, card)| matches!(card, roster::Card::Role { .. }))
        .map(|(index, _)| CharacterId(index as u64 + 1))
}

pub(super) fn spawn(
    mut cmd: Commands,
    mut images: ResMut<Assets<Image>>,
    ink: Res<crate::hud::Ink>,
    mut login: ResMut<Login>,
    mut session: ResMut<Session>,
    mut focus: ResMut<InputFocus>,
) {
    login.sync(&session);
    if let Some(id) = initial_slot(&login.cards) {
        session.select_slot(id);
        login.sync(&session);
    }

    let serif = FontSource::Handle(ink.serif.clone());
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
                    ColorStop::percent(Color::srgba_u8(3, 19, 31, 195), 0.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 160), 39.),
                    ColorStop::percent(Color::srgba_u8(4, 22, 30, 0), 64.),
                ])),
                Gradient::Linear(LinearGradient::to_top(vec![
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 120), 0.),
                    ColorStop::percent(Color::srgba_u8(3, 18, 26, 0), 21.),
                ])),
            ]),
        ));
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
        roster::spawn(
            root,
            &ink,
            &mut images,
            Some((&mut focus, login.mode.editing())),
        );
    });
}

pub(super) fn draw(
    (login, session): (Res<Login>, Res<Session>),
    window: Single<&Window>,
    screen: Single<(&Screen, &mut ImageNode)>,
    field: Single<&EditableText, With<NameField>>,
    mut ui: roster::Ui,
) {
    let (screen, mut image) = screen.into_inner();
    let view = window.resolution.size().max(Vec2::ONE);
    let size = view * (screen.0 / view).min_element();
    let start = (screen.0 - size) * vec2(0.64, 0.5);
    let rect = Some(Rect::from_corners(start, start + size));
    if image.rect != rect {
        image.rect = rect;
    }
    let (slot, school) = session.slot();
    let mode = if login.quit_from.is_some() {
        Mode::Quit
    } else {
        login.mode
    };
    let input = field.value().to_string();
    ui.draw(roster::View {
        cards: &login.cards,
        slot: slot as u8,
        mode,
        school: Some(school),
        focus: Some(login.focus),
        name: &input,
        preedit: "",
        composing: field.is_composing(),
        detail: format!("{}　·　{}", session.chapter(), session.location_label()),
        notice: session
            .error
            .as_deref()
            .or(login.error.as_deref())
            .unwrap_or_default(),
        online: false,
        can_delete: mode == Mode::Returning,
        can_choose: session.revision() == 0,
    });
}
