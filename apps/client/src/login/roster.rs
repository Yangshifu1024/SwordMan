//! 两种存档共用名册。卡片只切换选中项，写入操作由下方独立按钮发起。
use super::{Control, Mode, ui::*};
use crate::character::{School, WeaponId, creation_schools};
use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    text::{EditableText, TextCursorStyle},
    ui::RelativeCursorPosition,
    ui_widgets::TextInput,
};

const ALERT: Color = Color::srgb_u8(255, 172, 138);
const INK: Color = Color::srgb_u8(15, 44, 48);
const FIELD: Color = Color::srgba_u8(5, 28, 38, 222);
const EDGE: Color = Color::srgb_u8(93, 137, 135);
const WIDTH: f32 = 520.;
pub(crate) const DETAIL: f32 = 358.;
pub(crate) const HEIGHT: f32 = DETAIL + 312.;
const CARD_HEIGHT: f32 = 60.;

#[derive(Default, Debug)]
pub(crate) enum Card {
    #[default]
    Empty,
    Broken,
    Role {
        name: String,
        school: Option<School>,
        level: u16,
        status: &'static str,
    },
}

impl Card {
    fn name(&self) -> &str {
        match self {
            Self::Empty => "＋  创建角色",
            Self::Broken => "存档异常",
            Self::Role { name, .. } => name,
        }
    }

    pub(crate) fn description(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Broken => "点击重新读取".into(),
            Self::Role {
                school,
                level,
                status,
                ..
            } => {
                let class = school.map_or("请更新", |s| s.definition().name);
                format!("{class}    Lv.{level}    {status}")
            }
        }
    }
}

pub(crate) struct View<'a> {
    pub cards: &'a [Card],
    pub slot: u8,
    pub mode: Mode,
    pub school: Option<School>,
    pub focus: Option<Control>,
    pub name: &'a str,
    pub preedit: &'a str,
    pub composing: bool,
    pub detail: String,
    pub notice: &'a str,
    pub online: bool,
    pub can_delete: bool,
    pub can_choose: bool,
}

#[derive(Component)]
pub(crate) struct Roster;

#[derive(Component)]
enum Part {
    Count,
    Number(u8),
    Name(u8),
    Summary(u8),
    Heading,
    Action(Control),
    Input,
    Counter,
    Identity,
    Detail,
    Arts,
    Hint,
}

fn button(control: Control, node: Node) -> impl Bundle {
    (
        control,
        RelativeCursorPosition::default(),
        node,
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
    )
}

fn centered(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        justify_content: JustifyContent::Center,
        ..at(x, y, w, h)
    }
}

