//! The account pages use the same artwork, text metrics and button face as local login.
use super::{Panel, Step, valid_password, valid_username};
use crate::login::ui::{Caption, at, brand_font, button_face, diamond, header, label, unit};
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
pub(super) struct Lobby(Vec2);

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Control {
    Row(u8),
    Primary,
    Secondary,
    Hint,
    Notice,
    Random,
    Offline,
}

#[derive(Component)]
pub(super) struct Copy(Control);

#[derive(Component)]
pub(super) struct FieldBody(u8);

#[derive(Component)]
pub(super) enum SlotPart {
    Label(u8),
    Value(u8),
    Preedit(u8),
    Caret(u8),
    Placeholder(u8),
    Badge(u8),
    Card(u8),
}

#[derive(Clone)]
struct FieldView {
    label: &'static str,
    value: String,
    preedit: String,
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

    pub(super) fn click(&mut self, control: Control, seed: usize) {
        use Control::*;
        use KeyCode::*;
        match (&self.step, control) {
            (Step::Waiting | Step::Connected, _) => {}
            (Step::Pick, Row(i)) => {
                self.click_key([Digit1, Digit2, Digit3, Digit4, Digit5, Digit6][i as usize]);
            }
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
            (Step::Create(_), Random) => {
                let taken = self.taken_names();
                let picked = crate::login::suggestion_excluding(&self.name, &taken, seed);
                self.name = picked.to_owned();
                self.preedit.clear();
                self.notice.clear();
            }
            (Step::Create(_), Row(1)) => self.click_key(Tab),
            (_, Secondary) => self.click_key(Escape),
            (_, Primary) => self.click_key(Enter),
            _ => {}
        }
    }

