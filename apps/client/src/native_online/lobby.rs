//! The account pages use the same artwork, text metrics and button face as local login.
use super::{Panel, Step, valid_password, valid_username};
use crate::login::{
    Mode,
    roster::{self, Card, Roster},
};

use crate::login::ui::{Caption, at, button_face, diamond, header, label, unit};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

const PAPER: Color = Color::srgb_u8(255, 241, 212);
const GOLD: Color = Color::srgb_u8(243, 197, 125);
const JADE: Color = Color::srgb_u8(144, 234, 213);
const MUTED: Color = Color::srgb_u8(184, 207, 203);
const PLACEHOLDER: Color = Color::srgb_u8(135, 162, 162);
const ALERT: Color = Color::srgb_u8(255, 183, 147);
const FIELD: Color = Color::srgba_u8(5, 28, 38, 216);
const INK: Color = Color::srgb_u8(22, 47, 50);

#[derive(Component)]
pub(super) struct AuthPanel;

#[derive(Component)]
pub(super) struct Lobby(Vec2);

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Control {
    Row(u8),
    Primary,
    Secondary,
    Hint,
    Notice,
    Offline,
    Launcher,
}

#[derive(Component)]
pub(super) struct Copy(Control);

#[derive(Component)]
pub(super) struct FieldBody(u8);

#[derive(Component)]
pub(super) enum SlotPart {
    Label(u8),
    Value(u8),
    Caret(u8),
    Placeholder(u8),
    Badge(u8),
}

#[derive(Clone)]
struct FieldView {
    label: &'static str,
    value: String,
    placeholder: bool,
    caret: bool,
    badge: String,
    badge_color: Color,
    invalid: bool,
}

fn tail_chars(value: &str, limit: usize) -> String {
    let count = value.chars().count();
    value.chars().skip(count.saturating_sub(limit)).collect()
}

fn masked_tail(value: &str, limit: usize) -> String {
    "•".repeat(value.chars().count().min(limit))
}

impl Panel {
    fn click_key(&mut self, key: KeyCode) {
        self.input_with_mods(key, "", false, false);
    }

    pub(super) fn taken_names(&self) -> Vec<&str> {
        self.roles
            .iter()
            .filter_map(|r| r["name"].as_str())
            .collect()
    }

    pub(super) fn click(&mut self, control: Control) {
        use Control::*;
        use KeyCode::*;
        match (&self.step, control) {
            (Step::Waiting | Step::Connected, _) => {}
            (Step::Account | Step::Password | Step::Repeat, Row(i)) => {
                self.step = match i {
                    0 => Step::Account,
                    1 => Step::Password,
                    2 if self.register => Step::Repeat,
                    _ => return,
                };
            }
            (Step::Account | Step::Password | Step::Repeat, Secondary) => {
                self.register = !self.register;
                self.password.clear();
                self.repeat.clear();
                self.preedit.clear();
                self.notice.clear();
                self.step = Step::Account;
            }
            (Step::Account | Step::Password | Step::Repeat, Primary) => {
                self.submit_auth();
            }
            (_, Secondary) => self.click_key(Escape),
            (_, Primary) => self.click_key(Enter),
            _ => {}
        }
    }

