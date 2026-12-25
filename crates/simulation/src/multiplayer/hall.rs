//! One input owner and one HUD for the native clients.
use super::*;
use bevy::ui::RelativeCursorPosition;
use bevy::{input::keyboard::KeyboardInput, window::Ime};
#[derive(Resource, Default)]
struct Hall {
    team: bool,
    context: Option<(String, Vec2)>,
    idle: f32,
    shift: Vec2,
    drag: Option<Vec2>,
    lines: usize,
    opacity: usize,
    open: bool,
    form: market::Form,
    channel: usize,
    tab: usize,
    offset: usize,
    target: String,
    text: String,
    editing_target: bool,
    composing: bool,
    preedit: String,
    history: usize,
}
#[derive(Component, PartialEq, Eq, Clone, Copy)]
enum Part {
    Root,
    Feed(usize),
    Title,
    Log,
    Row(usize),
    Target,
    Entry,
    Action(usize),
}
#[derive(Component)]
struct HallRoot;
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
const TABS: [&str; 6] = ["队伍", "好友", "公会", "首领", "交易", "托管"];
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
#[path = "dock.rs"]
mod dock;
const CHANNELS: [&str; 6] = ["附近", "世界", "队伍", "私聊", "公会", "信息"];
pub(super) fn install(app: &mut App) {
    app.insert_resource(Hall {
        channel: 1,
        ..default()
    })
    .add_systems(PostStartup, (setup, dock::setup))
    .add_systems(
        PreUpdate,
        dock::pointer
            .after(receive)
            .after(bevy::ui::UiSystems::Focus)
            .before(input),
    )
    .add_systems(Update, dock::draw)
    .add_systems(
        PreUpdate,
        input
            .after(receive)
            .after(bevy::ui::UiSystems::Focus)
            .after(bevy::ui_widgets::ImeSystems::HandleEvents)
            .before(crate::native_online::OnlineInput)
            .before(crate::settings::MenuInput),
    )
    .add_systems(Update, draw);
}
fn setup(mut cmd: Commands, ink: Res<crate::hud::Ink>) {
    let gold = Color::srgb_u8(255, 212, 143);
    let font = TextFont::from_font_size(15.).with_font(ink.body.clone());
    cmd.spawn((
        Part::Root,
        HallRoot,
        GlobalZIndex(18),
        Node {
            position_type: PositionType::Absolute,
            left: px(14),
            bottom: px(8),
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
                bevy::text::LineHeight::Px(21.),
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
        for (i, label) in CHANNELS.iter().enumerate() {
            b.spawn((
                Part::Feed(i),
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(8 + i * 58),
                    top: px(35),
                    width: px(54),
                    height: px(24),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor::default(),
            ))
            .with_child((Text::new(*label), font.clone(), TextColor(gold)));
        }
        for (i, label) in BUTTONS.iter().enumerate() {
            b.spawn((
                Part::Action(i),
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(if i >= 16 {
                        8 + (i - 16) * 58
                    } else {
                        8 + (i % 4) * 87
                    }),
                    bottom: px(8 + (4 - i.min(16) / 4) * 31),
                    width: px(if i >= 16 { 54 } else { 83 }),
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
    fn chat(&self) -> bool {
        self.tab == 0 && !self.team
    }
    fn actions(&self) -> &'static [usize] {
        match self.tab {
            0 if self.team => &[4, 7, 8, 9, 11, 15],
            0 => &[14, 15],
            1 => &[0, 4, 5, 6, 1, 2, 3, 7, 8, 9, 15],
            2 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 15],
            3 => &[0, 4, 11, 15],
            4 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 14, 15],
            _ => &[0, 1, 2, 3],
        }
    }
    fn rows<'a>(&self, s: &'a Community) -> &'a [(String, String)] {
        match self.tab {
            1 => &s.roster.contacts,
            2 => &s.roster.members,
            _ => &[],
        }
    }
    fn select(&mut self, tab: usize) {
        self.team = false;
        self.form = default();
        self.tab = tab;
        self.offset = 0;
        self.editing_target =
            matches!(tab, 1..=3) || (tab == 0 && self.channel == 3 && self.target.is_empty());
        if tab == 2 {
            self.channel = 4;
        }
    }
    fn act(&mut self, i: usize, net: &mut Network) {
        use game_core::community::Action as A;
        if i >= 16 {
            self.select(i - 16);
            if self.tab == 4 {
                net.operations.push(Operation::Social(Social::Browse(0)));
                self.text.clear();
            }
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
        if self.tab == 5 {
            match i {
                0 => self.form.ready = true,
                1 if self.form.ready => {
                    net.operations.push(Operation::Social(Social::Host(true)));
                    self.form.ready = false;
                }
                2 => {
                    net.operations.push(Operation::Social(Social::Host(false)));
                    self.form.ready = false;
                }
                3 => self.open = false,
                _ => {}
            }
            return;
        }
        if self.tab == 4 {
            if i != 10 {
                self.form.pending = None;
                self.form.tip.clear()
            }
            match i {
                0..=5 => {
                    if self.form.submit(i,&target,&self.text,net).is_none(){
                        self.form.tip="请检查参数或刷新当前页单号".into()
                    }
                }
                6..=8 => {
                    if i==6 {self.form.page=self.form.page.saturating_sub(1)}
                    else if i==7 {self.form.page=self.form.page.saturating_add(1)}
                    net.operations.push(Operation::Social(Social::Browse(self.form.page)));
                }
                9 => {self.target.clear();self.text.clear();}
                10 => if let Some((nonce,op))=self.form.pending.take(){
                    net.operations.push(Operation::Social(Social::Market(nonce,op)));
                    self.form.page=0;
                    self.form.tip.clear();
                },
                12 => self.editing_target=true,
                13 => self.editing_target=false,
                14 => self.form.tip = "面交先填角色名，靠近至 5 米内。\n参数用空格分隔，点操作后再确认。\n面交 物品 数量 总价（60 秒内买断）\n上拍 物品 数量 起价 一口价（可省）\n竞价 单号 总价 · 买断或撤单只填单号\n拍卖 24 小时，超价退款和成交后点领取。".into(),
                15 => self.open=false,
                _ => {}
            }
            return;
        }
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
                self.history = 0;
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
                if self.channel == 5 {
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
        self.form.pending = None;
        if self.editing_target {
            &mut self.target
        } else {
            &mut self.text
        }
    }
}
#[derive(bevy::ecs::system::SystemParam)]
struct HallKeyboard<'w, 's> {
    events: MessageReader<'w, 's, KeyboardInput>,
    ime: MessageReader<'w, 's, Ime>,
    logical_keys: Option<Res<'w, ButtonInput<bevy::input::keyboard::Key>>>,
    clipboard: Option<ResMut<'w, bevy::clipboard::Clipboard>>,
}

#[allow(clippy::too_many_arguments)]
fn input(
    mut hall: ResMut<Hall>,
    mut net: ResMut<Network>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut keyboard: HallKeyboard,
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
        *hall = Hall {
            channel: 1,
            ..default()
        };
        keyboard.events.clear();
        keyboard.ime.clear();
        return;
    }
    if menu.blocks_game() || panels.blocks() || v.map || v.reading {
        hall.open = false;
        hall.preedit.clear();
        hall.composing = false;
        window.ime_enabled = false;
        keyboard.events.clear();
        keyboard.ime.clear();
        return;
    }
    if std::mem::take(&mut net.show_host) {
        hall.select(5);
        hall.open = true;
    }
    let was = hall.open;
    if hall.offset >= hall.rows(&net.social).len() {
        hall.offset = 0;
    }

    for (p, interaction) in &buttons {
        if !interaction.cursor_over || !mouse.just_pressed(MouseButton::Left) {
            continue;
        }
        match *p {
            Part::Feed(channel) => {
                hall.channel = channel;
                hall.history = 0;
                hall.select(0);
                hall.preedit.clear();
            }
            Part::Title => {
                hall.open = !hall.open;
                if hall.open {
                    hall.select(0);
                }
            }
            Part::Row(i) if was && hall.tab == 4 => {
                if let Some((id, _)) = net
                    .social
                    .market
                    .lines()
                    .nth(i + 1)
                    .and_then(|l| l.strip_prefix('#'))
                    .and_then(|l| l.split_once(' '))
                {
                    hall.form.pending = None;
                    hall.form.tip.clear();
                    hall.text = id.to_string();
                    hall.editing_target = false;
                    hall.preedit.clear();
                }
            }
            Part::Row(i) if was => {
                if let Some((name, _)) = hall.rows(&net.social).get(hall.offset + i) {
                    hall.target = name.clone();
                    hall.editing_target = hall.tab == 1;
                    hall.preedit.clear();
                }
            }
            Part::Entry => {
                hall.editing_target = false;
                hall.preedit.clear();
            }
            Part::Target => {
                hall.editing_target = true;
                hall.preedit.clear();
            }
            Part::Action(i) if was => {
                hall.act(i, &mut net);
                if i == 14 && hall.chat() && hall.text.is_empty() {
                    hall.open = false;
                }
            }
            _ => (),
        }
    }
    if !was {
        if keys.just_pressed(KeyCode::Enter) {
            hall.select(0);
            hall.open = true;
        }
        hall.preedit.clear();
        hall.composing = false;
        keyboard.events.clear();
        keyboard.ime.clear();
    } else {
        let mut ime_busy = hall.composing || !hall.preedit.is_empty();
        for msg in keyboard.ime.read() {
            match msg {
                Ime::Commit { value, .. } => {
                    let clean = crate::login::strip_controls(value);
                    hall.field().push_str(&clean);
                    hall.preedit.clear();
                    hall.composing = false;
                    ime_busy = true;
                }
                Ime::Preedit { value, .. } => {
                    hall.preedit = crate::login::strip_controls(value);
                    hall.composing = !hall.preedit.is_empty();
                    ime_busy = true;
                }
                Ime::Disabled { .. } => {
                    if hall.composing || !hall.preedit.is_empty() {
                        ime_busy = true;
                    }
                    hall.preedit.clear();
                    hall.composing = false;
                }
                Ime::Enabled { .. } => {
                    hall.preedit.clear();
                }
            }
        }
        let mods = crate::native_online::Modifiers::read(&keys, keyboard.logical_keys.as_deref());
        for ev in keyboard.events.read().filter(|e| e.state.is_pressed()) {
            if ime_busy {
                continue;
            }
            if mods.is_paste(ev) {
                if !ev.repeat
                    && let Some(clipboard) = keyboard.clipboard.as_deref_mut()
                    && let Some(Ok(text)) = clipboard.fetch_text().poll_result()
                {
                    let clean = crate::login::strip_controls(if hall.editing_target {
                        text.trim()
                    } else {
                        &text
                    });
                    hall.field().push_str(&clean);
                }
                continue;
            }
            if mods.is_clear(ev) {
                hall.field().clear();
                continue;
            }
            match ev.key_code {
                KeyCode::Escape if !ev.repeat => {
                    hall.preedit.clear();
                    hall.open = false;
                }
                KeyCode::Tab
                    if !ev.repeat
                        && (matches!(hall.tab, 2 | 4) || hall.chat() && hall.channel == 3) =>
                {
                    hall.preedit.clear();
                    hall.editing_target = !hall.editing_target;
                }
                KeyCode::Enter if !ev.repeat => {
                    if hall.editing_target && (hall.chat() || matches!(hall.tab, 2 | 4)) {
                        hall.editing_target = false;
                    } else if hall.chat() || hall.tab == 2 {
                        hall.act(14, &mut net);
                        if hall.chat() && hall.text.is_empty() {
                            hall.open = false;
                            break;
                        }
                    }
                }
                KeyCode::PageUp => {
                    hall.history =
                        (hall.history + 1).min(net.logs[hall.channel].len().saturating_sub(1))
                }
                KeyCode::PageDown => hall.history = hall.history.saturating_sub(1),
                KeyCode::Backspace => {
                    hall.field().pop();
                }
                _ => {
                    if !mods.shortcut()
                        && let Some(text) = ev.text.as_deref().or_else(|| match &ev.logical_key {
                            bevy::input::keyboard::Key::Character(s) => Some(s.as_str()),
                            _ => None,
                        })
                    {
                        hall.field()
                            .extend(text.chars().filter(|c| !c.is_control()));
                    }
                }
            }
        }
        let field = if hall.editing_target {
            &mut hall.target
        } else {
            &mut hall.text
        };
        if let Some((at, _)) = field.char_indices().nth(80) {
            field.truncate(at);
        }
    }
    if !hall.open {
        hall.form = default();
        hall.preedit.clear();
        hall.composing = false;
    }
    if was || hall.open {
        keys.reset_all();
    }
    window.ime_enabled = hall.open;
    if hall.open {
        window.ime_position = Vec2::new(24.0, (window.resolution.height() - 48.0).max(24.0));
    }
}
type HallNode<'a> = (
    &'a Part,
    &'a mut Node,
    &'a Children,
    Option<&'a RelativeCursorPosition>,
    Option<&'a mut BackgroundColor>,
);
fn draw(
    (hall, net): (Res<Hall>, Res<Network>),
    mut nodes: Query<HallNode>,
    window: Single<&Window>,
    mut root: Single<&mut UiTransform, With<HallRoot>>,
    player: Single<(&Bag, &Visit), With<LocalPlayer>>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
    (menu, panels): (Res<crate::settings::Menu>, Res<crate::panels::Panels>),
) {
    let (bag, v) = player.into_inner();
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
            let chat = !hall.open || hall.chat();
            let rows = if hall.open {
                hall.actions().len().div_ceil(4)
            } else {
                0
            };
            node.padding.bottom = px(6 + rows * 31);
            node.width = px(362);
            let size = window.resolution.size();
            let k = crate::hud::scale(size).min(1.);
            root.scale = Vec2::splat(k);
            let height = if chat {
                chat_height(&hall)
            } else {
                280. + rows as f32 * 31.
            };
            let anchor = if chat {
                vec2(12., 8.) * k + hall.shift
            } else {
                (size - vec2(362., height) * k) * 0.5
            };
            let anchor = anchor.clamp(Vec2::ZERO, (size - vec2(362., height) * k).max(Vec2::ZERO));
            node.left = px(anchor.x - 181. * (1. - k));
            node.bottom = px(anchor.y - height * 0.5 * (1. - k));
            if let Some(mut bg) = bg {
                let alpha = if !chat {
                    247
                } else if hall.idle > 5. && !hall.open {
                    78
                } else {
                    [204, 146, 238][hall.opacity]
                };
                bg.0 = Color::srgba_u8(6, 29, 37, alpha);
            }
            continue;
        }
        let chat = !hall.open || hall.chat();
        let visible = match *part {
            Part::Feed(_) => chat,
            Part::Row(_) => {
                hall.open
                    && (matches!(hall.tab, 1 | 2)
                        || hall.tab == 4
                            && !hall.form.tip.contains('\n')
                            && hall.form.pending.is_none())
            }
            Part::Target => hall.open && hall.tab != 5 && (!chat || hall.channel == 3),
            Part::Entry => hall.open && (chat || matches!(hall.tab, 2 | 4)),
            Part::Action(i) => hall.open && hall.actions().contains(&i),
            _ => true,
        };
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if !visible {
            continue;
        }
        if let Part::Action(i) = *part {
            let actions = hall.actions();
            let slot = actions.iter().position(|v| *v == i).unwrap();
            let cols = actions.len().min(4);
            node.left = px(8 + slot % cols * (348 / cols));
            node.width = px(348 / cols - 4);
            node.bottom = px(7 + (actions.len().div_ceil(4) - 1 - slot / cols) * 31);
        }
        if *part == Part::Log {
            node.margin.top = px(if chat { 29 } else { 0 });
            node.height = px(if chat { line_count(&hall) * 21 } else { 154 });
        }
        let label = match *part {
            Part::Feed(channel) => {
                if let Some(mut bg) = bg {
                    bg.0 = if channel == hall.channel {
                        Color::srgb_u8(23, 100, 94)
                    } else {
                        Color::srgb_u8(28, 59, 67)
                    }
                }
                continue;
            }
            Part::Log if chat => feed(&net, hall.channel, hall.history, line_count(&hall)),
            Part::Log if hall.tab == 4 => {
                if hall.form.pending.is_none() && !hall.form.tip.contains('\n') {
                    format!(
                        "{}\n{}",
                        s.market.lines().next().unwrap_or("正在读取交易行"),
                        if hall.form.tip.is_empty() {
                            "点选货品填入单号，竞价时追加总价"
                        } else {
                            &hall.form.tip
                        }
                    )
                } else if hall.form.tip.contains('\n') {
                    hall.form.tip.clone()
                } else {
                    format!(
                        "{}\n{}\n{}",
                        s.market,
                        if hall.form.pending.is_some() {
                            "请确认以下操作"
                        } else {
                            s.messages.back().map_or("", String::as_str)
                        },
                        hall.form.tip
                    )
                }
            }
            Part::Log if hall.tab == 5 => {
                let map = if let crate::scene::Scene::Field(r) = v.scene {
                    r.name()
                } else {
                    "请到普通野外"
                };
                format!(
                    "{} · {} · 余 {}分{}秒\n{} ×{} · 每趟补药最多10份\n断线即停，正常掉落按原规则交易。\n{}\n{}",
                    map,
                    if s.hosting { "托管中" } else { "未托管" },
                    s.remaining / 60,
                    s.remaining % 60,
                    bag.quick.name(),
                    bag.count(bag.quick),
                    if hall.form.ready {
                        "请点击确认开启，移动或出招立即接管"
                    } else {
                        "每账号滚动24小时最多12小时"
                    },
                    s.report
                )
            }
            Part::Title if chat => format!(
                "{} 线   ·   {}     {}",
                s.line,
                CHANNELS[hall.channel],
                if hall.open { "收起" } else { "Enter 聊天" }
            ),
            Part::Title => format!(
                "{}    ·    {} 线                                关闭",
                TABS[hall.tab], s.line
            ),
            Part::Row(i) if hall.tab == 4 => {
                let Some(lot) = s.market.lines().nth(i + 1) else {
                    node.display = Display::None;
                    continue;
                };
                if let Some(mut bg) = bg {
                    bg.0 = if interaction.is_some_and(|p| p.cursor_over) {
                        Color::srgb_u8(23, 100, 94)
                    } else {
                        Color::srgb_u8(28, 59, 67)
                    };
                }
                lot.to_string()
            }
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
            Part::Log if hall.tab == 3 => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let left = 900 - now % 900;
                format!(
                    "风雷原    ·    天衡执令使     {} 线\n下一轮约 {:02}:{:02}    ·    满级城内报名\n击中后请留在附近，存活至击败。\n每轮可领一次    巅峰 +4000  砂 +10\n{}",
                    s.line,
                    left / 60,
                    left % 60,
                    history(s, hall.history)
                )
            }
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
                format!("{}\n{}", info, feed(&net, hall.channel, hall.history, 6))
            }
            Part::Target => {
                let shown = if hall.editing_target && !hall.preedit.is_empty() {
                    format!("{}{}", hall.target, hall.preedit)
                } else {
                    hall.target.clone()
                };
                format!(
                    "{} {}    {}",
                    if hall.editing_target { "▶" } else { " " },
                    if hall.tab == 2 {
                        "角色名 / 会名"
                    } else {
                        "角色名 / 线号"
                    },
                    tail(&shown, 11)
                )
            }
            Part::Entry => {
                let shown = if !hall.editing_target && !hall.preedit.is_empty() {
                    format!("{}{}", hall.text, hall.preedit)
                } else {
                    hall.text.clone()
                };
                format!(
                    "{} {}   {}",
                    if hall.editing_target { " " } else { "▶" },
                    if hall.tab == 4 {
                        "参数"
                    } else if hall.channel == 5 {
                        "信息只读"
                    } else if hall.channel == 4 {
                        "公会"
                    } else {
                        BUTTONS[hall.channel]
                    },
                    tail(&shown, 16)
                )
            }
            Part::Action(i) => {
                if let Some(mut bg) = bg {
                    bg.0 = if interaction.is_some_and(|x| x.cursor_over) {
                        Color::srgb_u8(23, 100, 94)
                    } else {
                        Color::srgb_u8(28, 59, 67)
                    }
                }
                [BUTTONS, FRIENDS, GUILD, BOSS, market::MARKET, market::HOST][hall.tab][i]
                    .to_string()
            }
            _ => continue,
        };
        if let Ok((mut text, mut color)) = texts.get_mut(kids[0]) {
            if *part == Part::Log {
                let [r, g, b] = if chat {
                    [
                        [213, 235, 217],
                        [255, 222, 150],
                        [111, 231, 255],
                        [255, 174, 222],
                        [125, 237, 175],
                        [193, 203, 211],
                    ][hall.channel]
                } else {
                    [219, 236, 224]
                };
                color.set_if_neq(TextColor(Color::srgb_u8(r, g, b)));
            }
            if text.0 != label {
                text.0 = label;
            }
        }
    }
}

