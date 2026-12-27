//! One input owner and one HUD for the native clients.
use super::*;
use crate::hud::layout::{self, Bottom, DEFAULT_CHAT};
use bevy::ui::RelativeCursorPosition;
use bevy::{input::keyboard::KeyboardInput, window::Ime};
#[path = "chat.rs"]
mod chat;
#[derive(Resource, Default)]
pub(crate) struct Hall {
    inbox: chat::Inbox,
    folded: bool,
    team: bool,
    context: Option<(String, Vec2)>,
    idle: f32,
    shift: Vec2,
    drag: Option<Vec2>,
    width: Option<f32>,
    resizing: Option<(Vec2, f32, usize)>,
    lines: Option<usize>,
    opacity: usize,
    open: bool,
    form: market::Form,
    channel: usize,
    tab: usize,
    hub: hub::State,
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
    Fold,
    Grip,
    Log,

    Target,
    Entry,
    Action(usize),
}
#[derive(Component)]
struct HallRoot;
#[path = "hub.rs"]
mod hub;
const TABS: [&str; 6] = ["队伍", "好友", "公会", "首领", "交易", "托管"];
#[path = "dock.rs"]
mod dock;
const CHANNELS: [&str; 6] = ["附近", "世界", "队伍", "私聊", "公会", "信息"];
pub(super) fn install(app: &mut App) {
    app.insert_resource(Hall {
        channel: 1,
        ..default()
    })
    .add_systems(PostStartup, (setup, dock::setup, hub::setup))
    .add_systems(
        PreUpdate,
        dock::pointer
            .after(refresh_party)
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
    .add_systems(Update, (draw, hub::draw, chat::badges));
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
            border_radius: BorderRadius::all(px(6)),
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
                BackgroundColor(if matches!(part, Part::Entry | Part::Target) {
                    Color::srgb_u8(5, 25, 34)
                } else {
                    Color::NONE
                }),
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
        b.spawn((
            Part::Fold,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                right: px(39),
                top: px(5),
                width: px(29),
                height: px(28),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor::default(),
        ))
        .with_child((
            Text::new("−"),
            font.clone(),
            TextColor(gold),
            bevy::ui::FocusPolicy::Pass,
        ));
        b.spawn((
            Part::Grip,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                right: px(5),
                top: px(5),
                width: px(30),
                height: px(28),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor::default(),
        ))
        .with_child((
            Text::new("↗"),
            font.clone(),
            TextColor(gold),
            bevy::ui::FocusPolicy::Pass,
        ));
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
            .with_child((
                Text::new(*label),
                font.clone(),
                TextColor(gold),
                bevy::ui::FocusPolicy::Pass,
            ))
            .with_child((
                chat::Dot(i),
                Visibility::Hidden,
                bevy::ui::FocusPolicy::Pass,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    top: px(0),
                    width: px(6),
                    height: px(6),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(Color::srgb_u8(255, 111, 83)),
            ));
        }
        for (i, label) in [(14, "发送"), (15, "关闭")] {
            b.spawn((
                Part::Action(i),
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(8 + (i - 14) * 174),
                    bottom: px(7),
                    width: px(170),
                    height: px(27),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor::default(),
            ))
            .with_child((Text::new(label), font.clone(), TextColor(gold)));
        }
    });
}
impl Hall {
    pub(crate) fn captures_input(&self) -> bool {
        self.open || self.context.is_some()
    }
    fn close(&mut self) {
        self.open = false;
        self.team = false;
        self.context = None;
        self.preedit.clear();
        self.composing = false;
    }
    // An active chat owns the left column. The hunting card is hidden
    // while typing, so it cannot cover the header or consume a click.
    fn overlay_height(&self, v: &Visit, pilot: &crate::auto::Pilot, halt: bool, life: i32) -> f32 {
        if self.captures_input() {
            0.
        } else {
            crate::auto::overlay::collapsed_height(v, pilot, halt, life)
        }
    }

