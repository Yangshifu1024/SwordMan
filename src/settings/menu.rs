use super::*;
use crate::{character::LocalPlayer, scene::Scene, town::Visit};
use Action::*;
use bevy::ui::{FocusPolicy, RelativeCursorPosition};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Keys,
    Video,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Resume,
    Keyboard,
    Graphics,
    Restart,
    Quit,
    Bind(usize),
    Rate(u16),
    Show(bool),
    Sync(bool),
    Preset(Quality),
    Anti(Aa),
    Shadow(Shadows),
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
    Error,
    ConfirmQuit,
}

#[derive(Resource)]
pub struct Menu {
    open: bool,
    closing: bool,
    page: Page,
    draft: Settings,
    capture: Option<usize>,
    focus: Action,
    notice: Notice,
    in_court: bool,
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
            focus: Keyboard,
            notice: default(),
            in_court: false,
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
            Keyboard => self.page == Page::Keys,
            Graphics => self.page == Page::Video,
            Bind(i) => self.capture == Some(i),
            Rate(n) => v.fps_limit == n,
            Show(b) => v.show_fps == b,
            Sync(b) => v.vsync == b,
            Preset(q) => v.quality == q,
            Anti(aa) => v.quality.aa == aa,
            Shadow(s) => v.quality.shadows == s,
            _ => false,
        }
    }

    fn navigate(&mut self, dx: i32, dy: i32) {
        let mut nav = vec![Resume, Keyboard, Graphics];
        if self.in_court {
            nav.push(Restart);
        }
        nav.push(Quit);
        let mut rows = vec![nav];
        if self.page == Page::Keys {
            for indices in KEY_ROWS {
                rows.push(indices.map(Bind).to_vec());
            }
        } else {
            for (_, _, choices) in video_rows() {
                rows.push(choices.iter().map(|c| c.0).collect());
            }
        }
        rows.push(vec![Reset, Apply]);
        let (y, x) = rows
            .iter()
            .enumerate()
            .find_map(|(y, row)| row.iter().position(|a| *a == self.focus).map(|x| (y, x)))
            .unwrap_or((0, 0));
        let new_y = (y as i32 + dy).rem_euclid(rows.len() as i32) as usize;
        let row = &rows[new_y];
        let new_x = (x.min(row.len() - 1) as i32 + dx).rem_euclid(row.len() as i32) as usize;
        self.focus = row[new_x];
    }

    fn close(&mut self, time: &mut Time<Virtual>) {
        self.open = false;
        self.closing = true;
        self.capture = None;
        time.unpause();
    }
}

