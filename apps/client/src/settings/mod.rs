//! Active settings are separate from the menu draft. Only Apply writes to disk.
mod menu;
#[derive(SystemSet, Hash, Debug, Clone, Eq, PartialEq)]
pub(crate) struct MenuInput;
use crate::{
    character::LocalPlayer,
    movement::Hero,
    scene::Arenas,
    town::Visit,
    view::{WorldCamera, WorldSun},
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    light::{DirectionalLightShadowMap, ShadowFilteringMethod},
    prelude::*,
    window::{MonitorSelection, PresentMode, WindowMode},
};
pub use menu::Menu;
pub(crate) use menu::spawn;
use serde::{Deserialize, Serialize};
use std::{env, fs};
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aa {
    Off,
    Fxaa,
    Msaa4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shadows {
    Off,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quality {
    pub aa: Aa,
    pub shadows: Shadows,
}

impl Quality {
    const HIGH: Self = Self {
        aa: Aa::Msaa4,
        shadows: Shadows::High,
    };
    const MEDIUM: Self = Self {
        aa: Aa::Fxaa,
        shadows: Shadows::Medium,
    };
    const LOW: Self = Self {
        aa: Aa::Off,
        shadows: Shadows::Off,
    };
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct Notifications {
    pub friend_online: bool,
    pub guild_online: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            friend_online: true,
            guild_online: true,
        }
    }
}

#[derive(Resource, Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    /// Up, left, down, right, jump, chain, heavy, dash.
    pub keys: [KeyCode; 8],
    /// Medicine, recall, interact, secondary, leave, bag, stats, training, quests, map, skills, auto hunt.
    pub extra: [KeyCode; 12],
    pub fps_limit: u16,
    pub show_fps: bool,
    pub vsync: bool,
    pub fullscreen: bool,
    pub quality: Quality,
    /// Music, ambience, effects, interface. Zero silences a channel.
    pub volumes: [u8; 4],
    pub mute_in_background: bool,
    pub(crate) notifications: Notifications,
}

impl Default for Settings {
    fn default() -> Self {
        use KeyCode::*;
        Self {
            keys: [KeyW, KeyA, KeyS, KeyD, Space, KeyJ, KeyK, KeyL],
            extra: [
                KeyQ, KeyR, KeyE, KeyF, Tab, KeyB, KeyC, KeyG, KeyT, KeyM, KeyP, KeyH,
            ],
            fps_limit: 90,
            show_fps: true,
            vsync: true,
            fullscreen: false,
            quality: Quality::HIGH,
            volumes: [25, 25, 45, 35],
            mute_in_background: false,
            notifications: default(),
        }
    }
}

pub(crate) fn quit_shortcut(keys: &ButtonInput<KeyCode>) -> bool {
    use KeyCode::*;
    (keys.just_pressed(KeyQ)
        && keys.any_pressed([SuperLeft, SuperRight, ControlLeft, ControlRight]))
        || (keys.just_pressed(F4) && keys.any_pressed([AltLeft, AltRight]))
}

pub(crate) fn menu_closed(menu: Option<Res<Menu>>) -> bool {
    menu.is_none_or(|menu| !menu.blocks_game())
}

fn handling_quit(menu: Res<Menu>, keys: Res<ButtonInput<KeyCode>>) -> bool {
    // A shortcut may interrupt a panel. Keep consuming input through the
    // closing frame so Escape doesn't dismiss the panel underneath as well.
    menu.blocks_game() || quit_shortcut(&keys)
}

fn reserved(key: KeyCode) -> bool {
    use KeyCode::*;
    matches!(key, Escape | Unidentified(_) | SuperLeft | SuperRight)
}

impl Settings {
    pub(crate) fn output_volumes(&self, focused: bool) -> [u8; 4] {
        if self.mute_in_background && !focused {
            [0; 4]
        } else {
            self.volumes
        }
    }

    pub fn bindings(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.keys.iter().chain(&self.extra).copied()
    }

    fn binding_mut(&mut self, index: usize) -> &mut KeyCode {
        if index < self.keys.len() {
            &mut self.keys[index]
        } else {
            &mut self.extra[index - self.keys.len()]
        }
    }

