use super::*;
use crate::{character::LocalPlayer, scene::Scene, town::Visit};
use Action::*;
use bevy::ui::{FocusPolicy, RelativeCursorPosition};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    #[default]
    Keys,
    Video,
    Audio,
    Notifications,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Resume,
    Section(Page),
    Restart,
    Characters,
    Quit,
    CancelQuit,
    ConfirmExit,
    Bind(usize),
    Rate(u16),
    Show(bool),
    Sync(bool),
    Fullscreen(bool),
    Preset(Quality),
    Anti(Aa),
    Shadow(Shadows),
    Mute(usize),
    Volume(usize),
    BackgroundMute(bool),
    FriendOnline(bool),
    GuildOnline(bool),
    Reset,
    Launcher,
    Apply,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
enum Notice {
    #[default]
    Hint,
    Changed,
    Swapped,
    Reserved,
    Saved,
    Temporary,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum QuitOrigin {
    Game,
    Menu,
}

#[derive(Resource)]
pub struct Menu {
    open: bool,
    closing: bool,
    page: Page,
    draft: Settings,
    capture: Option<usize>,
    pending_modifier: Option<KeyCode>,
    dragging: Option<usize>,
    unmuted: [u8; 4],
    quit_from: Option<QuitOrigin>,
    focus: Action,
    notice: Notice,
    in_court: bool,
    online: bool,
    restart: bool,
}

impl Default for Menu {
    fn default() -> Self {
        Self {
            open: false,
            closing: false,
            page: Page::Keys,
            draft: default(),
            capture: None,
            pending_modifier: None,
            dragging: None,
            unmuted: Settings::default().volumes,
            quit_from: None,
            focus: Resume,
            notice: default(),
            in_court: false,
            online: false,
            restart: false,
        }
    }
}

impl Menu {
    pub fn blocks_game(&self) -> bool {
        self.open || self.closing
    }
    // Wait until the menu has finished closing. The input system discards
    // every gameplay command on the closing frame to prevent key leakage.
    pub fn take_restart(&mut self) -> bool {
        !self.blocks_game() && std::mem::take(&mut self.restart)
    }
    fn active(&self, a: Action) -> bool {
        let v = self.draft;
        match a {
            Section(page) => self.page == page,
            Mute(i) => v.volumes[i] == 0,
            BackgroundMute(b) => v.mute_in_background == b,
            FriendOnline(b) => v.notifications.friend_online == b,
            GuildOnline(b) => v.notifications.guild_online == b,
            Bind(i) => self.capture == Some(i),
            Rate(n) => v.fps_limit == n,
            Show(b) => v.show_fps == b,
            Sync(b) => v.vsync == b,
            Fullscreen(b) => v.fullscreen == b,
            Preset(q) => v.quality == q,
            Anti(aa) => v.quality.aa == aa,
            Shadow(s) => v.quality.shadows == s,
            _ => false,
        }
    }

    fn volume(&mut self, i: usize, value: u8) {
        let previous = self.draft.volumes[i];
        if previous != value {
            if value == 0 {
                self.unmuted[i] = previous;
            }
            self.draft.volumes[i] = value;
            self.notice = Notice::Changed;
        }
    }

    fn reset_page(&mut self) {
        let defaults = Settings::default();
        match self.page {
            Page::Keys => {
                self.draft.keys = defaults.keys;
                self.draft.extra = defaults.extra;
            }
            Page::Video => {
                self.draft = Settings {
                    keys: self.draft.keys,
                    extra: self.draft.extra,
                    volumes: self.draft.volumes,
                    mute_in_background: self.draft.mute_in_background,
                    notifications: self.draft.notifications,
                    ..defaults
                };
            }
            Page::Audio => {
                self.draft.volumes = defaults.volumes;
                self.draft.mute_in_background = defaults.mute_in_background;
            }
            Page::Notifications => self.draft.notifications = defaults.notifications,
        }
    }

    fn navigate(&mut self, dx: i32, dy: i32) {
        let mut sidebar = vec![
            Resume,
            Section(Page::Keys),
            Section(Page::Video),
            Section(Page::Audio),
            Section(Page::Notifications),
        ];
        if self.in_court {
            sidebar.push(Restart);
        }
        if self.online {
            sidebar.push(Characters);
        }
        sidebar.push(Quit);
        if let Some(index) = sidebar.iter().position(|a| *a == self.focus) {
            if dy != 0 {
                let index = (index as i32 + dy).rem_euclid(sidebar.len() as i32) as usize;
                self.focus = sidebar[index];
                if let Section(page) = self.focus {
                    self.page = page;
                }
            }
            if dx > 0 {
                self.focus = match self.page {
                    Page::Keys => Bind(KEY_ROWS[0][0]),
                    Page::Video => video_rows()[0].2[0].0,
                    Page::Audio => Volume(0),
                    Page::Notifications => FriendOnline(false),
                };
            }
            return;
        }
        if let Volume(i) = self.focus
            && dx != 0
        {
            self.volume(
                i,
                (i32::from(self.draft.volumes[i]) + dx * 5).clamp(0, 100) as u8,
            );
            return;
        }
        let mut rows: Vec<Vec<Action>> = match self.page {
            Page::Keys => KEY_ROWS
                .iter()
                .map(|r| r.iter().copied().map(Bind).collect())
                .collect(),
            Page::Video => video_rows()
                .into_iter()
                .map(|(_, _, choices)| choices.iter().map(|c| c.0).collect())
                .collect(),
            Page::Audio => (0..CHANNELS.len())
                .map(|i| vec![Mute(i), Volume(i)])
                .chain([vec![BackgroundMute(false), BackgroundMute(true)]])
                .collect(),
            Page::Notifications => vec![
                vec![FriendOnline(false), FriendOnline(true)],
                vec![GuildOnline(false), GuildOnline(true)],
            ],
        };
        rows.push(vec![Reset, Apply, Action::Launcher]);
        let (y, x) = rows
            .iter()
            .enumerate()
            .find_map(|(y, row)| row.iter().position(|a| *a == self.focus).map(|x| (y, x)))
            .unwrap_or((0, 0));
        if x == 0 && dx < 0 {
            self.focus = Section(self.page);
            return;
        }
        let new_y = (y as i32 + dy).rem_euclid(rows.len() as i32) as usize;
        let row = &rows[new_y];
        self.focus = row[(x as i32 + dx).clamp(0, row.len() as i32 - 1) as usize];
    }

