//! One input owner and one HUD for the native and browser clients.
use super::*;
use bevy::ui::RelativeCursorPosition;
use bevy::{input::keyboard::KeyboardInput, window::Ime};
#[derive(Resource, Default)]
struct Hall {
    open: bool,
    channel: usize,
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
        for (i, label) in BUTTONS.iter().enumerate() {
            b.spawn((
                Part::Action(i),
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(8 + (i % 4) * 87),
                    bottom: px(8 + (3 - i / 4) * 31),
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
    fn act(&mut self, i: usize, net: &mut Network) {
        use Social::*;
        let target = self.target.trim().to_string();
        let a = match i {
            0..=3 => {
                self.channel = i;
                self.editing_target = i == 3 && target.is_empty();
                return;
            }
            4 => Invite(target),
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
    for (p, interaction) in &buttons {
        if !interaction.cursor_over || !mouse.just_pressed(MouseButton::Left) {
            continue;
        }
        match *p {
            Part::Title => hall.open = !hall.open,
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
            node.padding.bottom = px(if hall.open { 134 } else { 4 });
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
                if s.invite.is_some() {
                    "收到邀请"
                } else {
                    "江湖"
                },
                if hall.open { "收起" } else { "Enter" }
            ),
            Part::Log => {
                let party = s
                    .party
                    .iter()
                    .map(|m| m.1.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ");
                let info = if let Some((_, n)) = &s.invite {
                    format!("{n} 邀请你组队")
                } else if party.is_empty() {
                    "独行   ·   输入角色名邀请，输入数字换线".into()
                } else {
                    format!("队长  {party}")
                };
                format!("{}\n{}", info, history(s, hall.history))
            }
            Part::Target => format!(
                "{} 角色名 / 线号    {}",
                if hall.editing_target { "▶" } else { " " },
                tail(&hall.target, 11)
            ),
            Part::Entry => format!(
                "{} {}   {}",
                if hall.editing_target { " " } else { "▶" },
                BUTTONS[hall.channel],
                tail(&hall.text, 16)
            ),
            Part::Action(i) => {
                if let Some(mut bg) = bg {
                    bg.0 = if hall.channel == i || interaction.is_some_and(|x| x.cursor_over) {
                        Color::srgb_u8(23, 100, 94)
                    } else {
                        Color::srgb_u8(28, 59, 67)
                    }
                }
                continue;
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