    fn validate(self) -> io::Result<Self> {
        if !matches!(self.fps_limit, 60 | 90 | 120)
            || self.volumes.iter().any(|&v| v > 100)
            || self
                .bindings()
                .enumerate()
                .any(|(i, k)| reserved(k) || self.bindings().take(i).any(|other| other == k))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid frame rate, volume or bindings",
            ));
        }
        Ok(self)
    }

    fn rebind(&mut self, index: usize, key: KeyCode) -> Result<bool, ()> {
        if reserved(key) || index >= self.keys.len() + self.extra.len() {
            return Err(());
        }
        let other = self.bindings().position(|bound| bound == key);
        let previous = std::mem::replace(self.binding_mut(index), key);
        if let Some(i) = other {
            *self.binding_mut(i) = previous;
        }
        Ok(other.is_some_and(|i| i != index))
    }

    pub(crate) fn key_text(&self, index: usize) -> std::borrow::Cow<'static, str> {
        fn key_code_str(key: KeyCode) -> Option<&'static str> {
            use KeyCode::*;
            Some(match key {
                KeyA => "A",
                KeyB => "B",
                KeyC => "C",
                KeyD => "D",
                KeyE => "E",
                KeyF => "F",
                KeyG => "G",
                KeyH => "H",
                KeyI => "I",
                KeyJ => "J",
                KeyK => "K",
                KeyL => "L",
                KeyM => "M",
                KeyN => "N",
                KeyO => "O",
                KeyP => "P",
                KeyQ => "Q",
                KeyR => "R",
                KeyS => "S",
                KeyT => "T",
                KeyU => "U",
                KeyV => "V",
                KeyW => "W",
                KeyX => "X",
                KeyY => "Y",
                KeyZ => "Z",
                Digit0 => "0",
                Digit1 => "1",
                Digit2 => "2",
                Digit3 => "3",
                Digit4 => "4",
                Digit5 => "5",
                Digit6 => "6",
                Digit7 => "7",
                Digit8 => "8",
                Digit9 => "9",
                F1 => "F1",
                F2 => "F2",
                F3 => "F3",
                F4 => "F4",
                F5 => "F5",
                F6 => "F6",
                F7 => "F7",
                F8 => "F8",
                F9 => "F9",
                F10 => "F10",
                F11 => "F11",
                F12 => "F12",
                ArrowUp => "↑",
                ArrowDown => "↓",
                ArrowLeft => "←",
                ArrowRight => "→",
                ControlLeft => "L Ctrl",
                ControlRight => "R Ctrl",
                ShiftLeft => "L Shift",
                ShiftRight => "R Shift",
                AltLeft => "L Alt",
                AltRight => "R Alt",
                Backspace => "Bksp",
                NumpadEnter => "Num Enter",
                PageDown => "PgDn",
                PageUp => "PgUp",
                Space => "Space",
                Backquote => "\u{0060}",
                Backslash => "\\",
                BracketLeft => "[",
                BracketRight => "]",
                Semicolon => ";",
                Comma => ",",
                Period => ".",
                Slash => "/",
                Quote => "'",
                Minus => "-",
                Equal => "=",
                Tab => "Tab",
                Enter => "Enter",
                Escape => "Escape",
                _ => return None,
            })
        }
        let key = self.bindings().nth(index).unwrap();
        if let Some(label) = key_code_str(key) {
            return std::borrow::Cow::Borrowed(label);
        }
        let name = format!("{key:?}");
        let label = name
            .strip_prefix("Key")
            .or_else(|| name.strip_prefix("Digit"))
            .unwrap_or(&name);
        std::borrow::Cow::Owned(label.to_owned())
    }

    pub fn key_label(&self, index: usize) -> String {
        self.key_text(index).into_owned()
    }

    fn load(path: &Path) -> io::Result<Self> {
        use std::fs::read;
        Self::decode(&read(path)?)
    }

    fn decode(bytes: &[u8]) -> io::Result<Self> {
        let mut raw: serde_json::Value = serde_json::from_slice(bytes)?;
        let defaults = Self::default();
        // Only migrate known formats. Other array lengths are invalid.
        let kept = match raw.get_mut("extra") {
            None => 0,
            Some(serde_json::Value::Array(extra)) if matches!(extra.len(), 10 | 11) => {
                let kept = extra.len();
                for key in &defaults.extra[kept..] {
                    extra.push(serde_json::to_value(key)?);
                }
                kept
            }
            _ => return serde_json::from_value::<Self>(raw)?.validate(),
        };
        let mut settings: Self = serde_json::from_value(raw)?;
        // Every custom binding that uses a new key displaces at least one
        // original default. Reuse those defaults without changing any old key.
        let (existing, added) = settings.extra.split_at_mut(kept);
        let taken = |k: &KeyCode| settings.keys.contains(k) || existing.contains(k);
        let mut free = defaults
            .bindings()
            .take(settings.keys.len() + kept)
            .filter(|k| !taken(k));
        for key in added {
            if taken(key) {
                *key = free.next().expect("a displaced default must exist");
            }
        }
        settings.validate()
    }

    fn encode(self) -> io::Result<Vec<u8>> {
        Ok(serde_json::to_vec_pretty(&self.validate()?)?)
    }

    fn save(self, path: &Path) -> io::Result<()> {
        let bytes = self.encode()?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, path)
    }
}

