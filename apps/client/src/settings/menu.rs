use super::*;
use crate::{character::LocalPlayer, scene::Scene, town::Visit};
use Action::*;
use bevy::ui::{FocusPolicy, RelativeCursorPosition};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Keys,
    Video,
    Audio,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Resume,
    Keyboard,
    Graphics,
    Sound,
    Restart,
    Characters,
    Quit,
    CancelQuit,
    ConfirmExit,
    Bind(usize),
    Rate(u16),
    Show(bool),
    Layout(HudMode),
    Sync(bool),
    Fullscreen(bool),
    Preset(Quality),
    Anti(Aa),
    Shadow(Shadows),
    Mute(usize),
    Volume(usize),
    Reset,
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
    #[cfg(test)]
    pub(crate) fn set_open(&mut self, open: bool) {
        self.open = open;
    }
    // Wait until the menu has finished closing. The input system discards
    // every gameplay command on the closing frame to prevent key leakage.
    pub fn take_restart(&mut self) -> bool {
        !self.blocks_game() && std::mem::take(&mut self.restart)
    }
    fn active(&self, a: Action) -> bool {
        let v = self.draft;
        match a {
            Keyboard => self.page == Page::Keys,
            Graphics => self.page == Page::Video,
            Sound => self.page == Page::Audio,
            Mute(i) => v.volumes[i] == 0,
            Bind(i) => self.capture == Some(i),
            Rate(n) => v.fps_limit == n,
            Show(b) => v.show_fps == b,
            Layout(layout) => v.hud == layout,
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
                    ..defaults
                };
            }
            Page::Audio => self.draft.volumes = defaults.volumes,
        }
    }

    fn navigate(&mut self, dx: i32, dy: i32) {
        let sidebar: &[Action] = match (self.in_court, self.online) {
            (true, true) => &[Resume, Keyboard, Graphics, Sound, Restart, Characters, Quit],
            (false, true) => &[Resume, Keyboard, Graphics, Sound, Characters, Quit],
            (true, false) => &[Resume, Keyboard, Graphics, Sound, Restart, Quit],
            (false, false) => &[Resume, Keyboard, Graphics, Sound, Quit],
        };
        if let Some(index) = sidebar.iter().position(|a| *a == self.focus) {
            if dy != 0 {
                let index = (index as i32 + dy).rem_euclid(sidebar.len() as i32) as usize;
                self.focus = sidebar[index];
                match self.focus {
                    Keyboard => self.page = Page::Keys,
                    Graphics => self.page = Page::Video,
                    Sound => self.page = Page::Audio,
                    _ => {}
                }
            }
            if dx > 0 {
                self.focus = match self.page {
                    Page::Keys => Bind(KEY_ROWS[0][0]),
                    Page::Video => video_rows()[0].2[0].0,
                    Page::Audio => Volume(0),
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
                .collect(),
        };
        rows.push(vec![Reset, Apply]);
        let (y, x) = rows
            .iter()
            .enumerate()
            .find_map(|(y, row)| row.iter().position(|a| *a == self.focus).map(|x| (y, x)))
            .unwrap_or((0, 0));
        if x == 0 && dx < 0 {
            self.focus = match self.page {
                Page::Keys => Keyboard,
                Page::Video => Graphics,
                Page::Audio => Sound,
            };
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
            Page::Keys => Graphics,
            Page::Video => Sound,
            Page::Audio => Keyboard,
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
        Keyboard | Graphics | Sound => {
            menu.page = match action {
                Keyboard => Page::Keys,
                Graphics => Page::Video,
                _ => Page::Audio,
            };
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
        Layout(layout) => menu.draft.hud = layout,
        Sync(b) => menu.draft.vsync = b,
        Fullscreen(b) => menu.draft.fullscreen = b,
        Preset(q) => menu.draft.quality = q,
        Anti(a) => menu.draft.quality.aa = a,
        Shadow(s) => menu.draft.quality.shadows = s,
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
    Keys,
    Video,
    Audio,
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
fn video_rows() -> [VideoRow; 8] {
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
            "战斗界面",
            "HUD layout",
            &[
                (Layout(HudMode::Standard), "标准", "Standard"),
                (Layout(HudMode::Compact), "紧凑", "Compact"),
                (Layout(HudMode::Focus), "专注", "Focus"),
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
                    Resume | Keyboard | Graphics | Sound | Restart | Characters | Quit | Apply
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
    body.spawn((Pane::Audio, column(564., 272.)))
        .with_children(|ui| {
            ui.spawn(s.text(
                "拖动滑条或按 ← → 调节音量，按 Enter 静音或恢复。",
                "Drag a slider or use Left / Right. Enter mutes or restores a channel.",
                14.,
                GOLD,
            ));
            for (i, (zh, en, detail, hint)) in CHANNELS.into_iter().enumerate() {
                ui.spawn(row(564., 51.)).with_children(|r| {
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
            dialog.spawn(s.text(
                "尚未应用的设置将会丢失。",
                "Unapplied settings will be lost.",
                16.,
                PAPER,
            ));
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
                        padding: UiRect::vertical(px(24)),
                        ..column(196., 492.)
                    },
                    BackgroundColor(RAIL),
                ))
                .with_children(|nav| {
                    nav.spawn(column(160., 134.)).with_children(|c| {
                        crest(c);
                        c.spawn(s.text("江 湖 暂 歇", "PAUSED", 21., GOLD));
                        c.spawn(s.text("青 墨 行 · 破 晓", "S W O R D M A N", 12., MUTED));
                    });
                    line(nav, 146.);
                    nav.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(7),
                        ..default()
                    })
                    .with_children(|c| {
                        for entry in [
                            (Resume, "继续游戏", "Resume"),
                            (Keyboard, "键位设置", "Controls"),
                            (Graphics, "画面设置", "Graphics"),
                            (Sound, "声音设置", "Sound"),
                        ] {
                            s.button(c, entry, 158., 39.);
                        }
                        c.spawn((Pane::CourtOnly, row(158., 39.)))
                            .with_children(|r| {
                                s.button(r, (Restart, "重新演武", "Restart court"), 158., 39.);
                            });
                        c.spawn((Pane::OnlineOnly, row(158., 39.)))
                            .with_children(|r| {
                                s.button(
                                    r,
                                    (Characters, "返回角色选择", "Change character"),
                                    158.,
                                    39.,
                                );
                            });
                    });
                    line(nav, 146.);
                    s.button(nav, (Quit, "退出游戏", "Quit game"), 158., 40.);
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
                    body.spawn((Pane::Keys, column(564., 272.)))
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
                    body.spawn((Pane::Video, column(564., 272.)))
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
                    line(body, 564.);
                    s.caption(body, Caption::Status, 14., MUTED);
                    body.spawn(row(564., 43.)).with_children(|actions| {
                        s.button(actions, (Reset, "重置本页", "Reset page"), 131., 40.);
                        s.button(actions, (Apply, "应用设置", "Apply"), 164., 42.);
                    });
                });
        });
    });
}

pub(super) fn needs_draw(menu: Res<Menu>) -> bool {
    menu.open || menu.is_changed()
}

pub(super) fn draw(
    menu: Res<Menu>,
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
            Pane::Keys => menu.page == Page::Keys,
            Pane::Video => menu.page == Page::Video,
            Pane::Audio => menu.page == Page::Audio,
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
            }
            .to_owned(),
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
                    Notice::Hint if menu.page == Page::Video => tr(
                        "紧凑缩小动作条，专注收起导航。按 Esc 可切换回来。",
                        "Compact shrinks actions. Focus hides navigation. Esc opens settings.",
                    ),
                    Notice::Hint
                        if matches!(
                            menu.focus,
                            Resume | Keyboard | Graphics | Sound | Restart | Characters | Quit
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
mod tests {
    use super::*;
    use KeyCode::{
        AltLeft, ArrowDown, ArrowLeft, ArrowRight, ArrowUp, ControlLeft, ControlRight, Enter,
        Escape, F4, KeyB, KeyQ, KeyU, NumpadEnter, SuperLeft, Tab,
    };
    fn press(app: &mut App, key: KeyCode) {
        chord(app, &[key]);
    }

    fn chord(app: &mut App, keys: &[KeyCode]) {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        *input = default();
        for &key in keys {
            input.press(key);
        }
        app.update();
    }

    #[test]
    fn right_click_binding_edits_only_the_draft_and_escape_always_backs_out() {
        let (mut app, _) = menu_app();
        app.init_resource::<crate::input::Controls>();
        app.world_mut()
            .resource_mut::<crate::input::Controls>()
            .edit_binding = Some(6);
        app.update();
        assert_eq!(app.world().resource::<Menu>().capture, Some(6));
        app.world_mut()
            .resource_mut::<crate::input::Controls>()
            .edit_binding = None;
        press(&mut app, KeyU);
        assert_eq!(app.world().resource::<Menu>().draft.keys[6], KeyU);
        assert_eq!(app.world().resource::<Settings>().keys[6], KeyCode::KeyK);
        press(&mut app, Escape);
        assert!(!app.world().resource::<Menu>().open);
        assert_eq!(app.world().resource::<Settings>().keys[6], KeyCode::KeyK);
    }

    #[test]
    fn every_binding_appears_once_in_the_controls_grid() {
        let mut grid: Vec<_> = KEY_ROWS
            .iter()
            .flat_map(|row| row.iter().copied())
            .collect();
        grid.sort_unstable();
        assert_eq!(grid, (0..KEY_NAMES.len()).collect::<Vec<_>>());
        assert_eq!(grid.len(), Settings::default().bindings().count());
        assert_eq!(KEY_NAMES[18].0, "武功");
        assert_eq!(Settings::default().key_label(18), "P");
        assert_eq!(Settings::default().key_label(19), "H");
    }

    fn menu_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Menu>()
            .init_resource::<Settings>()
            .insert_resource(Store(PathBuf::new()))
            .add_systems(
                PreUpdate,
                input
                    .in_set(MenuInput)
                    .run_if(crate::panels::closed.or_else(handling_quit)),
            );
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        let player = app.world_mut().spawn((LocalPlayer, Visit::start())).id();
        (app, player)
    }

    #[test]
    fn character_switch_is_online_only_and_resumes_the_client_clock() {
        use crate::multiplayer::Network;
        let (mut app, _) = menu_app();
        app.init_resource::<Network>();
        press(&mut app, KeyCode::F8);
        assert!(!app.world().resource::<Network>().leaving);
        press(&mut app, Escape);
        assert!(app.world().resource::<Menu>().open);
        assert!(
            !app.world().resource::<Time<Virtual>>().is_paused(),
            "online settings menu must never pause the virtual clock"
        );
        for _ in 0..4 {
            press(&mut app, ArrowDown);
        }
        assert_eq!(app.world().resource::<Menu>().focus, Characters);
        press(&mut app, Enter);
        assert!(app.world().resource::<Network>().leaving);
        assert!(!app.world().resource::<Menu>().open);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    }

    #[test]
    fn sidebar_follows_visible_pages_and_skips_hidden_restart() {
        let (mut app, _) = menu_app();
        for (key, focus, page) in [
            (Escape, Resume, Page::Keys),
            (ArrowDown, Keyboard, Page::Keys),
            (ArrowRight, Bind(0), Page::Keys),
            (ArrowLeft, Keyboard, Page::Keys),
            (ArrowDown, Graphics, Page::Video),
            (ArrowRight, Rate(60), Page::Video),
            (ArrowLeft, Graphics, Page::Video),
            (ArrowDown, Sound, Page::Audio),
            (ArrowDown, Quit, Page::Audio),
            (ArrowDown, Resume, Page::Audio),
            (ArrowUp, Quit, Page::Audio),
        ] {
            press(&mut app, key);
            let menu = app.world().resource::<Menu>();
            assert_eq!((menu.focus, menu.page), (focus, page));
        }
    }

    #[test]
    fn quit_requires_two_presses_and_never_survives_a_focus_change() {
        for enter in [Enter, NumpadEnter] {
            let (mut app, _) = menu_app();
            for key in [
                Escape, ArrowUp, enter, Escape, enter, ArrowDown, ArrowUp, enter,
            ] {
                press(&mut app, key);
                assert!(app.should_exit().is_none());
            }
            assert_eq!(
                app.world().resource::<Menu>().quit_from,
                Some(QuitOrigin::Menu)
            );
            assert!(app.world().resource::<Time<Virtual>>().is_paused());
            let mut windows = app.world_mut().query::<&mut Window>();
            windows.single_mut(app.world_mut()).unwrap().focused = false;
            press(&mut app, enter);
            assert!(app.world().resource::<Menu>().quit_from.is_none());
            windows.single_mut(app.world_mut()).unwrap().focused = true;
            press(&mut app, enter);
            assert!(app.should_exit().is_none());
            press(&mut app, enter);
            assert_eq!(app.should_exit(), Some(AppExit::Success));
        }
    }

    #[test]
    fn quit_shortcuts_interrupt_capture_without_rebinding() {
        for pair in [[SuperLeft, KeyQ], [ControlRight, KeyQ], [AltLeft, F4]] {
            let (mut app, _) = menu_app();
            for key in [Escape, ArrowRight, Enter, pair[0]] {
                press(&mut app, key);
            }
            assert_eq!(app.world().resource::<Menu>().capture, Some(0));
            chord(&mut app, &pair);
            let menu = app.world().resource::<Menu>();
            assert_eq!(menu.quit_from, Some(QuitOrigin::Menu));
            assert_eq!(menu.capture, None);
            assert_eq!(menu.draft, Settings::default());
            press(&mut app, Escape);
            assert!(app.world().resource::<Menu>().open);
            assert!(app.should_exit().is_none());
        }
    }

    #[test]
    fn canceling_a_shortcut_keeps_the_underlying_panel_open() {
        use crate::{
            character::{Character, CharacterId, WeaponId},
            panels::Panels,
        };
        let (mut app, player) = menu_app();
        app.init_resource::<Panels>()
            .init_resource::<Arenas>()
            .add_systems(PreUpdate, crate::panels::input.after(MenuInput));
        app.world_mut()
            .entity_mut(player)
            .insert(Character::swordsman(CharacterId(1), "隼", WeaponId(1)));
        press(&mut app, KeyB);
        assert!(app.world().resource::<Panels>().bag_open());
        chord(&mut app, &[ControlLeft, KeyQ]);
        assert_eq!(
            app.world().resource::<Menu>().quit_from,
            Some(QuitOrigin::Game)
        );
        press(&mut app, Escape);
        assert!(app.world().resource::<Menu>().blocks_game());
        chord(&mut app, &[]);
        assert!(!app.world().resource::<Menu>().blocks_game());
        assert!(app.world().resource::<Panels>().bag_open());
        press(&mut app, Escape);
        assert!(!app.world().resource::<Panels>().bag_open());
        assert!(app.should_exit().is_none());
    }

    #[test]
    fn restart_is_only_offered_in_the_court_and_consumed_once_after_closing() {
        let (mut app, player) = menu_app();
        app.world_mut().get_mut::<Visit>(player).unwrap().scene = Scene::Court(10);
        for key in [Escape, ArrowDown, ArrowDown, ArrowDown, ArrowDown] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Menu>().focus, Restart);
        press(&mut app, Enter);
        assert!(!app.world_mut().resource_mut::<Menu>().take_restart());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        let mut menu = app.world_mut().resource_mut::<Menu>();
        assert!(!menu.blocks_game());
        assert!(menu.take_restart());
        assert!(!menu.take_restart());
    }

    #[test]
    fn tour_applies_settings_for_this_run_without_a_file() {
        let (mut app, _) = menu_app();
        app.world_mut().remove_resource::<Store>();
        for key in [
            Escape, Tab, ArrowRight, ArrowRight, Enter, ArrowLeft, Enter, ArrowUp, ArrowRight,
            Enter,
        ] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Settings>().fps_limit, 60);
        assert_eq!(app.world().resource::<Menu>().notice, Notice::Temporary);
    }

    #[test]
    fn display_mode_changes_only_on_apply_and_resets_to_windowed() {
        let (mut app, _) = menu_app();
        app.world_mut().remove_resource::<Store>();
        app.add_systems(Update, apply_window.run_if(resource_changed::<Settings>));
        let mut windows = app.world_mut().query::<&Window>();
        let mut mode = |app: &App| windows.single(app.world()).unwrap().mode;

        for key in [Escape, Tab, ArrowRight, ArrowUp, ArrowUp] {
            press(&mut app, key);
        }
        assert!(app.world().resource::<Menu>().active(Fullscreen(false)));
        for key in [ArrowRight, Enter] {
            press(&mut app, key);
        }
        assert!(app.world().resource::<Menu>().active(Fullscreen(true)));
        assert_eq!(mode(&app), WindowMode::Windowed);
        for key in [ArrowDown, Enter] {
            press(&mut app, key);
        }
        let fullscreen = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
        assert_eq!(mode(&app), fullscreen);
        for key in [ArrowLeft, Enter] {
            press(&mut app, key);
        }
        assert!(app.world().resource::<Menu>().active(Fullscreen(false)));
        assert_eq!(mode(&app), fullscreen);
        for key in [ArrowRight, Enter] {
            press(&mut app, key);
        }
        assert_eq!(mode(&app), WindowMode::Windowed);
    }

    #[test]
    fn menu_discard_apply_and_resume() {
        let file = std::env::temp_dir().join(format!("swordman-menu-{}.json", std::process::id()));
        let (mut app, player) = menu_app();
        app.insert_resource(Store(file.clone()));
        app.world_mut().get_mut::<Visit>(player).unwrap().map = true;
        press(&mut app, Escape);
        assert!(!app.world().resource::<Menu>().open);
        app.world_mut().get_mut::<Visit>(player).unwrap().map = false;
        for key in [Escape, ArrowRight, Enter, Escape] {
            press(&mut app, key);
        }
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert!(app.world().resource::<Menu>().capture.is_none());
        for key in [Enter, KeyU, Escape] {
            press(&mut app, key);
        }
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(*app.world().resource::<Settings>(), Settings::default());
        for key in [Escape, Tab, ArrowRight, ArrowRight, Enter] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Menu>().draft.fps_limit, 90);
        for key in [ArrowLeft, Enter] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Menu>().draft.fps_limit, 60);
        assert_eq!(app.world().resource::<Settings>().fps_limit, 90);
        for key in [ArrowUp, ArrowRight, Enter] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Settings>().fps_limit, 60);
        assert_eq!(Settings::load(&file).unwrap().fps_limit, 60);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn audio_mute_restores_the_draft_and_only_apply_changes_the_saved_mix() {
        let (mut app, _) = menu_app();
        let file = std::env::temp_dir().join(format!("swordman-mix-{}.json", std::process::id()));
        app.insert_resource(Store(file.clone()));
        for key in [Escape, Tab, Tab, ArrowRight, ArrowRight, Enter] {
            press(&mut app, key);
        }
        assert_eq!(
            app.world().resource::<Menu>().draft.volumes,
            [0, 25, 45, 35]
        );
        press(&mut app, Enter);
        assert_eq!(
            app.world().resource::<Menu>().draft.volumes,
            [30, 25, 45, 35]
        );
        assert_eq!(*app.world().resource::<Settings>(), Settings::default());
        for key in [
            ArrowRight, ArrowDown, Enter, ArrowRight, ArrowUp, ArrowUp, Enter,
        ] {
            press(&mut app, key);
        }
        assert_eq!(Settings::load(&file).unwrap().volumes, [30, 0, 45, 35]);
        for key in [ArrowDown, ArrowLeft, Escape] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Settings>().volumes, [30, 0, 45, 35]);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn slider_clamps_drag_motion_and_stops_when_changing_pages() {
        let (mut app, _) = menu_app();
        let slider = app
            .world_mut()
            .spawn((
                Volume(2),
                RelativeCursorPosition {
                    cursor_over: true,
                    normalized: Some(Vec2::ZERO),
                },
            ))
            .id();
        for key in [Escape, Tab, Tab] {
            press(&mut app, key);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        chord(&mut app, &[]);
        assert_eq!(
            app.world().resource::<Menu>().draft.volumes,
            [25, 25, 50, 35]
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        for (x, expected) in [(0.68, 100), (-0.7, 0), (-0.32, 18)] {
            *app.world_mut()
                .get_mut::<RelativeCursorPosition>(slider)
                .unwrap() = RelativeCursorPosition {
                cursor_over: false,
                normalized: Some(vec2(x, 0.)),
            };
            chord(&mut app, &[]);
            assert_eq!(app.world().resource::<Menu>().draft.volumes[2], expected);
        }
        press(&mut app, Tab);
        assert!(app.world().resource::<Menu>().dragging.is_none());
        assert_eq!(app.world().resource::<Menu>().page, Page::Keys);
    }

    #[test]
    fn resetting_one_page_cannot_reset_audio_or_custom_keys_on_another() {
        let mut m = Menu::default();
        m.draft.keys[1] = KeyU;
        m.draft.quality = Quality::LOW;
        m.draft.volumes = [2, 100, 0, 30];
        m.page = Page::Video;
        m.reset_page();
        assert_eq!(m.draft.volumes, [2, 100, 0, 30]);
        m.page = Page::Audio;
        m.draft.quality = Quality::MEDIUM;
        m.reset_page();
        assert_eq!(m.draft.volumes, Settings::default().volumes);
        assert_eq!(m.draft.keys[1], KeyU);
        assert_eq!(m.draft.quality, Quality::MEDIUM);
    }
}