fn line_count(h: &Hall) -> usize {
    if h.open {
        6 + h.lines * 2
    } else {
        3 + h.lines * 2
    }
}
fn chat_height(h: &Hall) -> f32 {
    (70 + line_count(h) * 21
        + if h.open {
            60 + if h.channel == 3 { 29 } else { 0 }
        } else {
            0
        }) as f32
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
    wrap_log(&s.messages, offset, 6)
}
fn wrap_log(messages: &std::collections::VecDeque<String>, offset: usize, limit: usize) -> String {
    logged_lines(messages, offset, limit)
        .into_iter()
        .map(|(line, _)| line)
        .collect::<Vec<_>>()
        .join("\n")
}
// Associate wrapped lines with their original server message. Never treat a
// channel-like prefix pasted into the body as an independent sender.
fn logged_lines(
    messages: &std::collections::VecDeque<String>,
    offset: usize,
    limit: usize,
) -> Vec<(String, &str)> {
    let mut lines = vec![];
    for message in messages.iter().rev().skip(offset) {
        let mut width = 0;
        let mut line = String::new();
        for c in message.chars() {
            let size = if c.is_ascii() { 1 } else { 2 };
            if width + size > 42 {
                lines.push((std::mem::take(&mut line), message.as_str()));
                width = 0;
            }
            line.push(c);
            width += size;
        }
        lines.push((line, message.as_str()));
        if lines.len() >= limit {
            break;
        }
    }
    lines.truncate(limit);
    lines
}
fn feed(net: &Network, channel: usize, offset: usize, n: usize) -> String {
    let visible = wrap_log(&net.logs[channel], offset, n);
    if visible.is_empty() {
        return [
            "附近暂无消息",
            "世界暂无消息",
            "队伍暂无消息",
            "暂无私聊",
            "公会暂无消息",
            "战斗与拾取信息将在此显示",
        ][channel]
            .into();
    }
    visible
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

    #[test]
    fn hall_ime_survives_text_input_plugin_and_handles_chinese_and_shortcuts() {
        use bevy::{
            input::{ButtonState, InputPlugin, keyboard::Key},
            input_focus::{InputDispatchPlugin, InputFocusPlugin},
            window::PrimaryWindow,
        };
        let mut app = App::new();
        app.add_plugins((
            bevy::time::TimePlugin,
            InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            bevy::clipboard::ClipboardPlugin,
            bevy::ui_widgets::TextInputPlugin,
        ))
        .init_resource::<bevy::ui::UiScale>()
        .init_resource::<bevy::picking::events::PointerState>()
        .init_resource::<crate::settings::Menu>()
        .init_resource::<crate::panels::Panels>()
        .add_message::<Ime>()
        .add_message::<bevy::picking::events::PointerRelease>()
        .configure_sets(
            PreUpdate,
            bevy::ui::UiSystems::Focus.after(bevy::input::InputSystems),
        );
        let mut net = Network {
            epoch: 1,
            ..default()
        };
        net.social.line = 1;
        app.insert_resource(net);
        app.insert_resource(Hall {
            channel: 1,
            open: true,
            ..default()
        });
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        app.world_mut().spawn((LocalPlayer, Visit::default()));
        app.add_systems(
            PreUpdate,
            input
                .after(bevy::ui::UiSystems::Focus)
                .after(bevy::ui_widgets::ImeSystems::HandleEvents),
        );

        app.update();
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);

        app.world_mut().write_message(Ime::Preedit {
            window,
            value: "qing".into(),
            cursor: Some((4, 4)),
        });
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        assert!(app.world().resource::<Hall>().open);
        assert_eq!(app.world().resource::<Hall>().preedit, "qing");

        app.world_mut().write_message(Ime::Commit {
            window,
            value: "青墨剑客\r\n".into(),
        });
        app.update();
        assert_eq!(app.world().resource::<Hall>().text, "青墨剑客");
        assert!(app.world().resource::<Hall>().preedit.is_empty());

        let clipboard_ok = app
            .world_mut()
            .resource_mut::<bevy::clipboard::Clipboard>()
            .set_text("　萧晚照\r\n")
            .is_ok();
        let (mod_code, mod_key) = if cfg!(target_os = "macos") {
            (KeyCode::SuperLeft, Key::Super)
        } else {
            (KeyCode::ControlLeft, Key::Control)
        };
        app.world_mut().write_message(KeyboardInput {
            key_code: mod_code,
            logical_key: mod_key.clone(),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyV,
            logical_key: Key::Character("v".into()),
            state: ButtonState::Pressed,
            text: Some("v".into()),
            repeat: false,
            window,
        });
        app.update();
        let expected = if clipboard_ok {
            "青墨剑客　萧晚照"
        } else {
            "青墨剑客"
        };
        assert_eq!(app.world().resource::<Hall>().text, expected);

        app.world_mut().write_message(KeyboardInput {
            key_code: mod_code,
            logical_key: mod_key,
            state: ButtonState::Released,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        assert!(!app.world().resource::<Hall>().open);
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
    }
}