    fn title(&self) -> &'static str {
        match self.step {
            Step::Confirm(..) => "接管角色",
            Step::Waiting => "稍候片刻",
            _ if self.register => "注册账号",
            _ => "登录江湖",
        }
    }

    fn auth_mode(&self) -> bool {
        matches!(self.step, Step::Account | Step::Password | Step::Repeat)
    }

    fn active(&self, c: Control) -> bool {
        matches!(
            (&self.step, c),
            (Step::Account, Control::Row(0))
                | (Step::Password, Control::Row(1))
                | (Step::Repeat, Control::Row(2))
        )
    }

    fn field_view(&self, index: u8) -> Option<FieldView> {
        let active = self.active(Control::Row(index));
        match &self.step {
            Step::Account | Step::Password | Step::Repeat => match index {
                0 => {
                    let trimmed = self.user.trim();
                    let count = trimmed.chars().count();
                    let valid = valid_username(trimmed).is_ok();
                    let invalid = self.register && !trimmed.is_empty() && !valid;
                    let (value, placeholder) = if self.user.is_empty() {
                        (
                            if self.register {
                                "3–32 位英文字母、数字、_ 或 -".into()
                            } else {
                                "请输入账号".into()
                            },
                            true,
                        )
                    } else {
                        (tail_chars(&self.user, 22), false)
                    };
                    let (badge, badge_color) = if self.register && count > 0 {
                        (format!("{count} / 32"), if valid { JADE } else { ALERT })
                    } else {
                        (String::new(), MUTED)
                    };
                    Some(FieldView {
                        label: "账　　号",
                        value,
                        placeholder,
                        caret: active,
                        badge,
                        badge_color,
                        invalid,
                    })
                }
                1 => {
                    let count = self.password.chars().count();
                    let valid = valid_password(&self.password);
                    let invalid = self.register && count > 0 && !valid;
                    let (value, placeholder) = if self.password.is_empty() {
                        (
                            if self.register {
                                "请输入 12–128 位密码".into()
                            } else {
                                "请输入密码".into()
                            },
                            true,
                        )
                    } else {
                        (masked_tail(&self.password, 18), false)
                    };
                    let (badge, badge_color) = if self.register && count > 0 {
                        if count < 12 {
                            (format!("{count} / 12+"), ALERT)
                        } else if count <= 128 {
                            (format!("{count} 位"), JADE)
                        } else {
                            (format!("{count} / 128"), ALERT)
                        }
                    } else {
                        (String::new(), MUTED)
                    };
                    Some(FieldView {
                        label: "密　　码",
                        value,
                        placeholder,
                        caret: active,
                        badge,
                        badge_color,
                        invalid,
                    })
                }
                2 if self.register => {
                    let empty = self.repeat.is_empty();
                    let matches = !empty && self.repeat == self.password;
                    let invalid = !empty && !matches;
                    let (value, placeholder) = if empty {
                        ("请再次输入密码".into(), true)
                    } else {
                        (masked_tail(&self.repeat, 18), false)
                    };
                    let (badge, badge_color) = if empty {
                        (String::new(), MUTED)
                    } else if matches {
                        ("一致".into(), JADE)
                    } else {
                        ("不一致".into(), ALERT)
                    };
                    Some(FieldView {
                        label: "确认密码",
                        value,
                        placeholder,
                        caret: active,
                        badge,
                        badge_color,
                        invalid,
                    })
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn notice_line(&self) -> (String, Color) {
        (self.notice.clone(), ALERT)
    }

    fn in_roster(&self) -> bool {
        matches!(self.step, Step::Pick | Step::Create(_) | Step::Delete)
    }

    fn card(&self, slot: u8) -> Card {
        let Some(r) = self.role(slot) else {
            return Card::Empty;
        };
        Card::Role {
            name: r["name"].as_str().unwrap_or_default().into(),
            level: r["level"].as_u64().unwrap_or_default() as u16,
            school: serde_json::from_value(r["school"].clone()).ok(),
            status: if r["hosted"] == true {
                "托管中"
            } else if r["online"] == true {
                "在线"
            } else {
                "离线"
            },
        }
    }

    fn row_visible(&self, i: u8) -> bool {
        match self.step {
            Step::Account | Step::Password | Step::Repeat => i < if self.register { 3 } else { 2 },
            _ => false,
        }
    }

    fn line(&self, c: Control) -> String {
        use Control::*;
        match (&self.step, c) {
            (_, Offline) => {
                if matches!(
                    self.step,
                    Step::Account | Step::Password | Step::Repeat | Step::Pick | Step::Create(_)
                ) {
                    "‹　单机江湖".into()
                } else {
                    String::new()
                }
            }
            (_, Launcher) => {
                if matches!(
                    self.step,
                    Step::Account | Step::Password | Step::Repeat | Step::Pick | Step::Create(_)
                ) {
                    "启动器 · 更新".into()
                } else {
                    String::new()
                }
            }
            (_, Notice) => self.notice_line().0,
            (Step::Account | Step::Password | Step::Repeat, Hint) if self.register => {
                "账号 3–32 位英数/_/-  ·  密码 12–128 位".into()
            }
            (Step::Account | Step::Password | Step::Repeat, Hint) => {
                "青墨镇  ·  一区　　故人归来，重入江湖".into()
            }
            (Step::Account | Step::Password | Step::Repeat, Primary) => if self.register {
                "注 册 并 登 录"
            } else {
                "登 录 江 湖"
            }
            .into(),
            (Step::Account | Step::Password | Step::Repeat, Secondary) => if self.register {
                "已有账号？   返回登录"
            } else {
                "初入江湖？   注册账号"
            }
            .into(),
            (Step::Confirm(..), Secondary) => "取消并返回".into(),
            (Step::Confirm(..), Hint) => "角色已在线，接管后原连接将断开。".into(),
            (Step::Confirm(..), Primary) => "确 认 接 管".into(),
            (Step::Waiting, Hint) => "正在连接青墨镇…".into(),
            _ => String::new(),
        }
    }

    fn control_rect(&self, control: Control) -> (f32, f32, f32, f32) {
        use Control::*;
        match control {
            Offline => (0., 0., 170., 48.),
            Launcher => (0., 0., 164., 48.),
            Hint => match self.step {
                Step::Confirm(..) | Step::Waiting => (0., 216., 396., 40.),
                _ => (0., 196., 396., 28.),
            },
            Row(i) if self.auth_mode() && self.register => {
                (0., 236. + f32::from(i) * 62., 396., 52.)
            }
            Row(i) => (0., 240. + f32::from(i) * 66., 396., 54.),
            Notice => match self.step {
                Step::Confirm(..) | Step::Waiting => (0., 286., 396., 36.),
                _ if self.register => (0., 422., 396., 32.),
                _ => (0., 372., 396., 34.),
            },
            Primary => match self.step {
                Step::Confirm(..) => (0., 340., 396., 62.),
                _ if self.register => (0., 462., 396., 62.),
                _ => (0., 414., 396., 62.),
            },
            Secondary => match self.step {
                Step::Confirm(..) => (0., 418., 396., 38.),
                _ if self.register => (0., 536., 396., 36.),
                _ => (0., 490., 396., 38.),
            },
        }
    }
}

pub(super) fn setup(
    mut cmd: Commands,
    ink: Res<crate::hud::Ink>,
    mut images: ResMut<Assets<Image>>,
) {
    let font = FontSource::Handle(ink.body.clone());
    let serif = FontSource::Handle(ink.serif.clone());
    let full = || Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    cmd.spawn((
        MailView,
        GlobalZIndex(31000),
        BackgroundColor(INK),
        Text::default(),
        crate::login::ui::font(&font, 17.),
        TextColor(PAPER),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: percent(10),
            left: percent(15),
            width: percent(70),
            padding: UiRect::all(px(25)),
            ..default()
        },
    ));
    cmd.spawn((
        Lobby(ink.size),
        GlobalZIndex(30000),
        FocusPolicy::Block,
        ImageNode::new(ink.dawn.clone()).with_mode(NodeImageMode::Stretch),
        BackgroundColor(INK),
        Node {
            align_items: AlignItems::Center,
            ..full()
        },
    ))
    .with_children(|root| {
        root.spawn((
            full(),
            BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
                ColorStop::percent(Color::srgba_u8(3, 19, 31, 180), 0.),
                ColorStop::percent(Color::srgba_u8(4, 22, 30, 160), 39.),
                ColorStop::percent(Color::srgba_u8(4, 22, 30, 0), 63.),
            ]))]),
        ));
        root.spawn((
            Control::Launcher,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: unit(32.),
                right: unit(224.),
                width: unit(164.),
                height: unit(48.),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(unit(1.)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(6, 34, 40, 224)),
            BorderColor::all(GOLD),
        ))
        .with_child((
            Copy(Control::Launcher),
            label("启动器 · 更新", &serif, 18., GOLD),
        ));
        root.spawn((
            Control::Offline,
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
        .with_child((
            Copy(Control::Offline),
            label("‹　单机江湖", &serif, 20., GOLD),
        ));
        roster::spawn(root, &ink, &mut images, None);
        root.spawn((
            AuthPanel,
            Node {
                width: unit(396.),
                height: unit(586.),
                margin: UiRect::left(vw(8.)),
                ..default()
            },
        ))
        .with_children(|p| {
            header(p, &serif);
            use Control::*;
            for (control, y, h, size, tint) in [
                (Hint, 196., 28., 14.5, MUTED),
                (Row(0), 236., 54., 18., PAPER),
                (Row(1), 302., 52., 18., PAPER),
                (Row(2), 366., 52., 18., PAPER),
                (Notice, 422., 32., 14.5, ALERT),
                (Primary, 462., 62., 22., INK),
                (Secondary, 536., 36., 16., JADE),
            ] {
                let field = matches!(control, Row(_));
                let mut row = p.spawn((
                    control,
                    RelativeCursorPosition::default(),
                    Node {
                        justify_content: match control {
                            Primary | Secondary => JustifyContent::Center,
                            _ => JustifyContent::Start,
                        },
                        border: UiRect::all(unit(if field { 1. } else { 0. })),
                        border_radius: BorderRadius::all(unit(if field { 4. } else { 0. })),
                        padding: UiRect::horizontal(unit(if field { 14. } else { 0. })),
                        overflow: Overflow::clip(),
                        ..at(0., y, 396., h)
                    },
                    BackgroundColor(if field { FIELD } else { Color::NONE }),
                    BorderColor::all(MUTED),
                ));
                if control == Primary {
                    row.insert(
                        ImageNode::new(images.add(button_face())).with_mode(NodeImageMode::Stretch),
                    );
                    row.with_children(|button| {
                        for x in [28., 368.] {
                            diamond(button, x, 31., 7., Color::srgb_u8(129, 84, 43), Color::NONE);
                        }
                        button.spawn((
                            Copy(control),
                            label("", &serif, size, tint),
                            TextShadow {
                                offset: vec2(0.55, 0.),
                                color: tint,
                            },
                        ));
                    });
                } else if let Row(i) = control {
                    row.with_children(|slot| {
                        slot.spawn((
                            FieldBody(i),
                            Node {
                                width: percent(100),
                                height: percent(100),
                                align_items: AlignItems::Center,
                                column_gap: unit(8.),
                                ..default()
                            },
                        ))
                        .with_children(|line| {
                            line.spawn((
                                SlotPart::Label(i),
                                label("", &font, 15.5, MUTED),
                                Node {
                                    width: unit(74.),
                                    flex_shrink: 0.,
                                    ..default()
                                },
                            ));
                            line.spawn(Node {
                                flex_grow: 1.,
                                flex_shrink: 1.,
                                min_width: px(0.),
                                align_items: AlignItems::Center,
                                overflow: Overflow::clip(),
                                ..default()
                            })
                            .with_children(|mid| {
                                mid.spawn((
                                    SlotPart::Value(i),
                                    label("", &font, 17., PAPER),
                                    Node::default(),
                                ));
                                mid.spawn((
                                    SlotPart::Caret(i),
                                    label("│", &font, 17., JADE),
                                    Node {
                                        display: Display::None,
                                        ..default()
                                    },
                                ));
                                mid.spawn((
                                    SlotPart::Placeholder(i),
                                    label("", &font, 17., PLACEHOLDER),
                                    Node {
                                        display: Display::None,
                                        ..default()
                                    },
                                ));
                            });
                            line.spawn((
                                SlotPart::Badge(i),
                                label("", &font, 13.5, MUTED),
                                Node {
                                    flex_shrink: 0.,
                                    ..default()
                                },
                            ));
                        });
                    });
                } else {
                    row.with_child((Copy(control), label("", &font, size, tint)));
                }
            }
        });
    });
}

