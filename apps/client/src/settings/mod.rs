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

#[derive(Serialize, Deserialize, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum HudMode {
    #[default]
    Standard,
    Compact,
    Focus,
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
    pub hud: HudMode,
    pub vsync: bool,
    pub fullscreen: bool,
    pub quality: Quality,
    /// Music, ambience, effects, interface. Zero silences a channel.
    pub volumes: [u8; 4],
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
            hud: HudMode::Standard,
            vsync: true,
            fullscreen: false,
            quality: Quality::HIGH,
            volumes: [25, 25, 45, 35],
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

    pub fn key_label(&self, index: usize) -> String {
        let name = format!("{:?}", self.bindings().nth(index).unwrap());
        let label = name
            .strip_prefix("Key")
            .or_else(|| name.strip_prefix("Digit"))
            .unwrap_or(&name);
        match label {
            "ArrowUp" => "↑",
            "ArrowDown" => "↓",
            "ArrowLeft" => "←",
            "ArrowRight" => "→",
            "ControlLeft" => "L Ctrl",
            "ControlRight" => "R Ctrl",
            "ShiftLeft" => "L Shift",
            "ShiftRight" => "R Shift",
            "AltLeft" => "L Alt",
            "AltRight" => "R Alt",
            "Backspace" => "Bksp",
            "NumpadEnter" => "Num Enter",
            "PageDown" => "PgDn",
            "PageUp" => "PgUp",
            "Space" => "Space",
            "Backquote" => "\u{0060}",
            "Backslash" => "\\",
            "BracketLeft" => "[",
            "BracketRight" => "]",
            "Semicolon" => ";",
            "Comma" => ",",
            "Period" => ".",
            "Slash" => "/",
            "Quote" => "'",
            "Minus" => "-",
            "Equal" => "=",
            _ => label,
        }
        .to_owned()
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
        45 | 149 | 184 => Some(KeyCode::Escape),
        53 => Some(KeyCode::KeyO),
        57 => Some(KeyCode::KeyU),
        60 => Some(KeyCode::KeyY),
        63 => Some(KeyCode::KeyI),
        64 | 161 => Some(KeyCode::Tab),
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
        173 => Some(Apply),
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
    if matches!(i, 94 | 122 | 159 | 180) {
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
        if i == 180 {
            assert_eq!(active.volumes, [0, 55, 45, 0]);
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
        198 => "resume",
        _ => {
            if i > 200 && pending.is_empty() {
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
mod tests {
    use super::*;

    fn decode_legacy(json: &serde_json::Value) -> io::Result<Settings> {
        Settings::decode(&serde_json::to_vec(json)?)
    }

    fn assert_roundtrip(settings: Settings) {
        let encoded = settings.encode().unwrap();
        assert_eq!(Settings::decode(&encoded).unwrap(), settings);
    }

    #[test]
    fn invalid_stored_settings_are_rejected_before_use() {
        assert!(Settings::decode(b"{").is_err());
        let mut settings = Settings::default();
        settings.extra[0] = settings.keys[0];
        assert!(Settings::decode(&serde_json::to_vec(&settings).unwrap()).is_err());
        settings = Settings::default();
        settings.volumes[0] = 101;
        assert!(Settings::decode(&serde_json::to_vec(&settings).unwrap()).is_err());
    }

    #[test]
    fn settings_roundtrip_and_guard_bad_files() {
        let path = env::temp_dir().join(format!("swordman-settings-{}.json", std::process::id()));
        let mut prefs = Settings::default();
        assert_eq!(prefs.rebind(0, KeyCode::KeyJ), Ok(true));
        assert_eq!(prefs.keys[5], KeyCode::KeyW);
        assert_eq!(prefs.rebind(1, KeyCode::Escape), Err(()));
        prefs.rebind(1, KeyCode::ArrowLeft).unwrap();
        prefs.save(&path).unwrap();
        prefs.quality = Quality::MEDIUM;
        prefs.show_fps = false;
        prefs.fps_limit = 120;
        prefs.vsync = false;
        prefs.fullscreen = true;
        prefs.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), prefs);
        let saved = prefs;
        prefs.keys[2] = prefs.keys[1];
        assert!(prefs.save(&path).is_err());
        assert_eq!(Settings::load(&path).unwrap(), saved);
        prefs = saved;
        prefs.volumes[0] = 101;
        assert!(prefs.save(&path).is_err());
        assert_eq!(Settings::load(&path).unwrap(), saved);
        fs::write(&path, b"{").unwrap();
        assert!(Settings::load(&path).is_err());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn older_settings_keep_keys_and_video_and_gain_independent_audio_channels() {
        let mut old = Settings {
            fps_limit: 60,
            quality: Quality::LOW,
            ..default()
        };
        old.rebind(3, KeyCode::KeyU).unwrap();
        old.rebind(16, KeyCode::KeyY).unwrap();
        let mut json = serde_json::to_value(old).unwrap();
        json.as_object_mut().unwrap().remove("volumes");
        json.as_object_mut().unwrap().remove("fullscreen");
        let mut current = decode_legacy(&json).unwrap();
        assert_eq!(current, old);
        assert_eq!(current.volumes, [25, 25, 45, 35]);
        current.volumes = [0, 100, 31, 76];
        assert_roundtrip(current);
        current.volumes[0] = 101;
        assert!(current.encode().is_err());
    }

    #[test]
    fn legacy_bindings_win_conflicts_and_survive_repeated_loads() {
        use KeyCode::*;
        let mut custom = Settings::default();
        custom.keys[0] = KeyQ;
        custom.keys[2] = KeyP;
        custom.keys[7] = KeyB;
        let mut old = serde_json::to_value(custom).unwrap();
        old.as_object_mut().unwrap().remove("extra");
        let mut prefs = decode_legacy(&old).unwrap();
        assert_eq!(prefs.keys, custom.keys);
        assert_eq!(
            prefs.extra,
            [
                KeyW, KeyR, KeyE, KeyF, Tab, KeyS, KeyC, KeyG, KeyT, KeyM, KeyL, KeyH
            ]
        );
        assert_eq!(prefs.rebind(9, KeyJ), Ok(true));
        assert_eq!(
            (prefs.key_label(9), prefs.key_label(5)),
            ("J".into(), "R".into())
        );
        assert_eq!(prefs.rebind(17, KeyE), Ok(true));
        assert_eq!((prefs.extra[9], prefs.extra[2]), (KeyE, KeyM));
        assert_eq!(prefs.rebind(8, SuperLeft), Err(()));
        assert_roundtrip(prefs);
        prefs.extra[0] = prefs.keys[0];
        assert!(prefs.encode().is_err());
    }

    #[test]
    fn adding_skills_preserves_previous_bindings_and_video_settings() {
        use KeyCode::*;
        let mut previous = Settings {
            fps_limit: 120,
            quality: Quality::MEDIUM,
            ..default()
        };
        // Both an unoccupied P and a custom map on P must migrate cleanly.
        for (map, skills) in [(KeyM, KeyP), (KeyP, KeyM)] {
            previous.extra[9] = map;
            let mut old = serde_json::to_value(previous).unwrap();
            old["extra"].as_array_mut().unwrap().truncate(10);
            let mut current = decode_legacy(&old).unwrap();
            let mut expected = previous;
            expected.extra[10] = skills;
            assert_eq!(current, expected);
            assert_eq!(current.rebind(18, KeyC), Ok(true));
            assert_eq!((current.extra[6], current.extra[10]), (skills, KeyC));
            assert_eq!(current.key_label(18), "C");
            assert_roundtrip(current);
            old["extra"].as_array_mut().unwrap().pop();
            assert!(decode_legacy(&old).is_err());
        }
    }

    #[test]
    fn adding_auto_hunt_reuses_displaced_keys_without_taking_legacy_h_or_p() {
        use KeyCode::*;
        for (kept, map, dash, skills, hunt) in [
            (11, KeyM, KeyL, KeyP, KeyH),
            (11, KeyH, KeyL, KeyP, KeyM),
            (11, KeyM, KeyH, KeyP, KeyL),
            (10, KeyH, KeyP, KeyL, KeyM),
        ] {
            let mut old = Settings {
                volumes: [0, 53, 100, 12],
                ..default()
            };
            old.keys[7] = dash;
            old.extra[9] = map;
            let mut json = serde_json::to_value(old).unwrap();
            json["extra"].as_array_mut().unwrap().truncate(kept);
            let mut prefs = decode_legacy(&json).unwrap();
            assert_eq!((prefs.keys, prefs.volumes), (old.keys, old.volumes));
            assert_eq!(&prefs.extra[..kept], &old.extra[..kept]);
            assert_eq!((prefs.extra[10], prefs.extra[11]), (skills, hunt));
            assert_eq!(prefs.rebind(19, skills), Ok(true));
            assert_eq!((prefs.extra[10], prefs.extra[11]), (hunt, skills));
            assert_roundtrip(prefs);
        }
    }
}

#[test]
fn hud_presets_round_trip_and_old_configs_default_to_standard() {
    let old = Settings::decode(b"{}").unwrap();
    assert_eq!(old.hud, HudMode::Standard);
    for hud in [HudMode::Standard, HudMode::Compact, HudMode::Focus] {
        let s = Settings { hud, ..old };
        assert_eq!(Settings::decode(&s.encode().unwrap()).unwrap(), s);
    }
}