    fn title(&self) -> &'static str {
        match self.step {
            Step::Pick => "江湖名册",
            Step::Create(_) => "初入江湖",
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
            (Step::Account | Step::Create(_), Control::Row(0))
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
                        preedit: String::new(),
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
                        preedit: String::new(),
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
                        preedit: String::new(),
                        placeholder,
                        caret: active,
                        badge,
                        badge_color,
                        invalid,
                    })
                }
                _ => None,
            },
            Step::Create(_) => match index {
                0 => {
                    let count = self.name.trim().chars().count();
                    let err = (!self.name.is_empty())
                        .then(|| game_core::validate_name(&self.name).err())
                        .flatten();
                    let empty = self.name.is_empty() && self.preedit.is_empty();
                    let (value, placeholder) = if empty {
                        ("请写下你的江湖名号".into(), true)
                    } else {
                        (tail_chars(&self.name, 12), false)
                    };
                    let badge_color = if err.is_some() {
                        ALERT
                    } else if count > 0 {
                        JADE
                    } else {
                        MUTED
                    };
                    Some(FieldView {
                        label: "名　　号",
                        value,
                        preedit: self.preedit.clone(),
                        placeholder,
                        caret: true,
                        badge: format!("{count} / 8"),
                        badge_color,
                        invalid: err.is_some(),
                    })
                }
                1 => {
                    let school = super::CLASSES[self.class_index];
                    let weapon = school.starter(crate::character::WeaponId(0));
                    Some(FieldView {
                        label: "门　　派",
                        value: format!(
                            "◆ {} · {}「{}」",
                            school.definition().name,
                            weapon.kind_name(),
                            weapon.name(),
                        ),
                        preedit: String::new(),
                        placeholder: false,
                        caret: false,
                        badge: format!("{} / {}", self.class_index + 1, super::CLASSES.len()),
                        badge_color: MUTED,
                        invalid: false,
                    })
                }
                2 => {
                    let def = super::CLASSES[self.class_index].definition();
                    Some(FieldView {
                        label: "武　　学",
                        value: format!("{} · {}", def.manual, def.scripture),
                        preedit: String::new(),
                        placeholder: false,
                        caret: false,
                        badge: String::new(),
                        badge_color: MUTED,
                        invalid: false,
                    })
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn notice_line(&self) -> (String, Color) {
        if !self.notice.is_empty() {
            return (self.notice.clone(), ALERT);
        }
        if matches!(self.step, Step::Create(_))
            && !self.name.is_empty()
            && let Err(err) = game_core::validate_name(&self.name)
        {
            return (err, ALERT);
        }
        (String::new(), ALERT)
    }

    fn row_visible(&self, i: u8) -> bool {
        match self.step {
            Step::Pick => i < 6,
            Step::Account | Step::Password | Step::Repeat => i < if self.register { 3 } else { 2 },
            Step::Create(_) => i < 3,
            _ => false,
        }
    }

    fn line(&self, c: Control) -> String {
        use Control::*;
        match (&self.step, c) {
            (_, Offline) => {
                if matches!(
                    self.step,
                    Step::Account | Step::Password | Step::Repeat | Step::Pick
                ) {
                    "‹　单机江湖".into()
                } else {
                    String::new()
                }
            }
            (Step::Create(_), Random) => "◇  随机取名".into(),
            (_, Random) => String::new(),
            (_, Notice) => self.notice_line().0,
            (Step::Account | Step::Password | Step::Repeat, Hint) if self.register => {
                "账号 3–32 位英数/_/-  ·  密码 12–128 位".into()
            }
            (Step::Account | Step::Password | Step::Repeat, Hint) => {
                "青墨镇  ·  一区　　剑客归来，重入江湖".into()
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
            (Step::Pick, Hint) => format!(
                "青墨镇 · 一区　已有 {} / 6　点击或按 1–6 选择",
                self.roles.len()
            ),
            (Step::Pick, Secondary) => "退出账号".into(),
            (Step::Create(i), Hint) => format!("名册 {i:02} · 1–8 个汉字、字母或数字"),
            (Step::Create(_), Primary) => "创 建 角 色".into(),
            (Step::Create(_) | Step::Confirm(..), Secondary) => "取消并返回".into(),
            (Step::Confirm(..), Hint) => "角色已在线，接管后原连接将断开。".into(),
            (Step::Confirm(..), Primary) => "确 认 接 管".into(),
            (Step::Waiting, Hint) => "正在连接青墨镇…".into(),
            (_, Row(i)) if self.row_visible(i) => self.card_line(i),
            _ => String::new(),
        }
    }

    fn card_line(&self, i: u8) -> String {
        let slot = i + 1;
        let Some(r) = self.roles.iter().find(|r| r["slot"] == slot) else {
            return format!(" {slot:02}     ＋   创建角色");
        };
        let school = serde_json::from_value::<super::School>(r["school"].clone())
            .map_or("剑客", |s| s.definition().name);
        let status = if r["hosted"] == true {
            "托管中"
        } else if r["online"] == true {
            "在线"
        } else {
            "入江湖"
        };
        format!(
            " {slot:02}   {}\n {school}   Lv.{}    {status}",
            r["name"].as_str().unwrap_or_default(),
            r["level"]
        )
    }

    fn control_rect(&self, control: Control) -> (f32, f32, f32, f32) {
        use Control::*;
        match control {
            Offline => (0., 0., 170., 48.),
            Random => (270., 196., 126., 28.),
            Hint => match self.step {
                Step::Create(_) => (0., 196., 264., 28.),
                Step::Confirm(..) | Step::Waiting => (0., 216., 396., 40.),
                _ => (0., 196., 396., 28.),
            },
            Row(i) if self.step == Step::Pick => (
                f32::from(i % 2) * 245.,
                236. + f32::from(i / 2) * 86.,
                232.,
                76.,
            ),
            Row(i) if self.auth_mode() && self.register => {
                (0., 236. + f32::from(i) * 62., 396., 52.)
            }
            Row(i) if self.auth_mode() => (0., 240. + f32::from(i) * 66., 396., 54.),
            Row(i) => {
                let h = if i == 0 { 54. } else { 52. };
                let top = match i {
                    0 => 236.,
                    1 => 302.,
                    _ => 366.,
                };
                (0., top, 396., h)
            }
            Notice => match self.step {
                Step::Pick => (0., 496., 396., 32.),
                Step::Confirm(..) | Step::Waiting => (0., 286., 396., 36.),
                Step::Create(_) => (0., 426., 396., 32.),
                _ if self.register => (0., 422., 396., 32.),
                _ => (0., 372., 396., 34.),
            },
            Primary => match self.step {
                Step::Confirm(..) => (0., 340., 396., 62.),
                Step::Create(_) => (0., 462., 396., 62.),
                _ if self.register => (0., 462., 396., 62.),
                _ => (0., 414., 396., 62.),
            },
            Secondary => match self.step {
                Step::Confirm(..) => (0., 418., 396., 38.),
                Step::Pick | Step::Create(_) => (0., 536., 396., 36.),
                _ if self.register => (0., 536., 396., 36.),
                _ => (0., 490., 396., 38.),
            },
        }
    }
}

pub(super) fn setup(
    mut cmd: Commands,
    mut fonts: ResMut<Assets<Font>>,
    ink: Res<crate::hud::Ink>,
    mut images: ResMut<Assets<Image>>,
) {
    let font = FontSource::Handle(ink.body.clone());
    let serif = FontSource::Handle(ink.serif.clone());
    let brand = brand_font(&mut fonts, &font);
    let full = || Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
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
                ColorStop::percent(Color::srgba_u8(4, 22, 30, 144), 32.),
                ColorStop::percent(Color::srgba_u8(4, 22, 30, 0), 63.),
            ]))]),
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
        root.spawn(Node {
            width: unit(396.),
            height: unit(586.),
            margin: UiRect::left(vw(8.)),
            ..default()
        })
        .with_children(|p| {
            header(p, &serif, &brand);
            use Control::*;
            for (control, y, h, size, tint) in [
                (Hint, 196., 28., 14.5, MUTED),
                (Random, 196., 28., 14.5, JADE),
                (Row(0), 236., 54., 18., PAPER),
                (Row(1), 302., 52., 18., PAPER),
                (Row(2), 366., 52., 18., PAPER),
                (Row(3), 0., 76., 18., PAPER),
                (Row(4), 0., 76., 18., PAPER),
                (Row(5), 0., 76., 18., PAPER),
                (Notice, 422., 32., 14.5, ALERT),
                (Primary, 462., 62., 22., INK),
                (Secondary, 536., 36., 16., JADE),
            ] {
                let field = matches!(control, Row(_));
                let left = if control == Random { 270. } else { 0. };
                let width = match control {
                    Random => 126.,
                    _ => 396.,
                };
                let mut row = p.spawn((
                    control,
                    RelativeCursorPosition::default(),
                    Node {
                        justify_content: match control {
                            Primary | Secondary => JustifyContent::Center,
                            Random => JustifyContent::End,
                            _ => JustifyContent::Start,
                        },
                        border: UiRect::all(unit(if field { 1. } else { 0. })),
                        border_radius: BorderRadius::all(unit(if field { 4. } else { 0. })),
                        padding: UiRect::horizontal(unit(if field { 14. } else { 0. })),
                        overflow: Overflow::clip(),
                        ..at(left, y, width, h)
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
                                    SlotPart::Preedit(i),
                                    label("", &font, 17., JADE),
                                    Node {
                                        display: Display::None,
                                        ..default()
                                    },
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
                        slot.spawn((
                            SlotPart::Card(i),
                            label("", &font, 16.5, PAPER),
                            Node {
                                display: Display::None,
                                ..default()
                            },
                        ));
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
        root.display = Display::None;
        return;
    }
    root.display = Display::Flex;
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
                Step::Account | Step::Password | Step::Repeat | Step::Create(_) | Step::Confirm(..)
            ),
            Control::Secondary => !matches!(state.step, Step::Waiting | Step::Connected),
            Control::Random => matches!(state.step, Step::Create(_)),
            Control::Offline => matches!(
                state.step,
                Step::Account | Step::Password | Step::Repeat | Step::Pick
            ),
            Control::Hint => !state.line(c).is_empty(),
            Control::Notice => !state.notice_line().0.is_empty(),
        };
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if visible && cursor.cursor_over {
            hovered = Some(c);
        }
        if c != Control::Offline {
            let (left, top, width, height) = state.control_rect(c);
            node.left = unit(left);
            node.top = unit(top);
            node.width = unit(width);
            node.height = unit(height);
        }
        if let Control::Row(i) = c {
            let pick = state.step == Step::Pick;
            let occupied = pick && state.roles.iter().any(|r| r["slot"] == i + 1);
            let field = state.field_view(i);
            let invalid = !pick && field.as_ref().is_some_and(|f| f.invalid);
            let active = state.active(c)
                || matches!(state.step, Step::Create(_)) && i == 1
                || (visible && cursor.cursor_over);
            node.padding = UiRect::horizontal(unit(if pick { 10. } else { 14. }));
            node.border.left = unit(if (!pick && state.active(c)) || occupied {
                4.
            } else {
                1.
            });
            color.0 = if active {
                Color::srgba_u8(14, 58, 63, 232)
            } else if occupied {
                Color::srgba_u8(12, 55, 62, 243)
            } else {
                FIELD
            };
            *border = BorderColor::all(if invalid {
                ALERT
            } else if state.active(c) {
                JADE
            } else if active {
                GOLD
            } else if occupied {
                JADE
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
        } else if c == Control::Offline {
            border.set_if_neq(BorderColor::all(if visible && cursor.cursor_over {
                JADE
            } else {
                GOLD
            }));
        }
    }

    for (body, mut node) in &mut ui.bodies {
        node.display = if state.step != Step::Pick && state.field_view(body.0).is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }

    for (part, mut text, mut color, mut node) in &mut ui.parts {
        match *part {
            SlotPart::Card(i) => {
                if state.step == Step::Pick {
                    node.display = Display::Flex;
                    let value = state.card_line(i);
                    text.set_if_neq(Text::new(value));
                    color.0 = PAPER;
                } else {
                    node.display = Display::None;
                }
            }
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
            SlotPart::Preedit(i) => {
                if let Some(view) = state.field_view(i)
                    && !view.preedit.is_empty()
                {
                    node.display = Display::Flex;
                    text.set_if_neq(Text::new(view.preedit));
                    color.0 = JADE;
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
            Control::Random => (
                state.line(c.0),
                if hovered == Some(Control::Random) {
                    GOLD
                } else {
                    JADE
                },
            ),
            Control::Primary => (state.line(c.0), INK),
            Control::Offline => (
                state.line(c.0),
                if hovered == Some(Control::Offline) {
                    JADE
                } else {
                    GOLD
                },
            ),
            _ => (state.line(c.0), MUTED),
        };
        text.set_if_neq(Text::new(value));
        color.0 = tint;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn panel() -> Panel {
        let (tx, _rx) = std::sync::mpsc::channel();
        let (_etx, erx) = std::sync::mpsc::channel();
        Panel {
            tx,
            inbox: std::sync::Mutex::new(erx),
            register: false,
            repeat: String::new(),
            step: Step::Account,
            user: String::new(),
            password: String::new(),
            name: String::new(),
            preedit: String::new(),
            roles: vec![],
            class_index: 0,
            notice: String::new(),
        }
    }

    fn visible_controls(p: &Panel) -> Vec<Control> {
        use Control::*;
        let all = [
            Hint,
            Random,
            Row(0),
            Row(1),
            Row(2),
            Row(3),
            Row(4),
            Row(5),
            Notice,
            Primary,
            Secondary,
        ];
        all.into_iter()
            .filter(|&c| match c {
                Row(i) => p.row_visible(i),
                Primary => matches!(
                    p.step,
                    Step::Account
                        | Step::Password
                        | Step::Repeat
                        | Step::Create(_)
                        | Step::Confirm(..)
                ),
                Secondary => !matches!(p.step, Step::Waiting | Step::Connected),
                Random => matches!(p.step, Step::Create(_)),
                Hint => !p.line(c).is_empty(),
                Notice => !p.notice_line().0.is_empty(),
                Offline => false,
            })
            .collect()
    }

    fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        let (ax, ay, aw, ah) = a;
        let (bx, by, bw, bh) = b;
        ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
    }

    #[test]
    fn every_lobby_mode_has_only_expected_rows_and_zero_overlaps() {
        let mut p = panel();
        p.notice = "测试提示".into();
        p.roles = vec![
            json!({"slot": 1, "id": "1", "name": "青墨", "level": 10, "school": "Swordsman"}),
            json!({"slot": 4, "id": "2", "name": "晚照", "level": 20, "school": "Swordsman", "online": true}),
        ];
        let cases: &[(bool, Step, &[u8])] = &[
            (false, Step::Account, &[0, 1]),
            (true, Step::Account, &[0, 1, 2]),
            (true, Step::Repeat, &[0, 1, 2]),
            (false, Step::Pick, &[0, 1, 2, 3, 4, 5]),
            (false, Step::Create(2), &[0, 1, 2]),
            (false, Step::Confirm("1".into(), 1), &[]),
            (false, Step::Waiting, &[]),
        ];
        for (register, step, expected_rows) in cases {
            p.register = *register;
            p.step = step.clone();
            let actual_rows: Vec<u8> = (0..6).filter(|&i| p.row_visible(i)).collect();
            assert_eq!(
                actual_rows, *expected_rows,
                "register={register} step={step:?}"
            );
            let visible = visible_controls(&p);
            for (i, &a) in visible.iter().enumerate() {
                let ra = p.control_rect(a);
                assert!(
                    ra.1 + ra.3 <= 586.,
                    "control {a:?} overflows panel bottom in register={register} step={step:?}: {ra:?}"
                );
                for &b in &visible[i + 1..] {
                    let rb = p.control_rect(b);
                    assert!(
                        !overlaps(ra, rb),
                        "controls {a:?} {ra:?} and {b:?} {rb:?} overlap in register={register} step={step:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn register_and_create_fields_render_labels_badges_and_preedit() {
        let mut p = panel();
        p.register = true;
        p.step = Step::Account;
        let f0 = p.field_view(0).unwrap();
        let f1 = p.field_view(1).unwrap();
        let f2 = p.field_view(2).unwrap();
        assert_eq!(f0.label, "账　　号");
        assert_eq!(f1.label, "密　　码");
        assert_eq!(f2.label, "确认密码");
        assert!(f0.placeholder && f1.placeholder && f2.placeholder);
        assert!(p.field_view(3).is_none());

        p.user = "yangshifu".into();
        p.password = "short".into();
        p.repeat = "other".into();
        assert_eq!(p.field_view(0).unwrap().badge, "9 / 32");
        assert_eq!(p.field_view(1).unwrap().badge, "5 / 12+");
        assert!(p.field_view(1).unwrap().invalid);
        assert_eq!(p.field_view(2).unwrap().badge, "不一致");
        assert!(p.field_view(2).unwrap().invalid);

        p.password = "123456789012".into();
        p.repeat = "123456789012".into();
        assert_eq!(p.field_view(1).unwrap().badge, "12 位");
        assert!(!p.field_view(1).unwrap().invalid);
        assert_eq!(p.field_view(2).unwrap().badge, "一致");
        assert!(!p.field_view(2).unwrap().invalid);

        p.roles = vec![json!({"slot": 1, "name": "沈听澜"})];
        p.step = Step::Create(2);
        p.name = "青墨".into();
        p.preedit = "jianke".into();
        let name_field = p.field_view(0).unwrap();
        assert_eq!(name_field.label, "名　　号");
        assert_eq!(name_field.value, "青墨");
        assert_eq!(name_field.preedit, "jianke");
        assert!(!name_field.placeholder);
        assert_eq!(name_field.badge, "2 / 8");

        p.click(Control::Random, 0);
        assert!(p.preedit.is_empty());
        assert_ne!(p.name, "沈听澜");
        assert!(game_core::validate_name(&p.name).is_ok());

        p.name = "九八七六五四三二一".into();
        assert_eq!(p.field_view(0).unwrap().badge, "9 / 8");
        assert!(p.field_view(0).unwrap().invalid);
        assert!(p.notice_line().0.contains("最多 8 个字"));
    }
}