    pub(crate) fn preferred_width(&self) -> f32 {
        self.width.unwrap_or(DEFAULT_CHAT)
    }
    fn layout(&self, view: Vec2) -> Bottom {
        Bottom::new(view, Some(self.preferred_width()))
    }
    fn resize(&mut self, view: Vec2, cursor: Vec2) {
        let Some((start, width, rows)) = self.resizing else {
            return;
        };
        let delta = (cursor - start) / crate::hud::scale(view).max(0.001);
        self.width = Some(Bottom::new(view, Some(width + delta.x)).chat);
        self.lines = Some((rows as i32 - (delta.y / 21.).round() as i32).clamp(2, 12) as usize);
    }

    fn chat(&self) -> bool {
        self.tab == 0 && !self.team
    }
    fn select(&mut self, tab: usize) {
        self.team = false;
        self.form = default();
        self.tab = tab;
        self.hub = default();
        self.preedit.clear();
        self.composing = false;
        self.editing_target = tab == 0 && self.channel == 3 && self.target.is_empty();
    }
    fn act(&mut self, i: usize, net: &mut Network) {
        use Social::*;
        let target = self.target.trim().to_string();
        let a = match i {
            0..=3 => {
                self.history = 0;
                self.channel = i;
                self.editing_target = i == 3 && target.is_empty();
                return;
            }
            14 => {
                if self.text.trim().is_empty() {
                    return;
                }
                if self.channel == 5 {
                    return;
                }
                if self.channel == 3 && target.is_empty() {
                    self.editing_target = true;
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
                self.close();
                return;
            }
        };
        net.operations.push(Operation::Social(a));
    }
    fn field(&mut self) -> &mut String {
        if !self.chat() {
            return self.hub.field(&mut self.form);
        }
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

type LocalActor<'a> = (
    &'a Visit,
    Option<&'a Bag>,
    Option<&'a Hero>,
    Option<&'a Progress>,
    Option<&'a mut crate::auto::Pilot>,
);

fn click_hub_action(
    hall: &mut Hall,
    net: &mut Network,
    pilot: Option<&mut crate::auto::Pilot>,
    action: hub::Click,
) {
    hall.click(action, net);
    if matches!(
        net.operations.last(),
        Some(Operation::Social(Social::Warp(_)))
    ) && let Some(p) = pilot
        && p.enabled()
    {
        p.stop("传送至队友，已停止挂机");
    }
}

#[allow(clippy::too_many_arguments)]
fn input(
    mut hall: ResMut<Hall>,
    mut net: ResMut<Network>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut keyboard: HallKeyboard,
    mut window: Single<&mut Window>,
    buttons: Query<(&Part, &RelativeCursorPosition)>,
    cells: Query<(&hub::Cell, &RelativeCursorPosition)>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    menu: Res<crate::settings::Menu>,
    panels: Res<crate::panels::Panels>,
    v_local: Single<LocalActor<'_>, With<LocalPlayer>>,
) {
    let (v, bag, hero, progress, mut pilot) = v_local.into_inner();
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
    let hidden = menu.blocks_game() || panels.blocks() || v.map || v.reading;
    hall.track(&net, !hidden);
    if hidden {
        hall.close();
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
    let panel = was && !hall.chat();
    if panel && mouse.just_pressed(MouseButton::Left) {
        mouse.clear_just_pressed(MouseButton::Left);
        if let Some(action) = cells
            .iter()
            .find_map(|(cell, rel)| rel.cursor_over.then(|| cell.action.clone()).flatten())
        {
            click_hub_action(&mut hall, &mut net, pilot.as_deref_mut(), action);
        }
    }
    for (p, interaction) in &buttons {
        if panel || !interaction.cursor_over || !mouse.just_pressed(MouseButton::Left) {
            continue;
        }
        match *p {
            Part::Feed(channel) if !hall.composing => hall.switch_feed(channel),
            Part::Fold => {
                hall.folded = !hall.folded;
                hall.close();
            }
            Part::Title if hall.folded => hall.folded = false,
            Part::Title if hall.history > 0 => hall.history = 0,
            Part::Title => {
                hall.open = !hall.open;
                if hall.open {
                    hall.select(0);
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
            Part::Action(14) if was && hall.channel == 5 => hall.history = 0,
            Part::Action(i) if was && !hall.composing => {
                hall.act(i, &mut net);
                if i == 14 && hall.chat() && hall.text.is_empty() {
                    hall.close();
                }
            }
            _ => (),
        }
    }
    let level = progress.map_or(1, |p| p.level);
    if panel && (!hall.open || hall.chat() || hall.hub.focus.is_none()) {
        if keys.just_pressed(KeyCode::Escape) && !hall.chat() {
            hall.back();
        } else if !hall.chat()
            && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
            && let Some(action) = hall.hub_enter_action(&net.social, bag, v, hero, level, false)
        {
            click_hub_action(&mut hall, &mut net, pilot.as_deref_mut(), action);
        }
        keyboard.events.clear();
        keyboard.ime.clear();
    } else if !was {
        if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) {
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
                    if !hall.chat() || hall.channel != 5 {
                        hall.field().push_str(&clean);
                    }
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
            if hall.chat() {
                if ev.key_code == KeyCode::Tab && mods.command() && !ev.repeat {
                    let next = (hall.channel + if mods.shift { 5 } else { 1 }) % 6;
                    hall.switch_feed(next);
                    continue;
                }
                if ev.key_code == KeyCode::End {
                    hall.history = 0;
                    continue;
                }
                if hall.channel == 5
                    && !matches!(
                        ev.key_code,
                        KeyCode::Escape
                            | KeyCode::Enter
                            | KeyCode::NumpadEnter
                            | KeyCode::PageDown
                            | KeyCode::PageUp
                    )
                {
                    continue;
                }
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
                    hall.back();
                }
                KeyCode::Tab | KeyCode::Enter | KeyCode::NumpadEnter
                    if !ev.repeat && !hall.chat() =>
                {
                    let is_enter = matches!(ev.key_code, KeyCode::Enter | KeyCode::NumpadEnter);
                    let was_focus = hall.hub.focus;
                    hall.form_filter();
                    let next_focus = match (hall.tab, hall.hub.mode, was_focus) {
                        (4, 1 | 2, Some(hub::Field::Quantity)) => Some(hub::Field::Price),
                        (4, 1, Some(hub::Field::Price)) => Some(hub::Field::Buyout),
                        (4, 2, Some(hub::Field::Price)) => Some(hub::Field::Name),
                        _ => None,
                    };
                    hall.hub.focus = next_focus;
                    if is_enter
                        && next_focus.is_none()
                        && hall.hub.hint.is_empty()
                        && let Some(action) = hall.hub_enter_action(
                            &net.social,
                            bag,
                            v,
                            hero,
                            level,
                            was_focus == Some(hub::Field::Price),
                        )
                    {
                        click_hub_action(&mut hall, &mut net, pilot.as_deref_mut(), action);
                    }
                    break;
                }
                KeyCode::Tab if !ev.repeat && hall.chat() && hall.channel == 3 => {
                    hall.preedit.clear();
                    hall.editing_target = !hall.editing_target;
                }
                KeyCode::Enter | KeyCode::NumpadEnter if !ev.repeat => {
                    if hall.editing_target {
                        hall.editing_target = false;
                    } else if hall.chat() {
                        hall.act(14, &mut net);
                        if hall.chat() && hall.text.is_empty() {
                            hall.close();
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
        let field = hall.field();
        if let Some((at, _)) = field.char_indices().nth(80) {
            field.truncate(at);
        }
        hall.form_filter();
    }
    if !hall.open {
        hall.form = default();
        hall.preedit.clear();
        hall.composing = false;
    }
    if was || hall.open {
        keys.reset_all();
    }
    if hall.open && hall.chat() {
        hall.folded = false;
    }
    window.ime_enabled =
        hall.open && ((hall.chat() && hall.channel != 5) || hall.hub.focus.is_some());
    if panel && hall.hub.focus.is_some() {
        if mouse.pressed(MouseButton::Left)
            && let Some(pos) = window.cursor_position()
        {
            window.ime_position = pos;
        }
    } else if hall.open {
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
type FeedKey = (usize, u64, usize, usize, usize, usize);
#[allow(clippy::too_many_arguments)]
fn draw(
    (hall, net): (Res<Hall>, Res<Network>),
    mut nodes: Query<HallNode>,
    window: Single<&Window>,
    mut root: Single<&mut UiTransform, With<HallRoot>>,
    player: Single<(&Visit, &Hero, &crate::auto::Pilot), With<LocalPlayer>>,
    halt: Res<crate::auto::Halt>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
    (menu, panels): (Res<crate::settings::Menu>, Res<crate::panels::Panels>),
    mut feed_cache: Local<Option<(FeedKey, String)>>,
) {
    let (v, hero, pilot) = *player;
    let s = &net.social;
    let size = window.resolution.size();
    let layout = hall.layout(size);
    let width = layout.chat;
    let inner = width - 18.;
    let auto_h = hall.overlay_height(v, pilot, halt.0, hero.combat.life);
    let rows = visible_rows(&hall, &layout, s.party.len(), auto_h);
    for (part, mut node, kids, interaction, bg) in &mut nodes {
        if *part == Part::Root {
            node.display = if (hall.open && !hall.chat())
                || net.epoch == 0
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
            node.padding.bottom = px(if hall.open { 37 } else { 6 });
            node.width = px(width);
            let k = layout.unit;
            root.scale = Vec2::splat(k);
            let height = chat_height(&hall, rows);
            node.height = px(height);
            let mut anchor = vec2(12., layout.chat_bottom) + hall.shift;
            anchor.y = anchor.y.clamp(
                layout.chat_bottom,
                (layout.height - height).max(layout.chat_bottom),
            );
            let max_left = if anchor.y < 160. {
                12.
            } else {
                (layout.width - width).max(0.)
            };
            anchor.x = anchor.x.clamp(0., max_left);
            node.left = px(anchor.x * k - width * 0.5 * (1. - k));
            node.bottom = px(anchor.y * k - height * 0.5 * (1. - k));
            if let Some(mut bg) = bg {
                let alpha = if hall.idle > 5. && !hall.open {
                    126
                } else {
                    [225, 162, 246][hall.opacity]
                };
                bg.0 = Color::srgba_u8(6, 29, 37, alpha);
            }
            continue;
        }
        let visible = match *part {
            Part::Title | Part::Fold | Part::Grip => true,
            _ if hall.folded => false,
            Part::Feed(_) if !hall.open => false,
            Part::Target => hall.open && hall.channel == 3,
            Part::Entry | Part::Action(_) => hall.open,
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
        match *part {
            Part::Title => node.width = px(inner - 64.),
            Part::Log | Part::Target | Part::Entry => node.width = px(inner),
            Part::Feed(i) => {
                let stride = (inner + 4.) / 6.;
                node.left = px(8. + i as f32 * stride);
                node.width = px(stride - 4.);
            }
            Part::Action(i) => {
                let stride = (inner + 4.) / 2.;
                node.left = px(8. + (i - 14) as f32 * stride);
                node.width = px(stride - 4.);
            }
            _ => {}
        }
        if *part == Part::Log {
            node.margin.top = px(if hall.open { 29 } else { 0 });
            node.align_items = AlignItems::End;
            node.height = px(rows * 21);
        }
        let label = match *part {
            Part::Feed(channel) => {
                if let Some(mut bg) = bg {
                    bg.0 = if channel == hall.channel {
                        Color::srgb_u8(32, 126, 115)
                    } else if interaction.is_some_and(|r| r.cursor_over) {
                        Color::srgb_u8(44, 84, 93)
                    } else {
                        Color::srgb_u8(18, 48, 59)
                    }
                }
                if let Ok((_, mut tint)) = texts.get_mut(kids[0]) {
                    tint.set_if_neq(TextColor(if channel == hall.channel {
                        Color::WHITE
                    } else {
                        Color::srgb_u8(211, 218, 204)
                    }));
                }
                continue;
            }
            Part::Fold => {
                if let Some(mut bg) = bg {
                    bg.0 = if interaction.is_some_and(|r| r.cursor_over) {
                        Color::srgb_u8(24, 115, 106)
                    } else {
                        Color::srgb_u8(25, 63, 70)
                    };
                }
                let s = if hall.folded { "+" } else { "−" };
                if let Ok((mut text, _)) = texts.get_mut(kids[0])
                    && text.0 != s
                {
                    text.0 = s.to_owned();
                }
                continue;
            }
            Part::Grip => {
                if let Some(mut bg) = bg {
                    bg.0 = if hall.resizing.is_some() || interaction.is_some_and(|p| p.cursor_over)
                    {
                        Color::srgb_u8(22, 122, 113)
                    } else {
                        Color::srgb_u8(25, 63, 70)
                    };
                }
                continue;
            }
            Part::Log => {
                let cols = columns(width);
                let key = (
                    hall.channel,
                    net.arrivals[hall.channel],
                    net.logs[hall.channel].len(),
                    hall.history,
                    rows,
                    cols,
                );
                let cached = match feed_cache.as_mut() {
                    Some((k, text)) if *k == key => text.as_str(),
                    _ => {
                        let text = feed(&net, hall.channel, hall.history, rows, cols);
                        &feed_cache.insert((key, text)).1
                    }
                };
                if let Ok((mut text, mut color)) = texts.get_mut(kids[0]) {
                    let [r, g, b] = [
                        [213, 235, 217],
                        [255, 222, 150],
                        [111, 231, 255],
                        [255, 174, 222],
                        [125, 237, 175],
                        [193, 203, 211],
                    ][hall.channel];
                    color.set_if_neq(TextColor(Color::srgb_u8(r, g, b)));
                    if text.0 != cached {
                        text.0 = cached.to_owned();
                    }
                }
                continue;
            }
            Part::Title => hall.header(s.line),
            Part::Target => {
                let shown = if hall.editing_target && !hall.preedit.is_empty() {
                    format!("{}{}", hall.target, hall.preedit)
                } else {
                    hall.target.clone()
                };
                format!(
                    "{} {}    {}",
                    if hall.editing_target { "▶" } else { " " },
                    "私聊对象",
                    tail(&shown, ((inner - 108.) / 15.) as usize)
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
                    if hall.channel == 5 {
                        "信息只读"
                    } else if hall.channel == 4 {
                        "公会"
                    } else {
                        CHANNELS[hall.channel]
                    },
                    tail(&shown, ((inner - 96.) / 15.) as usize)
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
                let s = if i == 15 {
                    "收起  Esc"
                } else if hall.channel == 5 {
                    "回到最新"
                } else {
                    "发送  Enter"
                };
                if let Ok((mut text, _)) = texts.get_mut(kids[0])
                    && text.0 != s
                {
                    text.0 = s.to_owned();
                }
                continue;
            }
            _ => continue,
        };
        if let Ok((mut text, _)) = texts.get_mut(kids[0])
            && text.0 != label
        {
            text.0 = label;
        }
    }
}

fn line_count(h: &Hall) -> usize {
    h.lines.unwrap_or(if h.open { 6 } else { 2 })
}
fn columns(width: f32) -> usize {
    ((width - 18.) / 8.).floor() as usize
}
pub(crate) const PARTY_TOP: f32 = 116.;
pub(crate) const PARTY_STEP: f32 = 34.;
fn visible_rows(h: &Hall, layout: &Bottom, members: usize, auto_height: f32) -> usize {
    let mut top = PARTY_TOP + members.min(4) as f32 * PARTY_STEP;
    if members > 0 {
        top += 6.;
    }
    if auto_height > 0. {
        top += auto_height + 6.;
    }
    let free = layout.height - top - layout.chat_bottom - chat_height(h, 0);
    line_count(h).min(((free / 21.).floor() as usize).max(2))
}
fn chat_height(h: &Hall, rows: usize) -> f32 {
    if h.folded {
        return 42.;
    }
    let controls = match (h.open, h.channel) {
        (false, _) => 47,
        (true, 3) => 76 + 60 + 29,
        (true, _) => 76 + 60,
    };
    (controls + rows * 21) as f32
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
fn wrap_log(
    messages: &std::collections::VecDeque<String>,
    offset: usize,
    limit: usize,
    columns: usize,
) -> String {
    logged_lines(messages, offset, limit, columns)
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
    columns: usize,
) -> Vec<(String, &str)> {
    let mut lines = vec![];
    for message in messages.iter().rev().skip(offset) {
        let start = lines.len();
        let mut width = 0;
        let mut line = String::new();
        for c in message.chars() {
            let size = if c.is_ascii() { 1 } else { 2 };
            if width + size > columns {
                lines.push((std::mem::take(&mut line), message.as_str()));
                width = 0;
            }
            line.push(c);
            width += size;
        }
        lines.push((line, message.as_str()));
        // Collect newest messages first, keeping each wrapped message
        // in reading order after the final bottom-up placement.
        lines.truncate(limit);
        lines[start..].reverse();
        if lines.len() == limit {
            break;
        }
    }
    lines.reverse();
    lines
}
fn feed(net: &Network, channel: usize, offset: usize, n: usize, columns: usize) -> String {
    let visible = wrap_log(&net.logs[channel], offset, n, columns);
    if visible.is_empty() {
        return [
            "附近暂无消息",
            "世界暂无消息",
            "队伍暂无消息",
            "暂无私聊",
            "公会暂无消息",
            "战斗、拾取和上线通知将在此显示",
        ][channel]
            .into();
    }
    visible
}

#[cfg(debug_assertions)]
pub(super) fn preview_panel(app: &mut App) {
    if std::env::args().any(|a| a == "--chat-preview") {
        let mut hall = app.world_mut().resource_mut::<Hall>();
        hall.open = true;
        hall.text = "稍等，我从客栈过来。".into();
        return;
    }
    let Some(i) = std::env::args()
        .find_map(|a| a.strip_prefix("--panel=")?.parse::<usize>().ok())
        .filter(|i| *i < 6)
    else {
        return;
    };
    let mut h = Hall::default();
    let mut n = app.world_mut().resource_mut::<Network>();
    h.open_panel(i, &mut n);
    let s = &mut n.social;
    s.name = "隼".into();
    s.remaining = 32654;
    s.market="第1页 · 待领1笔 · 买0仅竞价\n#12 拍卖 淬锋砂×3 20金 买50 1860秒\n#9 我的 金疮药×10 35金 买0 86400秒\n#6 面交 破箭簇×8 10金 买10 49秒".into();
    s.roster.contacts.extend([
        ("山月".into(), "在线".into()),
        ("长亭".into(), "离线".into()),
    ]);
    s.roster.guild = "白鹭盟".into();
    s.roster.notice = "今晚戌时，青墨镇客栈集合。".into();
    s.roster.members = vec![
        ("隼".into(), "会长 · 在线".into()),
        ("归云客".into(), "管理 · 在线".into()),
        ("长亭".into(), "成员 · 离线".into()),
    ];
    if i == 4 {
        h.click(hub::Click::Lot(12, 20), &mut n);
        if std::env::args().any(|a| a == "--confirm-preview") {
            let op = Social::Market(n.social.nonce, game_core::economy::Action::Buy(12));
            h.click(
                hub::Click::Ask("支付 50 金买下 淬锋砂×3？".into(), op),
                &mut n,
            );
        }
    }
    app.insert_resource(h);
}

#[cfg(test)]
#[path = "hall/tests.rs"]
mod tests;