type RowItem = (
    &'static Control,
    &'static RelativeCursorPosition,
    &'static mut Node,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
    Option<&'static mut ImageNode>,
);
type BodyItem = (&'static FieldBody, &'static mut Node);
type BodyFilter = (Without<Lobby>, Without<Control>, Without<SlotPart>);
type PartItem = (
    &'static SlotPart,
    &'static mut Text,
    &'static mut TextColor,
    &'static mut Node,
);
type PartFilter = (
    Without<Lobby>,
    Without<Control>,
    Without<Caption>,
    Without<Copy>,
);
type CopyItem = (&'static Copy, &'static mut Text, &'static mut TextColor);
type CopyFilter = (Without<Caption>, Without<SlotPart>);
type TitleItem = (&'static Caption, &'static mut Text);
type TitleFilter = (Without<Copy>, Without<SlotPart>);

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct LobbyUi<'w, 's> {
    root: Single<
        'w,
        's,
        (&'static Lobby, &'static mut Node, &'static mut ImageNode),
        Without<Control>,
    >,
    rows: Query<'w, 's, RowItem, Without<Lobby>>,
    bodies: Query<'w, 's, BodyItem, BodyFilter>,
    parts: Query<'w, 's, PartItem, PartFilter>,
    texts: Query<'w, 's, CopyItem, CopyFilter>,
    titles: Query<'w, 's, TitleItem, TitleFilter>,
}

pub(super) fn draw(state: Res<Panel>, window: Single<&Window>, mut ui: LobbyUi) {
    let (screen, mut root, mut image) = ui.root.into_inner();
    if state.step == Step::Connected {
        if root.display != Display::None {
            root.display = Display::None;
        }
        return;
    }
    if root.display != Display::Flex {
        root.display = Display::Flex;
    }
    let view = window.resolution.size().max(Vec2::ONE);
    let size = view * (screen.0 / view).min_element();
    let start = (screen.0 - size) * vec2(0.64, 0.5);
    image.rect = Some(Rect::from_corners(start, start + size));

    for (caption, mut text) in &mut ui.titles {
        if matches!(caption, Caption::Title) {
            text.set_if_neq(Text::new(state.title()));
        }
    }

    let mut hovered = None;
    for (&c, cursor, mut node, mut color, mut border, face) in &mut ui.rows {
        let visible = match c {
            Control::Row(i) => state.row_visible(i),
            Control::Primary => matches!(
                state.step,
                Step::Account | Step::Password | Step::Repeat | Step::Confirm(..)
            ),
            Control::Secondary => !matches!(state.step, Step::Waiting | Step::Connected),
            Control::Offline | Control::Launcher => matches!(
                state.step,
                Step::Account | Step::Password | Step::Repeat | Step::Pick | Step::Create(_)
            ),
            Control::Hint => !state.line(c).is_empty(),
            Control::Notice => !state.notice_line().0.is_empty(),
        };
        let visible =
            visible && (matches!(c, Control::Offline | Control::Launcher) || !state.in_roster());
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if visible && cursor.cursor_over {
            hovered = Some(c);
        }
        if !matches!(c, Control::Offline | Control::Launcher) {
            let (left, top, width, height) = state.control_rect(c);
            node.left = unit(left);
            node.top = unit(top);
            node.width = unit(width);
            node.height = unit(height);
        }
        if let Control::Row(i) = c {
            let invalid = state.field_view(i).is_some_and(|f| f.invalid);
            let active = state.active(c) || (visible && cursor.cursor_over);
            node.border.left = unit(if state.active(c) { 4. } else { 1. });
            color.0 = if active {
                Color::srgba_u8(14, 58, 63, 232)
            } else {
                FIELD
            };
            *border = BorderColor::all(if invalid {
                ALERT
            } else if state.active(c) {
                JADE
            } else if active {
                GOLD
            } else {
                Color::srgb_u8(91, 132, 126)
            });
        } else if let Some(mut face) = face {
            let bright = visible && cursor.cursor_over;
            face.color = if bright {
                Color::WHITE
            } else {
                Color::srgb_u8(245, 240, 230)
            };
        } else if matches!(c, Control::Offline | Control::Launcher) {
            border.set_if_neq(BorderColor::all(if visible && cursor.cursor_over {
                JADE
            } else {
                GOLD
            }));
        }
    }

    for (body, mut node) in &mut ui.bodies {
        node.display = if state.field_view(body.0).is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }

    for (part, mut text, mut color, mut node) in &mut ui.parts {
        match *part {
            SlotPart::Label(i) => {
                if let Some(view) = state.field_view(i) {
                    node.display = Display::Flex;
                    text.set_if_neq(Text::new(view.label));
                    color.0 = if state.active(Control::Row(i)) {
                        GOLD
                    } else {
                        MUTED
                    };
                } else {
                    node.display = Display::None;
                }
            }
            SlotPart::Value(i) => {
                if let Some(view) = state.field_view(i)
                    && !view.placeholder
                {
                    node.display = Display::Flex;
                    text.set_if_neq(Text::new(view.value));
                    color.0 = PAPER;
                } else {
                    node.display = Display::None;
                }
            }
            SlotPart::Caret(i) => {
                let show = state.field_view(i).is_some_and(|v| v.caret);
                node.display = if show { Display::Flex } else { Display::None };
            }
            SlotPart::Placeholder(i) => {
                if let Some(view) = state.field_view(i)
                    && view.placeholder
                {
                    node.display = Display::Flex;
                    text.set_if_neq(Text::new(view.value));
                    color.0 = PLACEHOLDER;
                } else {
                    node.display = Display::None;
                }
            }
            SlotPart::Badge(i) => {
                if let Some(view) = state.field_view(i)
                    && !view.badge.is_empty()
                {
                    node.display = Display::Flex;
                    text.set_if_neq(Text::new(view.badge));
                    color.0 = view.badge_color;
                } else {
                    node.display = Display::None;
                }
            }
        }
    }

    let (notice_text, notice_color) = state.notice_line();
    for (c, mut text, mut color) in &mut ui.texts {
        let (value, tint) = match c.0 {
            Control::Notice => (notice_text.clone(), notice_color),
            Control::Secondary => (
                state.line(c.0),
                if hovered == Some(Control::Secondary) {
                    GOLD
                } else {
                    JADE
                },
            ),
            Control::Primary => (state.line(c.0), INK),
            Control::Offline | Control::Launcher => (
                state.line(c.0),
                if hovered == Some(c.0) { JADE } else { GOLD },
            ),
            _ => (state.line(c.0), MUTED),
        };
        text.set_if_neq(Text::new(value));
        color.0 = tint;
    }
}

type PageFilter = Or<(With<AuthPanel>, With<Roster>)>;

pub(super) fn switch_page(
    panel: Res<Panel>,
    mut pages: Query<(&mut Node, Has<Roster>), PageFilter>,
) {
    for (mut node, roster) in &mut pages {
        let display = if roster == panel.in_roster() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
}

pub(super) fn draw_roster(panel: Res<Panel>, mut ui: roster::Ui) {
    let (slot, mode) = match panel.step {
        Step::Create(slot) => (slot, Mode::First),
        Step::Pick => (panel.selected, Mode::Returning),
        Step::Delete => (panel.selected, Mode::Delete),
        _ => return,
    };
    let cards = [1, 2, 3, 4, 5, 6].map(|i| panel.card(i));
    let current = &cards[usize::from(slot - 1)];
    let (school, detail) = match current {
        Card::Role { school, .. } => (*school, current.description()),
        _ => (Some(super::classes()[panel.class_index]), String::new()),
    };
    let focus = (panel.step == Step::Delete).then_some(if panel.delete_confirm {
        crate::login::Control::ConfirmDelete
    } else {
        crate::login::Control::Cancel
    });
    ui.draw(roster::View {
        cards: &cards,
        slot,
        mode,
        school,
        focus,
        name: &panel.name,
        preedit: &panel.preedit,
        composing: !panel.preedit.is_empty(),
        detail,
        notice: &panel.notice,
        online: true,
        can_delete: panel.deletable().is_some(),
        can_choose: true,
    });
}

#[derive(Component)]
pub(super) struct MailView;
pub(super) fn draw_mail(
    panel: Res<Panel>,
    time: Res<Time<Real>>,
    mut view: Single<(&mut Node, &mut Text), With<MailView>>,
    mut shown: Local<(String, f32)>,
) {
    let (node, text) = &mut *view;
    let Step::Mail(m) = &panel.step else {
        if panel.step == Step::Connected && !panel.notice.is_empty() {
            if shown.0 != panel.notice {
                *shown = (panel.notice.clone(), 7.0);
            }
            shown.1 -= time.delta_secs();
            if shown.1 > 0. {
                node.display = Display::Flex;
                text.0.clone_from(&shown.0);
                return;
            }
        } else {
            shown.0.clear();
        }
        node.display = Display::None;
        return;
    };
    if !panel.is_changed() {
        return;
    }
    node.display = Display::Flex;
    let mut body = String::from("江湖来信     /     公告、活动与奖励\n\n");
    if let Some(msg) = m.rows.get(m.index) {
        let field = |k: &str| msg[k].as_str().unwrap_or("");
        let content = field("body")
            .chars()
            .skip(m.offset * 100)
            .take(100)
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>();
        let reward = &msg["reward"];
        let items = reward["items"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|v| format!("{} × {}", v[0].as_str().unwrap_or("物品"), v[1]))
                    .collect::<Vec<_>>()
                    .join("、")
            })
            .unwrap_or_default();
        let status = if !msg["claimed"].is_null() {
            "已领取"
        } else if !msg["read"].is_null() {
            "已读"
        } else {
            "未读"
        };
        body.push_str(&format!(
            "{} / {}   ·   {}   ·   {}  到期（UTC）\n\n{}\n\n{}\n\n金币 +{}    经验 +{}    {}\n\n",
            m.index + 1,
            m.rows.len(),
            status,
            field("expires"),
            field("title"),
            content,
            reward["gold"],
            reward["experience"],
            items
        ));
        if let Some(rates) = msg["rates"].as_array().filter(|v| v.len() == 3) {
            let scope = match field("scope") {
                "boss" => "首领",
                "trial" => "秘境",
                _ => "野外",
            };
            body.push_str(&format!(
                "{scope}活动 · 经验 ×{}  金币 ×{}  掉落数量 ×{}",
                rates[0], rates[1], rates[2]
            ));
            if msg["period"].as_u64().unwrap_or_default() > 0 {
                body.push_str(&format!(
                    "  每 {} 秒开放 {} 秒",
                    msg["period"], msg["active"]
                ));
            }
            body.push_str("\n\n");
        }
    } else {
        body.push_str("暂无更多邮件\n\n");
    }
    body.push_str("← → 切换来信    ↑ ↓ 翻阅正文    Home 最新    Enter 标为已读\nR 领取    A 全部领取    Delete 删除本封    Esc 返回名册");
    text.0 = body;
}

#[cfg(test)]
mod tests;