pub(crate) fn spawn(
    root: &mut ChildSpawnerCommands,
    ink: &crate::hud::Ink,
    images: &mut Assets<Image>,
    local: Option<(&mut InputFocus, bool)>,
) {
    let online = local.is_none();
    let body = FontSource::Handle(ink.body.clone());
    let serif = FontSource::Handle(ink.serif.clone());
    let total = crate::save::LOCAL_SLOTS;
    root.spawn((
        Roster,
        Node {
            width: unit(WIDTH),
            height: unit(HEIGHT),
            margin: UiRect::left(vw(7.)),
            display: if online { Display::None } else { Display::Flex },
            ..default()
        },
    ))
    .with_children(|panel| {
        emblem(panel, &serif);
        panel.spawn(at(0., 46., 260., 69.)).with_child((
            label("江湖名册", &serif, 54., PAPER),
            TextShadow {
                offset: vec2(0.8, 0.),
                color: PAPER,
            },
        ));
        panel
            .spawn((
                Node {
                    border: UiRect::all(unit(1.)),
                    ..centered(236., 60., 26., 44.)
                },
                UiTransform::from_rotation(Rot2::degrees(4.)),
                BorderColor::all(Color::srgb_u8(248, 151, 103)),
                BackgroundColor(Color::srgb_u8(171, 59, 36)),
            ))
            .with_child(label(
                if online { "联\n网" } else { "单\n机" },
                &serif,
                15.,
                PAPER,
            ));
        panel
            .spawn(Node {
                justify_content: JustifyContent::End,
                ..at(276., 72., WIDTH - 276., 36.)
            })
            .with_child((Part::Count, label("", &body, 16., MUTED)));
        panel.spawn((at(0., 123., WIDTH, 1.), BackgroundColor(GOLD)));
        diamond(panel, 19., 123., 8., GOLD, INK);

        let height = CARD_HEIGHT;
        for slot in 1..=total {
            let x = f32::from((slot - 1) % 2) * 266.;
            let y = 140. + f32::from((slot - 1) / 2) * (height + 8.);
            panel
                .spawn(button(
                    Control::Slot(slot),
                    Node {
                        border: UiRect {
                            left: unit(4.),
                            ..UiRect::all(unit(1.))
                        },
                        ..at(x, y, 254., height)
                    },
                ))
                .with_children(|row| {
                    row.spawn(centered(0., 0., 46., height - 2.)).with_child((
                        Part::Number(slot),
                        label(&format!("{slot:02}"), &serif, 18., GOLD),
                    ));
                    row.spawn((at(46., (height - 30.) / 2., 1., 28.), BackgroundColor(EDGE)));
                    row.spawn((
                        Part::Name(slot),
                        at(61., 0., 183., 28.),
                        label("", &body, 19., PAPER),
                    ));
                    row.spawn((
                        Part::Summary(slot),
                        at(61., height / 2., 184., 23.),
                        label("", &body, 14., MUTED),
                    ));
                });
        }

        panel.spawn(at(0., DETAIL, WIDTH, 312.)).with_children(|p| {
            use Control::*;
            p.spawn(at(0., 0., 374., 36.))
                .with_child((Part::Heading, label("", &serif, 21., GOLD)));
            p.spawn(button(
                Field,
                Node {
                    border: UiRect {
                        left: unit(4.),
                        ..UiRect::all(unit(1.))
                    },
                    padding: UiRect::horizontal(unit(16.)),
                    ..at(0., 44., WIDTH, 54.)
                },
            ))
            .with_children(|field| {
                field
                    .spawn((
                        Node {
                            overflow: Overflow::clip(),
                            ..at(16., 0., 404., 52.)
                        },
                        Pickable::IGNORE,
                    ))
                    .with_child((Part::Input, label("", &body, 19., PAPER)));
                if let Some((focus, active)) = local {
                    let entity = field
                        .spawn((
                            NameField,
                            TextInput,
                            EditableText {
                                cursor_width: 0.06,
                                ..default()
                            },
                            TextLayout::no_wrap(),
                            font(&body, 21.),
                            TextColor(PAPER),
                            TextCursorStyle {
                                color: JADE,
                                selection_color: JADE,
                                selected_text_color: Some(INK),
                                ..default()
                            },
                            Node {
                                width: unit(404.),
                                overflow: Overflow::clip(),
                                ..default()
                            },
                        ))
                        .id();
                    if active {
                        focus.set(entity, FocusCause::Auto);
                    }
                }
                field
                    .spawn(Node {
                        justify_content: JustifyContent::End,
                        ..at(425., 0., 72., 52.)
                    })
                    .with_child((Part::Counter, label("", &body, 15., MUTED)));
            });
            let schools = creation_schools();
            let stride = (WIDTH + 10.) / schools.len() as f32;
            for (i, &school) in schools.iter().enumerate() {
                let action = Class(school);
                p.spawn(button(
                    action,
                    Node {
                        border: UiRect::all(unit(1.)),
                        ..centered(i as f32 * stride, 110., stride - 10., 46.)
                    },
                ))
                .with_child((Part::Action(action), label("", &serif, 19., PAPER)));
            }

            for (part, y, h, size) in [
                (Part::Identity, 40., 56., 30.),
                (Part::Detail, 98., 32., 18.),
                (Part::Arts, 132., 32., 16.),
            ] {
                p.spawn(at(0., y, WIDTH, h))
                    .with_child((part, label("", &body, size, PAPER)));
            }
            p.spawn(at(0., 160., WIDTH, 43.)).with_child((
                Part::Hint,
                Text::default(),
                font(&body, 16.),
                TextColor(MUTED),
            ));
            p.spawn((
                button(Submit, centered(0., 207., WIDTH, 58.)),
                ImageNode::new(images.add(button_face())).with_mode(NodeImageMode::Stretch),
            ))
            .with_children(|b| {
                for x in [28., WIDTH - 28.] {
                    diamond(b, x, 29., 7., Color::srgb_u8(129, 84, 43), Color::NONE);
                }
                b.spawn((
                    Part::Action(Submit),
                    label("", &serif, 22., INK),
                    TextShadow {
                        offset: vec2(0.55, 0.),
                        color: INK,
                    },
                ));
            });
            for (action, x, y, w, h) in [
                (Secondary, 392., 0., 128., 36.),
                (Refresh, 196., 273., 128., 36.),
                (Logout, 0., 273., 106., 36.),
                (Delete, 400., 273., 120., 36.),
                (Cancel, 150., 273., 220., 36.),
                (ConfirmDelete, 0., 207., WIDTH, 58.),
            ] {
                p.spawn(button(
                    action,
                    Node {
                        border: UiRect::all(unit(1.)),
                        ..centered(x, y, w, h)
                    },
                ))
                .with_child((
                    Part::Action(action),
                    label(
                        "",
                        &body,
                        if action == ConfirmDelete { 21. } else { 16. },
                        JADE,
                    ),
                ));
            }
        });
    });
}

