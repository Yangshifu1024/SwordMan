//! One input owner and one HUD for the native and browser clients.
use super::*;
use bevy::ui::RelativeCursorPosition;
use bevy::{input::keyboard::KeyboardInput, window::Ime};
#[derive(Resource, Default)]
struct Hall {
    open: bool,
    channel: usize,
    tab: usize,
    offset: usize,
    target: String,
    text: String,
    editing_target: bool,
    composing: bool,
    history: usize,
}
#[derive(Component, PartialEq, Eq, Clone, Copy)]
enum Part {
    Root,
    Title,
    Log,
    Row(usize),
    Target,
    Entry,
    Action(usize),
}
const BUTTONS: [&str; 16] = [
    "附近",
    "世界",
    "队伍",
    "私聊",
    "邀请",
    "接受",
    "拒绝",
    "离队",
    "转让",
    "解散",
    "屏蔽",
    "换线",
    "角色名",
    "写消息",
    "发送",
    "关闭",
];
const TABS: [&str; 4] = ["江湖", "好友", "公会", "世界首领"];
const FRIENDS: [&str; 16] = [
    "申请好友",
    "接受",
    "拒绝",
    "删除好友",
    "邀请组队",
    "私聊",
    "屏蔽切换",
    "清空名字",
    "上一页",
    "下一页",
    "江湖",
    "公会",
    "角色名",
    "写消息",
    "发送",
    "关闭",
];
const GUILD: [&str; 16] = [
    "创建公会",
    "申请入会",
    "批准",
    "拒绝",
    "管理切换",
    "移交会长",
    "移出",
    "发布公告",
    "上一页",
    "下一页",
    "退出公会",
    "解散公会",
    "角色/会名",
    "公会发言",
    "发送",
    "关闭",
];
const BOSS: [&str; 16] = [
    "参加首领",
    "附近",
    "队伍",
    "世界",
    "邀请组队",
    "接受",
    "拒绝",
    "离队",
    "江湖",
    "好友",
    "公会",
    "换线",
    "角色名",
    "写消息",
    "发送",
    "关闭",
];
pub(super) fn install(app: &mut App) {
    app.init_resource::<Hall>()
        .add_systems(PostStartup, setup)
        .add_systems(
            PreUpdate,
            input
                .after(receive)
                .after(bevy::ui::UiSystems::Focus)
                .before(crate::settings::MenuInput),
        )
        .add_systems(Update, draw);
}
fn setup(mut cmd: Commands, ink: Res<crate::hud::Ink>) {
    let gold = Color::srgb_u8(255, 212, 143);
    let font = TextFont::from_font_size(15.).with_font(ink.body.clone());
    cmd.spawn((
        Part::Root,
        GlobalZIndex(18),
        Node {
            position_type: PositionType::Absolute,
            left: px(14),
            bottom: px(154),
            display: Display::None,
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(8)),
            border: UiRect::all(px(1)),
            row_gap: px(5),
            ..default()
        },
        BorderColor::all(Color::srgb_u8(158, 129, 84)),
        BackgroundColor(Color::srgba_u8(6, 29, 37, 243)),
    ))
    .with_children(|b| {
        for part in [Part::Title, Part::Log, Part::Target, Part::Entry] {
            b.spawn((
                part,
                RelativeCursorPosition::default(),
                Node {
                    width: px(344),
                    height: px(if part == Part::Log { 154 } else { 24 }),
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_child((
                Text::default(),
                font.clone(),
                TextColor(if part == Part::Title {
                    gold
                } else {
                    Color::srgb_u8(219, 236, 224)
                }),
            ));
        }
        for i in 0..3 {
            b.spawn((
                Part::Row(i),
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(103 + i * 29),
                    left: px(8),
                    width: px(344),
                    height: px(26),
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(px(9)),
                    ..default()
                },
                BackgroundColor::default(),
            ))
            .with_child((Text::default(), font.clone(), TextColor(gold)));
        }
        for (i, label) in BUTTONS.iter().chain(&TABS).enumerate() {
            b.spawn((
                Part::Action(i),
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(8 + (i % 4) * 87),
                    bottom: px(8 + (4 - i / 4) * 31),
                    width: px(83),
                    height: px(27),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor::default(),
            ))
            .with_child((Text::new(*label), font.clone(), TextColor(gold)));
        }
    });
}
impl Hall {
    fn rows<'a>(&self, s: &'a Community) -> &'a [(String, String)] {
        match self.tab {
            1 => &s.roster.contacts,
            2 => &s.roster.members,
            _ => &[],
        }
    }
    fn select(&mut self, tab: usize) {
        self.tab = tab;
        self.offset = 0;
        self.editing_target = matches!(tab, 1 | 2);
        if tab == 2 {
            self.channel = 4;
        }
    }
    fn act(&mut self, i: usize, net: &mut Network) {
        use game_core::community::Action as A;
        if i >= 16 {
            self.select(i - 16);
            return;
        }
        if matches!(self.tab, 1 | 2) && (i == 8 || i == 9) {
            self.offset = if i == 8 {
                self.offset.saturating_sub(3)
            } else {
                (self.offset + 3).min(self.rows(&net.social).len().saturating_sub(1) / 3 * 3)
            };
            return;
        }
        let target = self.target.trim().to_string();
        let action = match (self.tab, i) {
            (1, 0) => Some(A::Request),
            (1, 1) => Some(A::Accept),
            (1, 2) => Some(A::Decline),
            (1, 3) => Some(A::Remove),
            (1, 6) => Some(A::Block),
            (2, 0) => Some(A::Found),
            (2, 1) => Some(A::Apply),
            (2, 2) => Some(A::Approve),
            (2, 3) => Some(A::Deny),
            (2, 4) => Some(A::Promote),
            (2, 5) => Some(A::Transfer),
            (2, 6) => Some(A::Expel),
            (2, 7) => Some(A::Notice),
            (2, 10) => Some(A::Leave),
            (2, 11) => Some(A::Disband),
            _ => None,
        };
        if let Some(action) = action {
            let value = if matches!(action, A::Notice) {
                std::mem::take(&mut self.text)
            } else {
                target
            };
            net.operations
                .push(Operation::Social(Social::Directory(action, value)));
            return;
        }
        let i = match (self.tab, i) {
            (1, 5) => {
                self.select(0);
                3
            }
            (1, 7) => {
                self.target.clear();
                self.editing_target = true;
                return;
            }
            (1, 10 | 11) => {
                self.select(if i == 10 { 0 } else { 2 });
                return;
            }
            (2, 13) => {
                self.channel = 4;
                self.editing_target = false;
                return;
            }
            (3, 0) => {
                net.operations.push(Operation::Social(Social::Raid));
                self.open = false;
                return;
            }
            (3, 1..=3) => [0, 0, 2, 1][i],
            (3, 8..=10) => {
                self.select(i - 8);
                return;
            }
            _ => i,
        };
        use Social::*;
        let target = self.target.trim().to_string();
        let a = match i {
            0..=3 => {
                self.channel = i;
                self.editing_target = i == 3 && target.is_empty();
                return;
            }
            4 => Invite(target),
            5 | 6 if net.social.proposal.is_some() => Ready(net.social.proposal.unwrap().0, i == 5),
            5 => Accept,
            6 => Reject,
            7 => Leave,
            8 => Lead(target),
            9 => Disband,
            10 => Block(target),
            11 => {
                let Ok(line) = target.parse() else {
                    self.editing_target = true;
                    self.target.clear();
                    return;
                };
                Line(line)
            }
            12 => {
                self.editing_target = true;
                return;
            }
            13 => {
                self.editing_target = false;
                return;
            }
            14 => {
                if self.text.trim().is_empty() {
                    return;
                }
                let channel = match self.channel {
                    0 => Channel::Nearby,
                    1 => Channel::World,
                    2 => Channel::Team,
                    4 => Channel::Guild,
                    _ => Channel::Direct(target),
                };
                self.history = 0;
                Say(channel, std::mem::take(&mut self.text))
            }
            _ => {
                self.open = false;
                return;
            }
        };
        if matches!(a, Social::Ready(..)) {
            self.open = false;
        }
        net.operations.push(Operation::Social(a));
    }
    fn field(&mut self) -> &mut String {
        if self.editing_target {
            &mut self.target
        } else {
            &mut self.text
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn input(
    mut hall: ResMut<Hall>,
    mut net: ResMut<Network>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut events: MessageReader<KeyboardInput>,
    mut ime: MessageReader<Ime>,
    mut window: Single<&mut Window>,
    buttons: Query<(&Part, &RelativeCursorPosition)>,
    mouse: Res<ButtonInput<MouseButton>>,
    menu: Res<crate::settings::Menu>,
    panels: Res<crate::panels::Panels>,
    v: Single<&Visit, With<LocalPlayer>>,
) {
    if net.epoch == 0 || net.social.line == 0 {
        if hall.open {
            window.ime_enabled = false;
        }
        *hall = default();
        events.clear();
        ime.clear();
        return;
    }
    if menu.blocks_game() || panels.blocks() || v.map || v.reading {
        hall.open = false;
        window.ime_enabled = false;
        events.clear();
        ime.clear();
        return;
    }
    let was = hall.open;
    if hall.offset >= hall.rows(&net.social).len() {
        hall.offset = 0;
    }
    if net.social.proposal.is_some() && hall.tab != 0 {
        hall.select(0);
    }

    for (p, interaction) in &buttons {
        if !interaction.cursor_over || !mouse.just_pressed(MouseButton::Left) {
            continue;
        }
        match *p {
            Part::Title => hall.open = !hall.open,
            Part::Row(i) if was => {
                if let Some((name, _)) = hall.rows(&net.social).get(hall.offset + i) {
                    hall.target = name.clone();
                    hall.editing_target = false;
                }
            }
            Part::Entry => hall.editing_target = false,
            Part::Target => hall.editing_target = true,
            Part::Action(i) if was => hall.act(i, &mut net),
            _ => (),
        }
    }
    if !was {
        if keys.just_pressed(KeyCode::Enter) {
            hall.open = true;
        }
        events.clear();
        ime.clear();
    } else {
        let mut composing = hall.composing;
        for msg in ime.read() {
            match msg {
                Ime::Commit { value, .. } => {
                    hall.field().push_str(value);
                    hall.composing = false;
                    composing = true;
                }
                Ime::Preedit { value, .. } => {
                    hall.composing = !value.is_empty();
                    composing |= hall.composing;
                }
                Ime::Disabled { .. } => hall.composing = false,
                _ => (),
            }
        }
        for ev in events.read().filter(|e| e.state.is_pressed() && !composing) {
            match ev.key_code {
                KeyCode::Escape => hall.open = false,
                KeyCode::Tab if !ev.repeat => hall.editing_target = !hall.editing_target,
                KeyCode::Enter if !ev.repeat => {
                    if hall.editing_target {
                        hall.editing_target = false
                    } else {
                        hall.act(14, &mut net)
                    }
                }
                KeyCode::PageUp => {
                    hall.history =
                        (hall.history + 1).min(net.social.messages.len().saturating_sub(1))
                }
                KeyCode::PageDown => hall.history = hall.history.saturating_sub(1),
                KeyCode::Backspace => {
                    hall.field().pop();
                }
                _ => {
                    if let Some(text) = &ev.text {
                        hall.field()
                            .extend(text.chars().filter(|c| !c.is_control()));
                    }
                }
            }
        }
        let field = hall.field();
        if let Some((at, _)) = field.char_indices().nth(80) {
            field.truncate(at);
        }
    }
    if was || hall.open {
        keys.reset_all();
    }
    window.ime_enabled = hall.open;
}
type HallNode<'a> = (
    &'a Part,
    &'a mut Node,
    &'a Children,
    Option<&'a RelativeCursorPosition>,
    Option<&'a mut BackgroundColor>,
);
fn draw(
    hall: Res<Hall>,
    net: Res<Network>,
    mut nodes: Query<HallNode>,
    mut texts: Query<&mut Text>,
    menu: Res<crate::settings::Menu>,
    panels: Res<crate::panels::Panels>,
    v: Single<&Visit, With<LocalPlayer>>,
) {
    let s = &net.social;
    for (part, mut node, kids, interaction, bg) in &mut nodes {
        if *part == Part::Root {
            node.display = if net.epoch == 0
                || s.line == 0
                || menu.blocks_game()
                || panels.blocks()
                || v.map
                || v.reading
            {
                Display::None
            } else {
                Display::Flex
            };
            node.padding.bottom = px(if hall.open { 165 } else { 4 });
            node.width = px(if hall.open { 362 } else { 164 });
            continue;
        }
        node.display = if hall.open || *part == Part::Title {
            Display::Flex
        } else {
            Display::None
        };
        if node.display == Display::None {
            continue;
        }
        if *part == Part::Title {
            node.width = px(if hall.open { 344 } else { 148 });
        }
        let label = match *part {
            Part::Title => format!(
                "{} 线  ·  {}  {}",
                s.line,
                if s.proposal.is_some() {
                    "秘境准备"
                } else if s.invite.is_some() {
                    "收到邀请"
                } else {
                    "江湖"
                },
                if hall.open { "收起" } else { "Enter" }
            ),
            Part::Row(i) => {
                let Some((name, state)) = hall.rows(s).get(hall.offset + i) else {
                    node.display = Display::None;
                    continue;
                };
                if let Some(mut bg) = bg {
                    bg.0 = if hall.target == *name || interaction.is_some_and(|p| p.cursor_over) {
                        Color::srgb_u8(23, 100, 94)
                    } else {
                        Color::srgb_u8(28, 59, 67)
                    };
                }
                format!("{}   ·   {state}", name)
            }
            Part::Log if matches!(hall.tab, 1 | 2) => {
                let rows = hall.rows(s);
                let title = if hall.tab == 1 {
                    "好友与申请"
                } else if s.roster.guild.is_empty() {
                    "输入会名创建或申请"
                } else {
                    &s.roster.guild
                };
                let msg = s.messages.back().map_or("", String::as_str);
                let notice = if hall.tab == 2 { &s.roster.notice } else { "" };
                format!(
                    "{title}   {} / {}   ·   {} 人\n{}\n{}",
                    hall.offset / 3 + 1,
                    rows.len().div_ceil(3).max(1),
                    rows.len(),
                    notice.chars().take(20).collect::<String>(),
                    msg.chars().take(21).collect::<String>()
                )
            }
            Part::Log if hall.tab == 3 => format!(
                "风雷原    ·    天衡执令使     {} 线\n每刻钟刷新，满级后在城内手动参加。\n击中首领后请留在附近，存活至击败。\n同轮各线共领一次，巅峰 +4000  砂 +10\n{}",
                s.line,
                history(s, hall.history)
            ),
            Part::Log => {
                let party = s
                    .party
                    .iter()
                    .map(|m| m.1.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ");
                let info = if let Some((_, t, ready)) = s.proposal {
                    format!(
                        "{} · {}",
                        t.name(),
                        if ready {
                            "已准备，等待队友"
                        } else {
                            "请选择接受或拒绝"
                        }
                    )
                } else if let Some((_, n)) = &s.invite {
                    format!("{n} 邀请你组队")
                } else if party.is_empty() {
                    "独行   ·   输入角色名邀请，输入数字换线".into()
                } else {
                    format!("队长  {party}")
                };
                format!("{}\n{}", info, history(s, hall.history))
            }
            Part::Target => format!(
                "{} {}    {}",
                if hall.editing_target { "▶" } else { " " },
                if hall.tab == 2 {
                    "角色名 / 会名"
                } else {
                    "角色名 / 线号"
                },
                tail(&hall.target, 11)
            ),
            Part::Entry => format!(
                "{} {}   {}",
                if hall.editing_target { " " } else { "▶" },
                if hall.channel == 4 {
                    "公会"
                } else {
                    BUTTONS[hall.channel]
                },
                tail(&hall.text, 16)
            ),
            Part::Action(i) => {
                if let Some(mut bg) = bg {
                    bg.0 = if (i == hall.tab + 16
                        || hall.tab == 0 && hall.channel < 4 && hall.channel == i)
                        || interaction.is_some_and(|x| x.cursor_over)
                    {
                        Color::srgb_u8(23, 100, 94)
                    } else {
                        Color::srgb_u8(28, 59, 67)
                    }
                }
                if i >= 16 {
                    continue;
                }
                [BUTTONS, FRIENDS, GUILD, BOSS][hall.tab][i].to_string()
            }
            _ => continue,
        };
        if let Ok(mut text) = texts.get_mut(kids[0]) {
            text.0 = label
        }
    }
}

fn tail(value: &str, limit: usize) -> &str {
    let offset = value
        .char_indices()
        .rev()
        .nth(limit - 1)
        .map_or(0, |(n, _)| n);
    &value[offset..]
}
// Keep the latest message intact even with a full backlog. Explicit breaks
// also handle a pasted word that has no natural line breaking opportunities.
fn history(s: &Community, offset: usize) -> String {
    let mut lines = vec![];
    for message in s.messages.iter().rev().skip(offset) {
        let mut width = 0;
        let mut line = String::new();
        for c in message.chars() {
            let size = if c.is_ascii() { 1 } else { 2 };
            if width + size > 42 {
                lines.push(std::mem::take(&mut line));
                width = 0;
            }
            line.push(c);
            width += size;
        }
        lines.push(line);
        if lines.len() >= 6 {
            break;
        }
    }
    lines.truncate(6);
    lines.join("\n")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_history_keeps_newest_long_message_and_composes_an_operation() {
        let mut s = Community::default();
        let long = format!(
            "〔私聊 → 甲乙丙丁戊己庚辛〕甲乙丙丁戊己庚辛  {}",
            "剑".repeat(80)
        );
        s.messages.push_back("旧消息".into());
        s.messages.push_back(long.clone());
        assert!(history(&s, 0).replace('\n', "").starts_with(&long));
        assert_eq!(history(&s, 1), "旧消息");
        assert_eq!(tail("甲乙丙", 2), "乙丙");
        let mut hall = Hall {
            target: "行者".into(),
            text: "wasd".into(),
            ..default()
        };
        let mut net = Network::default();
        hall.act(3, &mut net);
        hall.act(14, &mut net);
        assert!(
            matches!(&net.operations[..],[Operation::Social(Social::Say(Channel::Direct(to),msg))] if to=="行者"&&msg=="wasd")
        );
        assert!(hall.text.is_empty());
    }
}