    fn cancel_quit(&mut self, time: &mut Time<Virtual>) {
        if self.quit_from.take() == Some(QuitOrigin::Game) {
            self.close(time);
        }
    }

    fn close(&mut self, time: &mut Time<Virtual>) {
        self.open = false;
        self.closing = true;
        self.capture = None;
        self.pending_modifier = None;
        self.dragging = None;
        time.unpause();
    }
}

type MenuInput<'w, 's> = (
    Res<'w, ButtonInput<KeyCode>>,
    Option<Res<'w, crate::input::Controls>>,
    Res<'w, ButtonInput<MouseButton>>,
    Single<'w, 's, &'static Window>,
);

pub(super) fn input(
    mut menu: ResMut<Menu>,
    (mut prefs, path, net): (
        ResMut<Settings>,
        Option<Res<Store>>,
        Option<ResMut<crate::multiplayer::Network>>,
    ),
    mut clock: ResMut<Time<Virtual>>,
    visit: Single<&Visit, With<LocalPlayer>>,
    (keys, controls, mouse, window): MenuInput,
    buttons: Query<(&Action, &RelativeCursorPosition)>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    if menu.closing {
        menu.closing = false;
    }
    if !window.focused {
        if menu.quit_from.is_some() {
            menu.cancel_quit(&mut clock);
        }
        if menu.pending_modifier.is_some() {
            menu.pending_modifier = None;
        }
        if menu.dragging.is_some() {
            menu.dragging = None;
        }
        return;
    }
    let edit = controls.as_deref().and_then(|c| c.edit_binding);
    let esc = keys.just_pressed(Escape) || controls.is_some_and(|c| c.shortcut == Some(Escape));
    let shortcut = quit_shortcut(&keys);
    if !menu.open {
        if shortcut || ((esc || edit.is_some()) && !visit.map) {
            menu.open = true;
            menu.online = net.is_some();
            menu.in_court = matches!(visit.scene, Scene::Court(_));
            menu.draft = *prefs;
            menu.unmuted = Settings::default().volumes;
            menu.notice = Notice::Hint;
            menu.focus = Action::Resume;
            menu.quit_from = shortcut.then_some(QuitOrigin::Game);
            if !shortcut && let Some(i) = edit {
                menu.page = Page::Keys;
                menu.focus = Bind(i);
                menu.capture = Some(i);
            }
            if net.is_none() {
                clock.pause();
            }
        }
        return;
    }
    if shortcut && menu.quit_from.is_none() {
        if menu.capture.is_some() {
            menu.notice = Notice::Hint;
        }
        menu.capture = None;
        menu.pending_modifier = None;
        menu.dragging = None;
        menu.quit_from = Some(QuitOrigin::Menu);
        return;
    }
    if let Some(i) = menu.capture {
        if esc {
            menu.capture = None;
            menu.pending_modifier = None;
            menu.notice = Notice::Hint;
            return;
        }
        // Ctrl and Alt may start a shortcut. Accept them as standalone
        // bindings only on release, after ruling out the rest of the chord.
        let mut binding = None;
        for &key in keys.get_just_pressed() {
            if matches!(key, ControlLeft | ControlRight | AltLeft | AltRight) {
                menu.pending_modifier = Some(key);
            } else {
                binding = Some(key);
                break;
            }
        }
        if let Some(key) = binding.or(menu.pending_modifier.filter(|k| keys.just_released(*k))) {
            menu.pending_modifier = None;
            match menu.draft.rebind(i, key) {
                Err(()) => menu.notice = Notice::Reserved,
                Ok(swap) => {
                    menu.capture = None;
                    menu.notice = if swap {
                        Notice::Swapped
                    } else {
                        Notice::Changed
                    };
                }
            }
        }
        if !mouse.just_pressed(MouseButton::Left) {
            return;
        }
        menu.capture = None;
        menu.pending_modifier = None;
    }
    let confirming = menu.quit_from.is_some();
    let clicked = if mouse.just_pressed(MouseButton::Left) {
        buttons
            .iter()
            .find(|(a, cursor)| {
                cursor.cursor_over && matches!(a, ConfirmExit | CancelQuit) == confirming
            })
            .map(|(action, _)| *action)
    } else {
        None
    };
    let dx = keys.just_pressed(ArrowRight) as i32 - keys.just_pressed(ArrowLeft) as i32;
    let dy = keys.just_pressed(ArrowDown) as i32 - keys.just_pressed(ArrowUp) as i32;
    let moved = dx != 0 || dy != 0;
    let tab = keys.just_pressed(Tab);
    let enter = keys.just_pressed(Enter) || keys.just_pressed(NumpadEnter);
    if confirming {
        if esc || clicked == Some(CancelQuit) || moved || tab {
            menu.cancel_quit(&mut clock);
            if !menu.open || esc || clicked == Some(CancelQuit) {
                return;
            }
        } else {
            if enter || clicked == Some(ConfirmExit) {
                exit.write(AppExit::Success);
            }
            return;
        }
    }
    if esc {
        menu.close(&mut clock);
        return;
    }
    // Only a fresh press on a slider starts a drag. Normalized UI coordinates
    // keep both ends reachable at every scale, even outside the track.
    if menu.page == Page::Audio {
        if mouse.just_pressed(MouseButton::Left)
            || !mouse.pressed(MouseButton::Left)
            || moved
            || tab
            || enter
        {
            menu.dragging = match clicked {
                Some(Volume(i)) => Some(i),
                _ => None,
            };
        }
        if let Some(i) = menu.dragging {
            menu.focus = Volume(i);
            if let Some(pos) = buttons
                .iter()
                .find(|(a, _)| **a == Volume(i))
                .and_then(|(_, pos)| pos.normalized)
            {
                menu.volume(i, ((pos.x + 0.5).clamp(0., 1.) * 100.).round() as u8);
            }
            return;
        }
    }
    if moved {
        menu.navigate(dx, dy);
        return;
    }
    let action = if tab {
        match menu.page {
            Page::Keys => Section(Page::Video),
            Page::Video => Section(Page::Audio),
            Page::Audio => Section(Page::Notifications),
            Page::Notifications => Section(Page::Keys),
        }
    } else if enter {
        menu.focus
    } else if let Some(a) = clicked {
        a
    } else {
        return;
    };
    menu.focus = action;
    if action != Quit {
        menu.notice = Notice::Changed;
    }
    match action {
        Action::Resume => menu.close(&mut clock),
        Restart => {
            if matches!(visit.scene, Scene::Court(_)) {
                menu.restart = true;
                menu.close(&mut clock);
            }
        }
        Section(page) => {
            menu.page = page;
            menu.notice = if *prefs == menu.draft {
                Notice::Hint
            } else {
                Notice::Changed
            };
        }
        Characters => {
            if let Some(mut net) = net {
                menu.close(&mut clock);
                net.leaving = true;
            }
        }
        Quit => menu.quit_from = Some(QuitOrigin::Menu),
        ConfirmExit | CancelQuit => {}
        Bind(i) => {
            menu.capture = Some(i);
            menu.notice = Notice::Hint;
        }
        Rate(n) => menu.draft.fps_limit = n,
        Show(b) => menu.draft.show_fps = b,
        Sync(b) => menu.draft.vsync = b,
        Fullscreen(b) => menu.draft.fullscreen = b,
        Preset(q) => menu.draft.quality = q,
        Anti(a) => menu.draft.quality.aa = a,
        Shadow(s) => menu.draft.quality.shadows = s,
        BackgroundMute(b) => menu.draft.mute_in_background = b,
        FriendOnline(b) => menu.draft.notifications.friend_online = b,
        GuildOnline(b) => menu.draft.notifications.guild_online = b,
        Mute(i) | Volume(i) => {
            let value = if menu.draft.volumes[i] == 0 {
                menu.unmuted[i]
            } else {
                0
            };
            menu.volume(i, value);
            menu.focus = Mute(i);
        }
        Reset => menu.reset_page(),
        Action::Launcher => {
            if let Some(mut net) = net {
                net.leaving = true;
            }
            if crate::updater::relaunch(&["--launcher"]).is_ok() {
                exit.write(AppExit::Success);
            } else {
                menu.notice = Notice::Error;
            }
        }
        Apply => match path.as_deref().map(|p| menu.draft.save(&p.0)) {
            None => {
                prefs.set_if_neq(menu.draft);
                menu.notice = Notice::Temporary;
            }
            Some(Ok(())) => {
                prefs.set_if_neq(menu.draft);
                menu.notice = Notice::Saved;
            }
            Some(Err(e)) => {
                warn!("Cannot save settings: {e}");
                menu.notice = Notice::Error;
            }
        },
    }
}

const INK: Color = Color::srgb_u8(16, 34, 43);
const RAIL: Color = Color::srgb_u8(20, 49, 55);
const TILE: Color = Color::srgb_u8(30, 56, 64);
const EDGE: Color = Color::srgb_u8(53, 83, 87);
const JADE: Color = Color::srgb_u8(120, 229, 201);
const MOSS: Color = Color::srgb_u8(29, 95, 91);
const GOLD: Color = Color::srgb_u8(242, 199, 125);
const PAPER: Color = Color::srgb_u8(246, 239, 218);
const MUTED: Color = Color::srgb_u8(156, 186, 185);
const RED: Color = Color::srgb_u8(251, 144, 116);

#[derive(Component)]
pub(super) enum Pane {
    Root,
    Options,
    Confirmation,
    Section(Page),
    CourtOnly,
    OnlineOnly,
}
#[derive(Component)]
pub(super) struct Panel;
#[derive(Component)]
pub(super) enum Caption {
    Title,
    Status,
    Key(usize),
    Quality,
    Mute(usize),
    Volume(usize),
    ExitWarning,
}
#[derive(Component)]
pub(super) struct CopyText(bool);
#[derive(Component)]
pub(super) struct Fill(usize);

type Choice = (Action, &'static str, &'static str);
// The keyboard navigator follows the same row order as the rendered grid.
const KEY_ROWS: &[&[usize]] = &[
    &[0, 4, 13],
    &[1, 5, 14],
    &[2, 6, 18],
    &[3, 7, 15],
    &[10, 8, 16],
    &[11, 9, 17],
    &[12, 19],
];

const KEY_NAMES: [(&str, &str); 20] = [
    ("向上", "Move up"),
    ("向左", "Move left"),
    ("向下", "Move down"),
    ("向右", "Move right"),
    ("跳跃", "Jump"),
    ("普攻连招", "Combo"),
    ("重击蓄力", "Heavy"),
    ("位移技", "Mobility"),
    ("服药", "Medicine"),
    ("归燕诀", "Recall"),
    ("交互", "Interact"),
    ("拾取 / 练习", "Loot/Drill"),
    ("离开演武", "Leave"),
    ("行囊", "Bag"),
    ("属性", "Stats"),
    ("气功", "Training"),
    ("任务", "Quests"),
    ("大地图", "Map"),
    ("武功", "Skills"),
    ("自动挂机", "Auto hunt"),
];
type VideoRow = (&'static str, &'static str, &'static [Choice]);
fn video_rows() -> [VideoRow; 7] {
    [
        (
            "帧率上限",
            "Frame limit",
            &[
                (Rate(60), "60", "60"),
                (Rate(90), "90", "90"),
                (Rate(120), "120", "120"),
            ],
        ),
        (
            "显示 FPS",
            "Show FPS",
            &[(Show(false), "关", "Off"), (Show(true), "开", "On")],
        ),
        (
            "垂直同步",
            "VSync",
            &[(Sync(false), "关", "Off"), (Sync(true), "开", "On")],
        ),
        (
            "画质预设",
            "Quality",
            &[
                (Preset(Quality::LOW), "低", "Low"),
                (Preset(Quality::MEDIUM), "中", "Medium"),
                (Preset(Quality::HIGH), "高", "High"),
            ],
        ),
        (
            "抗锯齿",
            "Anti-aliasing",
            &[
                (Anti(Aa::Off), "关", "Off"),
                (Anti(Aa::Fxaa), "FXAA", "FXAA"),
                (Anti(Aa::Msaa4), "MSAA 4×", "MSAA 4×"),
            ],
        ),
        (
            "动态阴影",
            "Shadows",
            &[
                (Shadow(Shadows::Off), "关", "Off"),
                (Shadow(Shadows::Low), "低", "Low"),
                (Shadow(Shadows::Medium), "中", "Medium"),
                (Shadow(Shadows::High), "高", "High"),
            ],
        ),
        (
            "显示模式",
            "Display mode",
            &[
                (Fullscreen(false), "窗口化", "Windowed"),
                (Fullscreen(true), "全屏", "Fullscreen"),
            ],
        ),
    ]
}

struct Style(Option<Handle<Font>>);
impl Style {
    fn text(&self, zh: &str, en: &str, size: f32, color: Color) -> impl Bundle {
        (
            Text::new(if self.0.is_some() { zh } else { en }),
            TextFont::from_font_size(size).with_font(self.0.clone().unwrap_or_default()),
            TextColor(color),
            TextLayout::no_wrap(),
            FocusPolicy::Pass,
        )
    }
    fn button(&self, ui: &mut ChildSpawnerCommands, (action, zh, en): Choice, w: f32, h: f32) {
        let color = match action {
            Apply | ConfirmExit => INK,
            Quit => RED,
            _ => PAPER,
        };
        ui.spawn((
            action,
            RelativeCursorPosition::default(),
            Node {
                width: px(w),
                height: px(h),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(TILE),
            BorderColor::all(EDGE),
        ))
        .with_children(|b| {
            let mut t = b.spawn(self.text(
                zh,
                en,
                if matches!(
                    action,
                    Resume | Section(_) | Restart | Characters | Quit | Apply
                ) {
                    16.
                } else {
                    15.
                },
                color,
            ));
            if let Bind(i) = action {
                t.insert((Caption::Key(i), CopyText(self.0.is_some())));
            } else if let Mute(i) = action {
                t.insert((Caption::Mute(i), CopyText(self.0.is_some())));
            }
        });
    }
    fn caption(&self, ui: &mut ChildSpawnerCommands, cap: Caption, size: f32, color: Color) {
        ui.spawn((
            cap,
            CopyText(self.0.is_some()),
            self.text("", "", size, color),
        ));
    }
}
fn row(w: f32, h: f32) -> Node {
    Node {
        width: px(w),
        height: px(h),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    }
}
fn column(w: f32, h: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        ..row(w, h)
    }
}
fn line(ui: &mut ChildSpawnerCommands, w: f32) {
    ui.spawn((
        Node {
            width: px(w),
            height: px(1),
            ..default()
        },
        BackgroundColor(EDGE),
    ));
}

const CHANNELS: [(&str, &str, &str, &str); 4] = [
    ("背景音乐", "Music", "城镇、野外与首领", "Town, field, boss"),
    ("环境声", "Ambience", "风声与流水", "Wind and water"),
    (
        "游戏音效",
        "Effects",
        "脚步、剑鸣与受击",
        "Steps and combat",
    ),
    ("界面音效", "Interface", "菜单与提示", "Menus and alerts"),
];

fn audio(body: &mut ChildSpawnerCommands, s: &Style) {
    body.spawn((Pane::Section(Page::Audio), column(564., 272.)))
        .with_children(|ui| {
            ui.spawn(s.text(
                "拖动滑条或按 ← → 调节音量，按 Enter 静音或恢复。",
                "Drag a slider or use Left / Right. Enter mutes or restores a channel.",
                14.,
                GOLD,
            ));
            for (i, (zh, en, detail, hint)) in CHANNELS.into_iter().enumerate() {
                ui.spawn(row(564., 46.)).with_children(|r| {
                    r.spawn(Node {
                        align_items: AlignItems::Start,
                        ..column(132., 40.)
                    })
                    .with_children(|label| {
                        label.spawn(s.text(zh, en, 16., PAPER));
                        label.spawn(s.text(detail, hint, 12., MUTED));
                    });
                    s.button(r, (Mute(i), "", ""), 76., 33.);
                    r.spawn((
                        Volume(i),
                        RelativeCursorPosition::default(),
                        Node {
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(4)),
                            ..row(276., 33.)
                        },
                        BackgroundColor(TILE),
                        BorderColor::all(EDGE),
                    ))
                    .with_children(|track| {
                        track
                            .spawn((
                                Node {
                                    width: percent(100.),
                                    height: px(5),
                                    ..default()
                                },
                                BackgroundColor(INK),
                            ))
                            .with_children(|line| {
                                line.spawn((
                                    Fill(i),
                                    Node {
                                        height: percent(100.),
                                        width: percent(0.),
                                        ..default()
                                    },
                                    BackgroundColor(JADE),
                                ))
                                .with_children(|fill| {
                                    fill.spawn((
                                        Node {
                                            position_type: PositionType::Absolute,
                                            width: px(11),
                                            height: px(11),
                                            right: px(-5.5),
                                            top: px(-3),
                                            border: UiRect::all(px(1)),
                                            ..default()
                                        },
                                        BackgroundColor(GOLD),
                                        BorderColor::all(INK),
                                        UiTransform::from_rotation(Rot2::degrees(45.)),
                                    ));
                                });
                            });
                    });
                    r.spawn(Node {
                        justify_content: JustifyContent::End,
                        ..row(52., 36.)
                    })
                    .with_children(|amount| s.caption(amount, Caption::Volume(i), 16., JADE));
                });
            }
            ui.spawn(row(564., 40.)).with_children(|r| {
                r.spawn(Node {
                    align_items: AlignItems::Start,
                    ..column(380., 40.)
                })
                .with_children(|label| {
                    label.spawn(s.text("后台静音", "Mute in background", 16., PAPER));
                    label.spawn(s.text(
                        "切出游戏时静音，切回后恢复原音量",
                        "Mute all channels while the window is out of focus.",
                        12.,
                        MUTED,
                    ));
                });
                s.button(r, (BackgroundMute(false), "关闭", "Off"), 84., 33.);
                s.button(r, (BackgroundMute(true), "开启", "On"), 84., 33.);
            });
        });
}

fn notifications(body: &mut ChildSpawnerCommands, s: &Style) {
    body.spawn((Pane::Section(Page::Notifications), column(564., 272.)))
        .with_children(|ui| {
            ui.spawn(s.text(
                "联网时在屏幕上方显示短提示，可在聊天的「信息」频道回看。",
                "Online alerts appear in game and in the Info channel.",
                15.,
                GOLD,
            ));
            for (zh, en, example, sample, off, on) in [
                (
                    "好友上线通知",
                    "Friends",
                    "好友「山月」上线了",
                    "Your friend Shanyue is online.",
                    FriendOnline(false),
                    FriendOnline(true),
                ),
                (
                    "公会成员上线通知",
                    "Guild members",
                    "公会成员「归云客」上线了",
                    "Guild member Guiyunke is online.",
                    GuildOnline(false),
                    GuildOnline(true),
                ),
            ] {
                ui.spawn(row(564., 60.)).with_children(|r| {
                    r.spawn(Node {
                        align_items: AlignItems::Start,
                        ..column(320., 48.)
                    })
                    .with_children(|label| {
                        label.spawn(s.text(zh, en, 18., PAPER));
                        label.spawn(s.text(example, sample, 14., MUTED));
                    });
                    s.button(r, (off, "关闭", "Off"), 106., 36.);
                    s.button(r, (on, "开启", "On"), 106., 36.);
                });
            }
            line(ui, 564.);
            ui.spawn(s.text(
                "好友也是公会成员时，只提醒一次。已屏蔽的角色不会触发提醒。",
                "Friends in your guild trigger one alert. Blocked players stay silent.",
                14.,
                MUTED,
            ));
        });
}

// Layered flat shapes echo the brass guard and jade blade on the character.
fn crest(ui: &mut ChildSpawnerCommands) {
    ui.spawn(Node {
        width: px(148),
        height: px(78),
        ..default()
    })
    .with_children(|s| {
        let mut shape = |x: f32, y: f32, w: f32, h: f32, ang: f32, color| {
            s.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(x - w / 2.),
                    top: px(y - h / 2.),
                    width: px(w),
                    height: px(h),
                    ..default()
                },
                BackgroundColor(color),
                UiTransform::from_rotation(Rot2::degrees(ang)),
            ));
        };
        shape(74., 39., 52., 52., 45., GOLD);
        shape(74., 39., 49., 49., 45., RAIL);
        shape(74., 39., 39., 39., 45., MOSS);
        shape(74., 39., 31., 31., 45., INK);
        for x in [18., 130.] {
            shape(x, 39., 30., 1., 0., GOLD);
            shape(x, 39., 5., 5., 45., GOLD);
        }
        shape(74., 31., 8., 33., 0., PAPER);
        shape(74., 14., 5.6, 5.6, 45., PAPER);
        shape(76., 31., 4., 33., 0., JADE);
        shape(74., 55., 4., 16., 0., GOLD);
        shape(74., 47., 25., 4., 0., GOLD);
        shape(74., 47., 7., 7., 45., PAPER);
        shape(74., 64., 5., 5., 45., GOLD);
    });
}

