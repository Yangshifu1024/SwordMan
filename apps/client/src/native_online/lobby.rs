//! The account pages use the same artwork, text metrics and button face as local login.
use super::{Panel, Step};
use crate::login::ui::{Caption, at, button_face, header, label, unit};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

const PAPER: Color = Color::srgb_u8(255, 241, 212);
const GOLD: Color = Color::srgb_u8(243, 197, 125);
const JADE: Color = Color::srgb_u8(144, 234, 213);
const MUTED: Color = Color::srgb_u8(184, 207, 203);
const FIELD: Color = Color::srgba_u8(5, 28, 38, 216);
const INK: Color = Color::srgb_u8(22, 47, 50);

#[derive(Component)]
pub(super) struct Lobby(Vec2);
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Control {
    Row(u8),
    Primary,
    Secondary,
    Hint,
    Notice,
}
#[derive(Component)]
pub(super) struct Copy(Control);

impl Panel {
    fn click_key(&mut self, key: KeyCode) {
        self.input(key, "");
    }
    pub(super) fn click(&mut self, control: Control) {
        use Control::*;
        use KeyCode::*;
        match (&self.step, control) {
            (Step::Pick, Row(i)) => {
                self.click_key([Digit1, Digit2, Digit3, Digit4, Digit5, Digit6][i as usize])
            }
            (Step::Account | Step::Password | Step::Repeat, Row(i)) => {
                self.step = match i {
                    0 => Step::Account,
                    1 => Step::Password,
                    _ => Step::Repeat,
                };
            }
            (Step::Account | Step::Password | Step::Repeat, Secondary) => {
                self.register = !self.register;
                self.password.clear();
                self.repeat.clear();
                self.notice.clear();
                self.step = Step::Account;
            }
            (Step::Account | Step::Password | Step::Repeat, Primary) => {
                if self.user.trim().is_empty() {
                    self.step = Step::Account;
                    self.notice = "请输入账号".into();
                } else if self.password.is_empty() {
                    self.step = Step::Password;
                    self.notice = "请输入密码".into();
                } else {
                    self.step = if self.register {
                        Step::Repeat
                    } else {
                        Step::Password
                    };
                    self.click_key(Enter);
                }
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
    fn active(&self, c: Control) -> bool {
        matches!(
            (&self.step, c),
            (Step::Account | Step::Create(_), Control::Row(0))
                | (Step::Password, Control::Row(1))
                | (Step::Repeat, Control::Row(2))
        )
    }
    fn line(&self, c: Control) -> String {
        use Control::*;
        if c == Notice {
            return self.notice.clone();
        }
        let text = match (&self.step, c) {
            (Step::Account | Step::Password | Step::Repeat, Hint) if self.register => {
                "账号 3–32 位英数、_ 或 -     密码 12–128 位"
            }
            (Step::Account | Step::Password, Hint) => "青墨镇  ·  一区       剑客归来，重入江湖",
            (Step::Account | Step::Password | Step::Repeat, Primary) => {
                if self.register {
                    "注 册 并 登 录"
                } else {
                    "登 录 江 湖"
                }
            }
            (Step::Account | Step::Password | Step::Repeat, Secondary) => {
                if self.register {
                    "已有账号？   返回登录"
                } else {
                    "初入江湖？   注册账号"
                }
            }
            (Step::Account | Step::Password | Step::Repeat, Row(i)) => {
                let (key, value) = match i {
                    0 => ("账  号", self.user.clone()),
                    1 => ("密  码", "•".repeat(self.password.chars().count())),
                    _ if self.register => ("确  认", "•".repeat(self.repeat.chars().count())),
                    _ => return String::new(),
                };
                let tail: String = value
                    .chars()
                    .skip(value.chars().count().saturating_sub(24))
                    .collect();
                return format!("{key}　 {tail}{}", if self.active(c) { "│" } else { "" });
            }
            (Step::Pick, Hint) => {
                return format!(
                    "青墨镇 · 一区     已有 {} / 6     点击或按 1–6 选择",
                    self.roles.len()
                );
            }
            (Step::Pick, Row(i)) => {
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
                return format!(
                    " {slot:02}   {}\n {school}   Lv.{}    {status}",
                    r["name"].as_str().unwrap_or_default(),
                    r["level"]
                );
            }
            (Step::Pick, Secondary) => "退出账号",
            (Step::Create(i), Hint) => {
                return format!("名册 {i:02}    ·    名号可用 1–8 个汉字、字母或数字");
            }
            (Step::Create(_), Row(0)) => return format!("名  号　 {}│", self.name),
            (Step::Create(_), Row(1)) => {
                let school = super::CLASSES[self.class_index];
                let weapon = school.starter(crate::character::WeaponId(0));
                return format!(
                    "◆  {}    ·    {}「{}」   {}/{}",
                    school.definition().name,
                    weapon.kind_name(),
                    weapon.name(),
                    self.class_index + 1,
                    super::CLASSES.len()
                );
            }
            (Step::Create(_), Row(2)) => {
                let def = super::CLASSES[self.class_index].definition();
                return format!("武学   {}   ·   {}", def.manual, def.scripture);
            }
            (Step::Create(_), Primary) => "创 建 角 色",
            (Step::Create(_) | Step::Confirm(..), Secondary) => "取消并返回",
            (Step::Confirm(..), Hint) => "角色已在线，接管后原连接将断开。",
            (Step::Confirm(..), Primary) => "确 认 接 管",
            (Step::Waiting, Hint) => "正在连接青墨镇…",
            _ => "",
        };
        text.into()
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
        root.spawn(Node {
            width: unit(396.),
            height: unit(586.),
            margin: UiRect::left(vw(8.)),
            ..default()
        })
        .with_children(|p| {
            header(p, &serif, &font);
            use Control::*;
            for (control, y, h, size, tint) in [
                (Hint, 192., 34., 16., MUTED),
                (Row(0), 240., 54., 19., PAPER),
                (Row(1), 305., 54., 19., PAPER),
                (Row(2), 370., 54., 19., PAPER),
                (Row(3), 0., 54., 19., PAPER),
                (Row(4), 0., 54., 19., PAPER),
                (Row(5), 0., 54., 19., PAPER),
                (Primary, 442., 62., 23., INK),
                (Secondary, 513., 38., 18., JADE),
                (Notice, 554., 32., 16., Color::srgb_u8(255, 178, 131)),
            ] {
                let field = matches!(control, Row(_));
                let mut row = p.spawn((
                    control,
                    RelativeCursorPosition::default(),
                    Node {
                        justify_content: if matches!(control, Primary | Secondary) {
                            JustifyContent::Center
                        } else {
                            JustifyContent::Start
                        },
                        border: UiRect::all(unit(if field { 1. } else { 0. })),
                        padding: UiRect::horizontal(unit(if field { 16. } else { 0. })),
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
                }
                row.with_child((Copy(control), label("", &font, size, tint)));
            }
        });
    });
}

pub(super) fn draw(
    state: Res<Panel>,
    window: Single<&Window>,
    root: Single<(&Lobby, &mut Node, &mut ImageNode), Without<Control>>,
    mut rows: Query<(
        &Control,
        &RelativeCursorPosition,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut texts: Query<(&Copy, &mut Text), Without<Caption>>,
    mut titles: Query<(&Caption, &mut Text)>,
) {
    let (screen, mut root, mut image) = root.into_inner();
    if state.step == Step::Connected {
        root.display = Display::None;
        return;
    }
    root.display = Display::Flex;
    let view = window.resolution.size().max(Vec2::ONE);
    let size = view * (screen.0 / view).min_element();
    let start = (screen.0 - size) * vec2(0.64, 0.5);
    image.rect = Some(Rect::from_corners(start, start + size));
    for (caption, mut text) in &mut titles {
        if matches!(caption, Caption::Title) {
            text.set_if_neq(Text::new(state.title()));
        }
    }
    for (c, mut text) in &mut texts {
        text.set_if_neq(Text::new(state.line(c.0)));
    }
    for (&c, cursor, mut node, mut color, mut border) in &mut rows {
        node.display = if state.line(c).is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if let Control::Row(i) = c {
            let pick = state.step == Step::Pick;
            let occupied = pick && state.roles.iter().any(|r| r["slot"] == i + 1);
            node.left = unit(if pick { f32::from(i % 2) * 245. } else { 0. });
            node.top = unit(if pick {
                234. + f32::from(i / 2) * 92.
            } else {
                240. + f32::from(i) * 65.
            });
            node.width = unit(if pick { 232. } else { 396. });
            node.height = unit(if pick { 80. } else { 54. });
            node.padding = UiRect::horizontal(unit(if pick { 9. } else { 16. }));
            node.border.left = unit(if occupied { 4. } else { 1. });
            node.border_radius = BorderRadius::all(unit(4.));
            let active = state.active(c)
                || matches!(state.step, Step::Create(_)) && i == 1
                || cursor.cursor_over;
            color.0 = if active {
                Color::srgba_u8(20, 76, 77, 230)
            } else if occupied {
                Color::srgba_u8(12, 55, 62, 243)
            } else {
                FIELD
            };
            *border = BorderColor::all(if active {
                GOLD
            } else if occupied {
                JADE
            } else {
                Color::srgb_u8(91, 132, 126)
            });
        }
    }
}