pub(super) fn input(
    mut menu: ResMut<Menu>,
    mut prefs: ResMut<Settings>,
    path: Res<Store>,
    mut clock: ResMut<Time<Virtual>>,
    visit: Single<&Visit, With<LocalPlayer>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&Action, &RelativeCursorPosition)>,
    window: Single<&Window>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    if menu.closing {
        menu.closing = false;
    }
    if !window.focused {
        return;
    }
    let esc = keys.just_pressed(Escape);
    if !menu.open {
        if esc && !visit.map {
            menu.open = true;
            menu.in_court = matches!(visit.scene, Scene::Court(_));
            menu.draft = *prefs;
            menu.notice = Notice::Hint;
            menu.focus = if menu.page == Page::Keys {
                Keyboard
            } else {
                Graphics
            };
            clock.pause();
        }
        return;
    }
    if let Some(i) = menu.capture {
        if esc {
            menu.capture = None;
            menu.notice = Notice::Hint;
        } else if let Some(key) = keys.get_just_pressed().copied().next() {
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
    }
    if esc {
        if menu.notice == Notice::ConfirmQuit {
            menu.notice = Notice::Hint;
        } else {
            menu.close(&mut clock);
        }
        return;
    }
    let clicked = if mouse.just_pressed(MouseButton::Left) {
        buttons
            .iter()
            .find(|(_, cursor)| cursor.cursor_over)
            .map(|(action, _)| *action)
    } else {
        None
    };
    let dx = keys.just_pressed(ArrowRight) as i32 - keys.just_pressed(ArrowLeft) as i32;
    let dy = keys.just_pressed(ArrowDown) as i32 - keys.just_pressed(ArrowUp) as i32;
    if dx != 0 || dy != 0 {
        menu.navigate(dx, dy);
    }
    let action = if keys.just_pressed(Tab) {
        if menu.page == Page::Keys {
            Graphics
        } else {
            Keyboard
        }
    } else if keys.just_pressed(Enter) || keys.just_pressed(NumpadEnter) {
        menu.focus
    } else if let Some(a) = clicked {
        a
    } else {
        return;
    };
    let confirmed = menu.notice == Notice::ConfirmQuit;
    menu.focus = action;
    menu.notice = Notice::Changed;
    match action {
        Action::Resume => menu.close(&mut clock),
        Restart => {
            if matches!(visit.scene, Scene::Court(_)) {
                menu.restart = true;
                menu.close(&mut clock);
            }
        }
        Keyboard | Graphics => {
            menu.page = if action == Keyboard {
                Page::Keys
            } else {
                Page::Video
            };
            menu.notice = if *prefs == menu.draft {
                Notice::Hint
            } else {
                Notice::Changed
            };
        }
        Quit if confirmed => {
            exit.write(AppExit::Success);
        }
        Quit => menu.notice = Notice::ConfirmQuit,
        Bind(i) => {
            menu.capture = Some(i);
            menu.notice = Notice::Hint;
        }
        Rate(n) => menu.draft.fps_limit = n,
        Show(b) => menu.draft.show_fps = b,
        Sync(b) => menu.draft.vsync = b,
        Preset(q) => menu.draft.quality = q,
        Anti(a) => menu.draft.quality.aa = a,
        Shadow(s) => menu.draft.quality.shadows = s,
        Reset => {
            let defaults = Settings::default();
            if menu.page == Page::Keys {
                menu.draft.keys = defaults.keys;
                menu.draft.extra = defaults.extra;
            } else {
                menu.draft = Settings {
                    keys: menu.draft.keys,
                    extra: menu.draft.extra,
                    ..defaults
                };
            }
        }
        Apply => match menu.draft.save(&path.0) {
            Ok(()) => {
                prefs.set_if_neq(menu.draft);
                menu.notice = Notice::Saved;
            }
            Err(e) => {
                warn!("Cannot save {}: {e}", path.0.display());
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
    Keys,
    Video,
    CourtOnly,
}
#[derive(Component)]
pub(super) struct Panel;
#[derive(Component)]
pub(super) enum Caption {
    Title,
    Status,
    Key(usize),
    Exit,
    Quality,
}
#[derive(Component)]
pub(super) struct CopyText(bool);

type Choice = (Action, &'static str, &'static str);
// The keyboard navigator follows the same row order as the rendered grid.
const KEY_ROWS: [[usize; 3]; 6] = [
    [0, 4, 12],
    [1, 5, 13],
    [2, 6, 14],
    [3, 7, 15],
    [10, 8, 16],
    [11, 9, 17],
];

const KEY_NAMES: [(&str, &str); 18] = [
    ("向上", "Move up"),
    ("向左", "Move left"),
    ("向下", "Move down"),
    ("向右", "Move right"),
    ("跳跃", "Jump"),
    ("连斩", "Chain"),
    ("重劈", "Heavy"),
    ("突进", "Dash"),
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
];
type VideoRow = (&'static str, &'static str, &'static [Choice]);
fn video_rows() -> [VideoRow; 6] {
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
            Apply => INK,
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
                    Resume | Keyboard | Graphics | Restart | Quit | Apply
                ) {
                    16.
                } else {
                    15.
                },
                color,
            ));
            match action {
                Bind(i) => {
                    t.insert((Caption::Key(i), CopyText(self.0.is_some())));
                }
                Quit => {
                    t.insert((Caption::Exit, CopyText(self.0.is_some())));
                }
                _ => {}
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
                        c.spawn(s.text("S W O R D M A N", "S W O R D M A N", 11., MUTED));
                    });
                    line(nav, 146.);
                    nav.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(9),
                        ..default()
                    })
                    .with_children(|c| {
                        for entry in [
                            (Resume, "继续游戏", "Resume"),
                            (Keyboard, "键位设置", "Controls"),
                            (Graphics, "画面设置", "Graphics"),
                        ] {
                            s.button(c, entry, 158., 43.);
                        }
                        c.spawn((Pane::CourtOnly, row(158., 43.)))
                            .with_children(|r| {
                                s.button(r, (Restart, "重新演武", "Restart court"), 158., 43.);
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
                            "Tab   切换页面      Esc   返回",
                            "Tab   Switch      Esc   Back",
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
                                    ("界面与离场", "INTERFACE"),
                                ] {
                                    head.spawn(row(174., 26.)).with_children(|part| {
                                        part.spawn(s.text(zh, en, 15., GOLD));
                                    });
                                }
                            });
                            for indices in KEY_ROWS {
                                ui.spawn(row(564., 36.)).with_children(|r| {
                                    for j in indices {
                                        r.spawn(row(174., 36.)).with_children(|c| {
                                            c.spawn(s.text(
                                                KEY_NAMES[j].0,
                                                KEY_NAMES[j].1,
                                                14.,
                                                PAPER,
                                            ));
                                            s.button(c, (Bind(j), "", ""), 86., 34.);
                                        });
                                    }
                                });
                            }
                        });
                    body.spawn((Pane::Video, column(564., 272.)))
                        .with_children(|ui| {
                            for (index, (zh, en, items)) in video_rows().into_iter().enumerate() {
                                ui.spawn(row(564., 40.)).with_children(|r| {
                                    if index == 3 {
                                        s.caption(r, Caption::Quality, 16., GOLD);
                                    } else {
                                        r.spawn(s.text(zh, en, 16., PAPER));
                                    }
                                    r.spawn(row(380., 38.)).with_children(|buttons| {
                                        let width = 388. / items.len() as f32 - 8.;
                                        for &it in items {
                                            s.button(buttons, it, width, 36.);
                                        }
                                    });
                                });
                            }
                        });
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
    mut panel: Single<&mut UiTransform, With<Panel>>,
    mut panes: Query<(&Pane, &mut Node)>,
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
            Pane::Keys => menu.page == Page::Keys,
            Pane::Video => menu.page == Page::Video,
            Pane::CourtOnly => menu.in_court,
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
    let scale = (window.width() / 870.).min(window.height() / 538.).min(1.2);
    if panel.scale.x != scale {
        panel.scale = Vec2::splat(scale);
    }
    for (&a, cursor, mut bg, mut border) in &mut buttons {
        let active = menu.active(a);
        let hover = cursor.cursor_over;
        let focus = menu.focus == a;
        let color = if a == Apply {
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
            Caption::Title => if menu.page == Page::Keys {
                tr("键位设置", "Controls")
            } else {
                tr("画面设置", "Graphics")
            }
            .to_owned(),
            Caption::Exit => {
                tint = RED;
                if menu.notice == Notice::ConfirmQuit {
                    tr("确认退出", "Confirm quit")
                } else {
                    tr("退出游戏", "Quit game")
                }
                .to_owned()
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
                    Notice::ConfirmQuit => {
                        tint = RED;
                        tr(
                            "再次选择退出游戏将关闭游戏，未应用的设置会丢失。",
                            "Select Quit again to exit and discard unapplied changes.",
                        )
                    }
                    Notice::Error => {
                        tint = RED;
                        tr(
                            "无法保存到本机，请检查目录权限。原设置已保留。",
                            "Save failed. Check folder permissions. Previous settings kept.",
                        )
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
                    Notice::Hint if menu.page == Page::Keys => tr(
                        "选择键位后按下新键。方向键选择，回车确认。",
                        "Select a binding and press a key. Arrows navigate, Enter selects.",
                    ),
                    Notice::Hint => tr(
                        "预设会调整抗锯齿与阴影。实际帧率受屏幕刷新率和性能影响。",
                        "Presets adjust AA and shadows. Actual FPS depends on hardware.",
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
    use KeyCode::{ArrowDown, ArrowLeft, ArrowUp, Enter, Escape, KeyU, Tab};
    fn press(app: &mut App, key: KeyCode) {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        *input = default();
        input.press(key);
        app.update();
    }

    #[test]
    fn restart_is_only_offered_in_the_court_and_consumed_once_after_closing() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Menu>()
            .init_resource::<Settings>()
            .insert_resource(Store(PathBuf::new()))
            .add_systems(PreUpdate, input);
        app.world_mut().spawn(Window::default());
        let player = app.world_mut().spawn((LocalPlayer, Visit::start())).id();
        for key in [Escape, KeyCode::ArrowRight, KeyCode::ArrowRight] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Menu>().focus, Quit);
        press(&mut app, Escape);
        app.world_mut().get_mut::<Visit>(player).unwrap().scene = Scene::Court(10);
        for key in [Escape, KeyCode::ArrowRight, KeyCode::ArrowRight] {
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
    fn menu_discard_apply_and_resume() {
        let file = std::env::temp_dir().join(format!("swordman-menu-{}.json", std::process::id()));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Menu>()
            .init_resource::<Settings>()
            .insert_resource(Store(file.clone()))
            .add_systems(PreUpdate, input);
        app.world_mut().spawn(Window {
            focused: true,
            ..default()
        });
        let player = app.world_mut().spawn((LocalPlayer, Visit::start())).id();
        app.world_mut().get_mut::<Visit>(player).unwrap().map = true;
        press(&mut app, Escape);
        assert!(!app.world().resource::<Menu>().open);
        app.world_mut().get_mut::<Visit>(player).unwrap().map = false;
        for key in [Escape, ArrowDown, Enter, Escape] {
            press(&mut app, key);
        }
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert!(app.world().resource::<Menu>().capture.is_none());
        for key in [Enter, KeyU, Escape] {
            press(&mut app, key);
        }
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(*app.world().resource::<Settings>(), Settings::default());
        for key in [Escape, Tab, ArrowDown, ArrowLeft, Enter] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Menu>().draft.fps_limit, 90);
        for key in [ArrowLeft, Enter] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Menu>().draft.fps_limit, 60);
        assert_eq!(app.world().resource::<Settings>().fps_limit, 90);
        for key in [ArrowUp, ArrowUp, ArrowLeft, Enter] {
            press(&mut app, key);
        }
        assert_eq!(app.world().resource::<Settings>().fps_limit, 60);
        assert_eq!(Settings::load(&file).unwrap().fps_limit, 60);
        std::fs::remove_file(file).unwrap();
    }
}