pub(crate) fn spawn(cmd: &mut Commands, font: Option<Handle<Font>>) {
    let style = Style(font);
    let s = &style;
    cmd.spawn((
        Pane::Root,
        GlobalZIndex(200),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba_u8(4, 12, 21, 169)),
    ))
    .with_children(|root| {
        root.spawn((
            Pane::Confirmation,
            Panel,
            Node {
                display: Display::None,
                padding: UiRect::all(px(28)),
                border: UiRect::all(px(1)),
                flex_shrink: 0.,
                ..column(446., 208.)
            },
            BorderColor::all(GOLD),
            BackgroundColor(INK),
        ))
        .with_children(|dialog| {
            dialog.spawn(s.text("确认退出游戏？", "Quit game?", 24., GOLD));
            s.caption(dialog, Caption::ExitWarning, 15., PAPER);
            line(dialog, 388.);
            dialog.spawn(row(388., 44.)).with_children(|buttons| {
                s.button(
                    buttons,
                    (CancelQuit, "Esc   取消", "Esc   Cancel"),
                    164.,
                    42.,
                );
                s.button(
                    buttons,
                    (ConfirmExit, "Enter   确认退出", "Enter   Quit"),
                    196.,
                    42.,
                );
            });
        });
        root.spawn((
            Pane::Options,
            Panel,
            Node {
                border: UiRect::all(px(1)),
                flex_shrink: 0.,
                ..row(826., 494.)
            },
            BorderColor::all(GOLD),
            BackgroundColor(INK),
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    Node {
                        padding: UiRect::vertical(px(16)),
                        ..column(196., 492.)
                    },
                    BackgroundColor(RAIL),
                ))
                .with_children(|nav| {
                    nav.spawn(column(160., 126.)).with_children(|c| {
                        crest(c);
                        c.spawn(s.text("江 湖 暂 歇", "PAUSED", 21., GOLD));
                        c.spawn(s.text(
                            concat!("青 墨 行 · v", env!("CARGO_PKG_VERSION")),
                            concat!("SWORDMAN v", env!("CARGO_PKG_VERSION")),
                            12.,
                            MUTED,
                        ));
                    });
                    line(nav, 146.);
                    nav.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(5),
                        ..default()
                    })
                    .with_children(|c| {
                        for entry in [
                            (Resume, "继续游戏", "Resume"),
                            (Section(Page::Keys), "键位设置", "Controls"),
                            (Section(Page::Video), "画面设置", "Graphics"),
                            (Section(Page::Audio), "声音设置", "Sound"),
                            (Section(Page::Notifications), "通知设置", "Notifications"),
                        ] {
                            s.button(c, entry, 158., 35.);
                        }
                        c.spawn((Pane::CourtOnly, row(158., 35.)))
                            .with_children(|r| {
                                s.button(r, (Restart, "重新演武", "Restart court"), 158., 35.);
                            });
                        c.spawn((Pane::OnlineOnly, row(158., 35.)))
                            .with_children(|r| {
                                s.button(
                                    r,
                                    (Characters, "返回角色选择", "Change character"),
                                    158.,
                                    35.,
                                );
                            });
                    });
                    line(nav, 146.);
                    s.button(nav, (Quit, "退出游戏", "Quit game"), 158., 36.);
                });
            panel
                .spawn(Node {
                    padding: UiRect::axes(px(32), px(24)),
                    ..column(628., 492.)
                })
                .with_children(|body| {
                    body.spawn(row(564., 34.)).with_children(|bar| {
                        s.caption(bar, Caption::Title, 25., PAPER);
                        bar.spawn(s.text(
                            "方向键选择    Tab 切页    Enter 确认    Esc 继续",
                            "Arrows move    Tab switch    Enter select    Esc resume",
                            13.,
                            MUTED,
                        ));
                    });
                    line(body, 564.);
                    body.spawn((Pane::Section(Page::Keys), column(564., 272.)))
                        .with_children(|ui| {
                            ui.spawn(row(564., 26.)).with_children(|head| {
                                for (zh, en) in [
                                    ("行走与交互", "EXPLORATION"),
                                    ("身法与武功", "COMBAT"),
                                    ("角色与界面", "INTERFACE"),
                                ] {
                                    head.spawn(row(174., 26.)).with_children(|part| {
                                        part.spawn(s.text(zh, en, 15., GOLD));
                                    });
                                }
                            });
                            for &indices in KEY_ROWS {
                                ui.spawn(row(564., 32.)).with_children(|r| {
                                    for &j in indices {
                                        r.spawn(row(174., 32.)).with_children(|c| {
                                            c.spawn(s.text(
                                                KEY_NAMES[j].0,
                                                KEY_NAMES[j].1,
                                                14.,
                                                PAPER,
                                            ));
                                            s.button(c, (Bind(j), "", ""), 86., 30.);
                                        });
                                    }
                                });
                            }
                        });
                    body.spawn((Pane::Section(Page::Video), column(564., 272.)))
                        .with_children(|ui| {
                            for (index, (zh, en, items)) in video_rows().into_iter().enumerate() {
                                ui.spawn(row(564., 33.)).with_children(|r| {
                                    if index == 3 {
                                        s.caption(r, Caption::Quality, 16., GOLD);
                                    } else {
                                        r.spawn(s.text(zh, en, 16., PAPER));
                                    }
                                    r.spawn(row(380., 33.)).with_children(|buttons| {
                                        let width = 388. / items.len() as f32 - 8.;
                                        for &it in items {
                                            s.button(buttons, it, width, 30.);
                                        }
                                    });
                                });
                            }
                        });
                    audio(body, s);
                    notifications(body, s);
                    line(body, 564.);
                    s.caption(body, Caption::Status, 14., MUTED);
                    body.spawn(row(564., 43.)).with_children(|actions| {
                        s.button(actions, (Reset, "重置本页", "Reset page"), 118., 40.);
                        s.button(actions, (Apply, "应用设置", "Apply"), 154., 42.);
                        s.button(
                            actions,
                            (Action::Launcher, "返回启动器", "Launcher"),
                            138.,
                            40.,
                        );
                    });
                });
        });
    });
}