impl View<'_> {
    fn action(&self, c: Control) -> &'static str {
        use Control::*;
        use Mode::*;
        match (self.mode, c) {
            (Mode::Delete, ConfirmDelete) if self.online => "确认删除",
            (Mode::Delete, ConfirmDelete) => "确认永久删除",
            (Mode::Delete | Quit | Rename, Cancel) => "取消  ·  Esc",
            (Mode::Delete, _) => "",
            (Quit, Submit) => "确 认 退 出",
            (Quit, _) => "",
            (_, Logout) if self.online => "退出账号",
            (Returning, Refresh) if self.online => "刷新名册",
            (Returning, Control::Delete) if self.can_delete => "删除角色",
            (Returning, Secondary) if self.online => "邮箱  ·  M",
            (Returning, Secondary) if !self.online => "更改名号",
            (First | Rename, Secondary) => "◇  随机取名",
            (First, Submit) if !self.can_choose => "保存名号并进入",
            (First, Submit) if self.online => "创 建 角 色",
            (First, Submit) => "创建并进入江湖",
            (Rename, Submit) => "保 存 名 号",
            (Recovery, Submit) => "重 新 读 取",
            (Returning, Submit) => "进 入 江 湖",
            _ => "",
        }
    }

    fn visible(&self, c: Control) -> bool {
        match c {
            Control::Slot(_) => true,
            Control::Field => self.mode.editing(),
            Control::Class(_) => self.mode == Mode::First && self.can_choose,
            _ => !self.action(c).is_empty(),
        }
    }
}

type ButtonItem = (
    &'static Control,
    &'static RelativeCursorPosition,
    &'static mut Node,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
    Option<&'static mut ImageNode>,
);

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Ui<'w, 's> {
    buttons: Query<'w, 's, ButtonItem, Without<super::Screen>>,
    parts: Query<
        'w,
        's,
        (
            &'static Part,
            &'static mut Text,
            &'static mut TextColor,
            &'static mut Node,
        ),
        Without<Control>,
    >,
}