pub(crate) fn settings_path() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else if cfg!(windows) {
        env::var_os("APPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from("."))
        .join("SwordMan/settings-v1.json")
}

#[derive(Resource)]
struct Store(PathBuf);

pub fn install(app: &mut App, scripted: bool, tour: bool) {
    let preview = std::env::args().any(|a| a == "--settings-preview");
    let path = if preview {
        PathBuf::from("target/settings-preview/settings-v1.json")
    } else if std::env::args().any(|a| a == "--login-preview") {
        PathBuf::from("target/login-preview/settings-v1.json")
    } else {
        settings_path()
    };
    if std::env::args().any(|a| a == "--field-profile") {
        let settings = &mut *app.world_mut().resource_mut::<Settings>();
        if std::env::args().any(|a| a == "--field-low") {
            settings.quality = Quality::LOW;
        } else if std::env::args().any(|a| a == "--field-medium") {
            settings.quality = Quality::MEDIUM;
        }
    }
    if !scripted {
        if preview {
            app.init_resource::<crate::demo::Recording>().add_systems(
                PreUpdate,
                preview_inputs
                    .run_if(not(resource_exists::<crate::loading::Loading>))
                    .after(bevy::input::InputSystems)
                    .before(bevy::ui::UiSystems::Focus),
            );
        }
        match Settings::load(&path) {
            Ok(settings) => {
                app.insert_resource(settings);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => warn!("Using defaults for {}: {e}", path.display()),
        }
        // Use the player's usual bindings and graphics when reviewing maps,
        // but keep any edits during a tour local to this process.
        if !tour {
            app.insert_resource(Store(path));
        }
    }
    if !scripted || (cfg!(debug_assertions) && std::env::args().any(|a| a == "--ui-preview")) {
        app.add_systems(
            PreUpdate,
            menu::input
                .in_set(MenuInput)
                .run_if(not(resource_exists::<crate::login::Login>))
                .run_if(crate::panels::closed.or_else(handling_quit))
                .after(bevy::ui::UiSystems::Focus)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
    }
    app.add_systems(
        Update,
        (apply_window, apply_graphics).run_if(resource_changed::<Settings>),
    );
    app.add_systems(Update, menu::draw.run_if(menu::needs_draw));
}

fn apply_window(settings: Res<Settings>, mut window: Single<&mut Window>) {
    let mode = if settings.fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    if window.mode != mode {
        window.mode = mode;
    }
    let present = if settings.vsync {
        PresentMode::Fifo
    } else {
        PresentMode::AutoNoVsync
    };
    if window.present_mode != present {
        window.present_mode = present;
    }
}

fn apply_graphics(
    settings: Res<Settings>,
    mut camera: Single<(&mut Msaa, &mut Fxaa, &mut ShadowFilteringMethod), With<WorldCamera>>,
    mut sun: Single<&mut DirectionalLight, With<WorldSun>>,
    mut map: ResMut<DirectionalLightShadowMap>,
) {
    let Quality { aa, shadows } = settings.quality;
    let (msaa, fxaa, filtering) = &mut *camera;
    msaa.set_if_neq(if aa == Aa::Msaa4 {
        Msaa::Sample4
    } else {
        Msaa::Off
    });
    if fxaa.enabled != (aa == Aa::Fxaa) {
        fxaa.enabled = aa == Aa::Fxaa;
    }
    filtering.set_if_neq(if shadows == Shadows::High {
        ShadowFilteringMethod::Gaussian
    } else {
        ShadowFilteringMethod::Hardware2x2
    });
    if sun.shadow_maps_enabled != (shadows != Shadows::Off) {
        sun.shadow_maps_enabled = shadows != Shadows::Off;
    }
    let size = match shadows {
        Shadows::High => 2048,
        Shadows::Medium => 1024,
        Shadows::Low | Shadows::Off => 512,
    };
    if map.size != size {
        map.size = size;
    }
}

// Drive the same controls as the player. Never load or save personal settings here.
fn preview_inputs(
    mut frame: Local<usize>,
    (mut keys, mut mouse, mut window): (
        ResMut<ButtonInput<KeyCode>>,
        ResMut<ButtonInput<MouseButton>>,
        Single<&mut Window>,
    ),
    buttons: Query<(&menu::Action, &UiGlobalTransform)>,
    (mut cmd, pending, mut exit): (
        Commands,
        Query<(), With<bevy::render::view::screenshot::Screenshot>>,
        MessageWriter<AppExit>,
    ),
    (active, arenas): (Res<Settings>, Res<Arenas>),
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    mut frozen: Local<Option<(Vec3, Vec<Vec3>)>>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use menu::Action::*;
    let (hero, visit) = player.into_inner();
    let arena = arenas.get(visit.scene);
    let i = *frame;
    *frame += 1;
    // A preview can run while the desktop is covered or unfocused.
    window.focused = true;
    *keys = default();
    *mouse = default();
    let key = match i {
        45 | 149 | 198 => Some(KeyCode::Escape),
        53 => Some(KeyCode::KeyO),
        57 => Some(KeyCode::KeyU),
        60 => Some(KeyCode::KeyY),
        63 => Some(KeyCode::KeyI),
        64 | 161 | 182 => Some(KeyCode::Tab),
        169 => Some(KeyCode::ArrowRight),
        140 => {
            keys.press(KeyCode::ControlLeft);
            Some(KeyCode::KeyQ)
        }
        _ => None,
    };
    if let Some(k) = key {
        keys.press(k);
    }
    let click = match i {
        52 => Some(Bind(19)),
        54 => Some(Bind(5)),
        58 => Some(Bind(9)),
        61 => Some(Bind(18)),
        68 => Some(Sync(false)),
        70 => Some(Rate(60)),
        72 => Some(Show(false)),
        74 => Some(Preset(Quality::MEDIUM)),
        76 => Some(Apply),
        105 => Some(Preset(Quality::LOW)),
        107 => Some(Rate(120)),
        109 => Some(Apply),
        124 => Some(Sync(true)),
        126 => Some(Preset(Quality::HIGH)),
        128 => Some(Shadow(Shadows::Low)),
        130 => Some(Show(true)),
        132 => Some(Rate(90)),
        134 => Some(Apply),
        163 => Some(Reset),
        165 => Some(Mute(0)),
        167 => Some(Volume(1)),
        171 => Some(Mute(3)),
        172 => Some(BackgroundMute(true)),
        173 => Some(Apply),
        184 => Some(Reset),
        186 => Some(GuildOnline(false)),
        188 => Some(Apply),
        194 => Some(Reset),
        196 => Some(Apply),
        _ => None,
    };
    if let Some(action) = click {
        let (_, transform) = buttons.iter().find(|(a, _)| **a == action).unwrap();
        window.set_physical_cursor_position(Some(transform.translation.as_dvec2()));
        mouse.press(MouseButton::Left);
    }
    if i == 48 {
        *frozen = Some((hero.feet(1.), arena.mobs.iter().map(|m| m.pos).collect()));
    }
    if matches!(i, 94 | 122 | 159 | 180 | 192) {
        let (h, mobs) = frozen.as_ref().unwrap();
        assert_eq!(*h, hero.feet(1.));
        assert_eq!(*mobs, arena.mobs.iter().map(|m| m.pos).collect::<Vec<_>>());
        eprintln!("Applied {i}: {active:?}");
        assert_eq!(active.keys[5], KeyCode::KeyU);
        assert_eq!(active.extra[1], KeyCode::KeyY);
        assert_eq!(active.extra[10], KeyCode::KeyI);
        assert_eq!(active.extra[11], KeyCode::KeyO);
        assert_eq!(
            active.fps_limit,
            match i {
                94 => 60,
                122 => 120,
                _ => 90,
            }
        );
        assert_eq!(active.show_fps, i >= 159);
        assert_eq!(active.vsync, i >= 159);
        if i >= 180 {
            assert_eq!(active.volumes, [0, 55, 45, 0]);
            assert!(active.mute_in_background);
        }
        if i == 192 {
            assert!(active.notifications.friend_online);
            assert!(!active.notifications.guild_online);
        }
        assert_eq!(
            *active,
            Settings::load(Path::new("target/settings-preview/settings-v1.json")).unwrap()
        );
        assert_eq!(
            active.quality,
            match i {
                94 => Quality::MEDIUM,
                122 => Quality::LOW,
                _ => Quality {
                    aa: Aa::Msaa4,
                    shadows: Shadows::Low
                },
            }
        );
    }
    let name = match i {
        51 => "controls",
        56 => "bind",
        66 => "graphics",
        94 => "medium",
        122 => "low",
        144 => "quit",
        159 => "custom",
        180 => "audio",
        183 => "notifications-default",
        192 => "notifications",
        212 => "resume",
        _ => {
            if i > 214 && pending.is_empty() {
                exit.write(AppExit::Success);
            }
            return;
        }
    };
    std::fs::create_dir_all("target/settings-preview").unwrap();
    cmd.spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("target/settings-preview/{name}.png")));
}

#[cfg(test)]
mod tests;