pub(super) fn needs_draw(menu: Res<Menu>) -> bool {
    menu.open || menu.is_changed()
}

pub(super) fn draw(
    (menu, session): (Res<Menu>, Option<Res<crate::save::Session>>),
    window: Single<&Window>,
    mut panels: Query<&mut UiTransform, With<Panel>>,
    mut panes: Query<(&Pane, &mut Node)>,
    mut fills: Query<(&Fill, &mut Node), Without<Pane>>,
    mut buttons: Query<(
        &Action,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut labels: Query<(
        &Caption,
        &CopyText,
        &mut Text,
        &mut TextColor,
        &mut TextFont,
    )>,
) {
    for (pane, mut node) in &mut panes {
        let visible = match pane {
            Pane::Root => menu.open,
            Pane::Options => menu.quit_from.is_none(),
            Pane::Confirmation => menu.quit_from.is_some(),
            Pane::Section(page) => menu.page == *page,
            Pane::CourtOnly => menu.in_court,
            Pane::OnlineOnly => menu.online,
        };
        let target = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != target {
            node.display = target;
        }
    }
    if !menu.open {
        return;
    }
    if menu.page == Page::Audio {
        for (fill, mut node) in &mut fills {
            let width = percent(f32::from(menu.draft.volumes[fill.0]));
            if node.width != width {
                node.width = width;
            }
        }
    }
    let scale = crate::hud::panel_scale(window.resolution.size(), vec2(870., 538.));
    for mut panel in &mut panels {
        if panel.scale.x != scale {
            panel.scale = Vec2::splat(scale);
        }
    }
    for (&a, cursor, mut bg, mut border) in &mut buttons {
        let active = menu.active(a);
        let hover = cursor.cursor_over;
        let focus = menu.focus == a;
        let color = if a == ConfirmExit {
            if hover { PAPER } else { RED }
        } else if a == Apply {
            if hover { PAPER } else { GOLD }
        } else if active {
            MOSS
        } else if hover {
            EDGE
        } else {
            TILE
        };
        bg.set_if_neq(BackgroundColor(color));
        let outline = if focus || hover {
            GOLD
        } else if active {
            JADE
        } else {
            EDGE
        };
        border.set_if_neq(BorderColor::all(outline));
    }
    for (cap, lang, mut text, mut color, mut font) in &mut labels {
        let tr = |zh: &'static str, en: &'static str| if lang.0 { zh } else { en };
        let mut tint = PAPER;
        let value = match *cap {
            Caption::Title => match menu.page {
                Page::Keys => tr("键位设置", "Controls"),
                Page::Video => tr("画面设置", "Graphics"),
                Page::Audio => tr("声音设置", "Sound"),
                Page::Notifications => tr("通知设置", "Notifications"),
            }
            .to_owned(),
            Caption::ExitWarning => {
                if !menu.online && session.as_deref().is_some_and(|s| s.error.is_some()) {
                    tint = RED;
                    tr(
                        "本地存档失败，此时退出将丢失未保存的角色进度！",
                        "Save failed! Unsaved progress will be lost on exit.",
                    )
                } else {
                    tr(
                        "尚未应用的设置将会丢失。",
                        "Unapplied settings will be lost.",
                    )
                }
                .to_owned()
            }
            Caption::Mute(i) => if menu.draft.volumes[i] == 0 {
                tint = JADE;
                tr("恢复", "Unmute")
            } else {
                tr("静音", "Mute")
            }
            .to_owned(),
            Caption::Volume(i) => {
                let level = menu.draft.volumes[i];
                tint = if level == 0 { MUTED } else { JADE };
                format!("{level}%")
            }
            Caption::Quality => {
                tint = GOLD;
                if [Quality::LOW, Quality::MEDIUM, Quality::HIGH].contains(&menu.draft.quality) {
                    tr("画质预设", "Quality")
                } else {
                    tr("画质预设 · 自定义", "Quality · Custom")
                }
                .to_owned()
            }
            Caption::Key(i) => {
                let name = if menu.capture == Some(i) {
                    tint = JADE;
                    tr("请按键…", "Press a key…").into()
                } else {
                    menu.draft.key_label(i)
                };
                let size = (126. / name.chars().count().max(1) as f32).clamp(8., 16.);
                if font.font_size != bevy::text::FontSize::Px(size) {
                    font.font_size = bevy::text::FontSize::Px(size);
                }
                name
            }
            Caption::Status => {
                tint = MUTED;
                match menu.notice {
                    Notice::Error => {
                        tint = RED;
                        tr(
                            "无法保存到本机，请检查目录权限。原设置已保留。",
                            "Save failed. Check folder permissions. Previous settings kept.",
                        )
                    }
                    Notice::Temporary => {
                        tint = JADE;
                        tr("设置仅在本次巡览中生效。", "Applied for this tour.")
                    }
                    Notice::Saved => {
                        tint = JADE;
                        tr(
                            "设置已保存并生效。按 Esc 返回游戏。",
                            "Settings saved and applied. Esc to resume.",
                        )
                    }
                    Notice::Swapped => {
                        tint = GOLD;
                        tr(
                            "该键已有绑定，两个动作已交换。点击应用设置以保存。",
                            "Keys swapped. Select Apply to save.",
                        )
                    }
                    Notice::Reserved => {
                        tint = RED;
                        tr(
                            "该键为系统保留，请换一个键。Esc 取消。",
                            "Reserved key. Try another or press Esc to cancel.",
                        )
                    }
                    Notice::Changed => {
                        tint = GOLD;
                        tr(
                            "更改尚未应用。返回游戏将放弃未保存的更改。",
                            "Changes pending. Returning to the game discards them.",
                        )
                    }
                    Notice::Hint if menu.capture.is_some() => tr(
                        "按下新键。已占用的按键会互换，Esc 取消。",
                        "Press a new key. Conflicts swap bindings. Esc cancels.",
                    ),
                    Notice::Hint
                        if matches!(
                            menu.focus,
                            Resume | Section(_) | Restart | Characters | Quit
                        ) =>
                    {
                        tr(
                            "上下键选择左侧菜单。选中「退出游戏」按 Enter，确认后退出。",
                            "Use Up/Down in the sidebar. Select Quit game, then press Enter twice.",
                        )
                    }
                    Notice::Hint if menu.page == Page::Keys => tr(
                        "选择键位后按下新键。方向键选择，回车确认。",
                        "Select a binding and press a key. Arrows navigate, Enter selects.",
                    ),
                    Notice::Hint if menu.page == Page::Notifications => tr(
                        "选择「应用设置」后生效。重置本页会重新开启两项通知。",
                        "Select Apply to save. Reset page turns both alerts on.",
                    ),
                    Notice::Hint if menu.page == Page::Audio => tr(
                        "各路音量独立保存。选择「应用设置」后生效。",
                        "Each channel is saved separately. Select Apply to hear changes.",
                    ),
                    Notice::Hint => tr(
                        "选择键位后按下新键。按 Esc 取消。",
                        "Press a new key or Esc to cancel.",
                    ),
                }
                .to_owned()
            }
        };
        if text.0 != value {
            text.0 = value;
        }
        color.set_if_neq(TextColor(tint));
    }
}

#[cfg(test)]
mod tests;
