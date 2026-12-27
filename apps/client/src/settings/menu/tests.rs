use super::*;
use KeyCode::{
    AltLeft, ArrowDown, ArrowLeft, ArrowRight, ArrowUp, ControlLeft, ControlRight, Enter, Escape,
    F4, KeyB, KeyQ, KeyU, NumpadEnter, SuperLeft, Tab,
};

impl Menu {
    pub(crate) fn set_open(&mut self, open: bool) {
        self.open = open;
    }
}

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
    for _ in 0..5 {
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
        (ArrowDown, Section(Page::Keys), Page::Keys),
        (ArrowRight, Bind(0), Page::Keys),
        (ArrowLeft, Section(Page::Keys), Page::Keys),
        (ArrowDown, Section(Page::Video), Page::Video),
        (ArrowRight, Rate(60), Page::Video),
        (ArrowUp, Reset, Page::Video),
        (ArrowUp, Fullscreen(false), Page::Video),
        (ArrowUp, Shadow(Shadows::Off), Page::Video),
        (ArrowDown, Fullscreen(false), Page::Video),
        (ArrowLeft, Section(Page::Video), Page::Video),
        (ArrowDown, Section(Page::Audio), Page::Audio),
        (ArrowDown, Section(Page::Notifications), Page::Notifications),
        (ArrowRight, FriendOnline(false), Page::Notifications),
        (ArrowDown, GuildOnline(false), Page::Notifications),
        (ArrowLeft, Section(Page::Notifications), Page::Notifications),
        (ArrowDown, Quit, Page::Notifications),
        (ArrowDown, Resume, Page::Notifications),
        (ArrowUp, Quit, Page::Notifications),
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
    for key in [
        Escape, ArrowDown, ArrowDown, ArrowDown, ArrowDown, ArrowDown,
    ] {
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
        Escape, Tab, ArrowRight, ArrowRight, Enter, ArrowLeft, Enter, ArrowUp, ArrowRight, Enter,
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
fn background_mute_applies_to_all_channels_and_restores_the_saved_mix_on_focus() {
    let (mut app, _) = menu_app();
    let file = std::env::temp_dir().join(format!("swordman-focus-{}.json", std::process::id()));
    app.insert_resource(Store(file.clone()));
    let mix = [33, 0, 75, 41];
    app.world_mut().resource_mut::<Settings>().volumes = mix;
    for key in [
        Escape, Tab, Tab, ArrowRight, ArrowDown, ArrowDown, ArrowDown, ArrowDown, Enter,
    ] {
        press(&mut app, key);
    }
    assert!(app.world().resource::<Menu>().draft.mute_in_background);
    assert_eq!(
        app.world().resource::<Settings>().output_volumes(false),
        mix
    );
    for key in [ArrowDown, Enter] {
        press(&mut app, key);
    }
    let settings = *app.world().resource::<Settings>();
    assert_eq!(Settings::load(&file).unwrap(), settings);
    assert_eq!(settings.output_volumes(true), mix);
    assert_eq!(settings.output_volumes(false), [0; 4]);
    assert_eq!(settings.output_volumes(true), mix);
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
    assert_eq!(app.world().resource::<Menu>().page, Page::Notifications);
    press(&mut app, Tab);
    assert_eq!(app.world().resource::<Menu>().page, Page::Keys);
}

#[test]
fn online_alerts_apply_independently_and_reset_only_the_current_page() {
    let (mut app, _) = menu_app();
    let file = std::env::temp_dir().join(format!("swordman-alerts-{}.json", std::process::id()));
    app.insert_resource(Store(file.clone()));
    app.world_mut()
        .resource_mut::<Settings>()
        .mute_in_background = true;
    for key in [Escape, Tab, Tab, Tab, ArrowRight, Enter] {
        press(&mut app, key);
    }
    let menu = app.world().resource::<Menu>();
    assert!(menu.active(FriendOnline(false)) && menu.active(GuildOnline(true)));
    assert!(
        app.world()
            .resource::<Settings>()
            .notifications
            .friend_online
    );
    for key in [ArrowUp, ArrowRight, Enter] {
        press(&mut app, key);
    }
    let saved = Settings::load(&file).unwrap();
    assert!(!saved.notifications.friend_online && saved.notifications.guild_online);
    assert_eq!(saved, *app.world().resource::<Settings>());
    for key in [ArrowUp, ArrowLeft, Enter, Escape] {
        press(&mut app, key);
    }
    assert_eq!(*app.world().resource::<Settings>(), saved);
    for key in [
        Escape, ArrowRight, ArrowDown, Enter, ArrowDown, ArrowRight, Enter,
    ] {
        press(&mut app, key);
    }
    let saved = Settings::load(&file).unwrap();
    assert!(!saved.notifications.friend_online && !saved.notifications.guild_online);
    for key in [ArrowLeft, Enter, ArrowRight, Enter] {
        press(&mut app, key);
    }
    let restored = Settings::load(&file).unwrap();
    assert!(restored.notifications.friend_online && restored.notifications.guild_online);
    assert!(restored.mute_in_background);
    std::fs::remove_file(file).unwrap();
}

#[test]
fn resetting_one_page_cannot_reset_audio_or_custom_keys_on_another() {
    let mut m = Menu::default();
    m.draft.keys[1] = KeyU;
    m.draft.quality = Quality::LOW;
    m.draft.volumes = [2, 100, 0, 30];
    m.draft.mute_in_background = true;
    m.draft.notifications.friend_online = false;
    m.draft.notifications.guild_online = false;
    m.page = Page::Video;
    m.reset_page();
    assert_eq!(m.draft.volumes, [2, 100, 0, 30]);
    assert!(m.draft.mute_in_background);
    m.page = Page::Audio;
    m.draft.quality = Quality::MEDIUM;
    m.reset_page();
    assert_eq!(m.draft.volumes, Settings::default().volumes);
    assert!(!m.draft.mute_in_background);
    assert_eq!(m.draft.keys[1], KeyU);
    assert_eq!(m.draft.quality, Quality::MEDIUM);
    assert!(!m.draft.notifications.friend_online && !m.draft.notifications.guild_online);
}

#[test]
fn launcher_action_marks_network_leaving_and_requests_exit() {
    use crate::multiplayer::Network;
    let (mut app, _) = menu_app();
    app.init_resource::<Network>();
    for key in [Escape, ArrowRight, ArrowUp, ArrowRight, ArrowRight] {
        press(&mut app, key);
    }
    assert_eq!(app.world().resource::<Menu>().focus, Action::Launcher);
    press(&mut app, Enter);
    assert!(app.world().resource::<Network>().leaving);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}