impl Ui<'_, '_> {
    pub(crate) fn draw(&mut self, v: View) {
        use Control::*;
        let selected = &v.cards[usize::from(v.slot - 1)];
        let modal = matches!(v.mode, Mode::Delete | Mode::Quit);
        let error = if !v.notice.is_empty() {
            Some(v.notice.to_owned())
        } else if v.mode.editing() && !v.name.is_empty() {
            game_core::validate_name(v.name).err()
        } else {
            None
        };
        let mut hovered = None;
        for (&c, cursor, mut node, mut bg, mut border, face) in &mut self.buttons {
            let display = if v.visible(c) {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
            if display == Display::None {
                continue;
            }
            let over = cursor.cursor_over && !(modal && matches!(c, Slot(_)));
            if over {
                hovered = Some(c);
            }
            let active = over || v.focus == Some(c);
            let chosen = c == Slot(v.slot) || v.school.is_some_and(|s| c == Class(s));
            let (fill, edge) = match c {
                Field => (
                    FIELD,
                    if error.is_some() {
                        ALERT
                    } else if active || v.online {
                        JADE
                    } else {
                        EDGE
                    },
                ),
                Slot(_) | Class(_) if chosen => (Color::srgba_u8(17, 82, 83, 247), GOLD),
                Slot(_) | Class(_) if over => (Color::srgba_u8(14, 58, 63, 240), JADE),
                Slot(_) | Class(_) => (FIELD, EDGE),
                ConfirmDelete => (
                    Color::srgb_u8(if active { 178 } else { 135 }, 49, 37),
                    ALERT,
                ),
                Secondary | Refresh => (FIELD, if active { GOLD } else { EDGE }),
                _ => (
                    Color::NONE,
                    if active && c != Submit {
                        JADE
                    } else {
                        Color::NONE
                    },
                ),
            };
            bg.set_if_neq(BackgroundColor(fill));
            border.set_if_neq(BorderColor::all(edge));
            if let Some(mut face) = face {
                let tint = if active {
                    Color::WHITE
                } else {
                    Color::srgb_u8(245, 240, 230)
                };
                if face.color != tint {
                    face.color = tint;
                }
            }
        }
        let occupied = v.cards.iter().filter(|c| !matches!(c, Card::Empty)).count();
        let arts = v
            .school
            .map(|s| {
                let weapon = s.starter(WeaponId(1));
                let skills = s
                    .definition()
                    .slots
                    .map(|skill| skill.base_name())
                    .join("  ·  ");
                format!("{}「{}」    {skills}", weapon.kind_name(), weapon.name())
            })
            .unwrap_or_default();
        for (part, mut text, mut color, mut node) in &mut self.parts {
            let (value, tint) = match *part {
                Part::Count => {
                    let place = if v.online {
                        "青墨镇一区"
                    } else {
                        "本机存档"
                    };
                    (format!("{place}    {occupied} / {}", v.cards.len()), MUTED)
                }
                Part::Number(i) => (format!("{i:02}"), if i == v.slot { GOLD } else { MUTED }),
                Part::Name(i) => {
                    let card = &v.cards[usize::from(i - 1)];
                    let h = CARD_HEIGHT;
                    let top = unit(if matches!(card, Card::Empty) {
                        h / 2. - 12.
                    } else {
                        h / 2. - 25.
                    });
                    if node.top != top {
                        node.top = top;
                    }
                    let tint = match card {
                        Card::Empty => JADE,
                        Card::Broken => ALERT,
                        _ => PAPER,
                    };
                    (card.name().into(), tint)
                }
                Part::Summary(i) => (v.cards[usize::from(i - 1)].description(), MUTED),
                Part::Heading => {
                    let title = match v.mode {
                        Mode::First if v.can_choose => "创建角色",
                        Mode::First => "补全名号",
                        Mode::Returning => "角色详情",
                        Mode::Rename => "更改名号",
                        Mode::Delete => "删除角色",
                        Mode::Quit => "暂别江湖",
                        Mode::Recovery => "读取失败",
                    };
                    (
                        format!("{title}    ·    {:02} 栏", v.slot),
                        if v.mode == Mode::Delete { ALERT } else { GOLD },
                    )
                }
                Part::Input if v.name.is_empty() && !v.composing => {
                    ("输入名号，限 1–8 个汉字、字母或数字".into(), MUTED)
                }
                Part::Input if v.online => {
                    let text = format!("{}{}│", v.name, v.preedit);
                    let tail = text
                        .chars()
                        .skip(text.chars().count().saturating_sub(20))
                        .collect();
                    (tail, PAPER)
                }
                Part::Counter => (
                    format!("{} / 8", v.name.trim().chars().count()),
                    if error.is_some() { ALERT } else { MUTED },
                ),
                Part::Identity => match v.mode {
                    Mode::Delete => (format!("确定删除「{}」？", selected.name()), ALERT),
                    Mode::Quit => ("确定退出游戏？".into(), PAPER),
                    Mode::Returning => (selected.name().into(), PAPER),
                    Mode::Recovery => ("无法读取存档".into(), ALERT),
                    _ => (String::new(), PAPER),
                },
                Part::Detail => match v.mode {
                    Mode::Delete if v.online => {
                        ("角色保留 30 天，期间可联系管理员恢复。".into(), PAPER)
                    }
                    Mode::Delete => ("角色进度、装备和物品将永久丢失，无法恢复。".into(), PAPER),
                    Mode::Quit if !v.name.trim().is_empty() => {
                        ("未保存的名号将被舍弃。".into(), ALERT)
                    }
                    Mode::Quit => ("本机存档将保留。".into(), MUTED),
                    Mode::Returning => (v.detail.clone(), JADE),
                    Mode::Recovery => ("已保留原档，可重试或选择其他栏位。".into(), MUTED),
                    _ => (String::new(), PAPER),
                },
                Part::Arts if v.mode == Mode::Returning => (arts.clone(), MUTED),
                Part::Hint if modal => (String::new(), MUTED),
                Part::Hint if error.is_some() => (error.clone().unwrap(), ALERT),
                Part::Hint if v.mode == Mode::Returning && v.online && !v.can_delete => {
                    ("如需删除，请先结束托管或下线，再刷新名册。".into(), MUTED)
                }
                Part::Hint if v.mode == Mode::First => (arts.clone(), MUTED),
                Part::Hint if v.mode == Mode::Rename => {
                    ("更改名号会保留职业、装备和当前进度。".into(), MUTED)
                }
                Part::Action(Class(s)) => {
                    if v.school == Some(s) {
                        (format!("◆  {}", s.definition().name), GOLD)
                    } else {
                        (
                            s.definition().name.into(),
                            if hovered == Some(Class(s)) {
                                JADE
                            } else {
                                PAPER
                            },
                        )
                    }
                }
                Part::Action(c) => {
                    let tint = match c {
                        Submit => INK,
                        ConfirmDelete => PAPER,
                        Delete => ALERT,
                        _ if hovered == Some(c) || v.focus == Some(c) => GOLD,
                        _ => JADE,
                    };
                    (v.action(c).into(), tint)
                }
                _ => (String::new(), MUTED),
            };
            text.set_if_neq(Text::new(value));
            color.set_if_neq(TextColor(tint));
        }
    }
}

#[cfg(test)]
mod tests;
