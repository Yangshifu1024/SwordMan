use super::*;
use bevy::{
    input::{ButtonState, InputPlugin, keyboard::Key},
    input_focus::{InputDispatchPlugin, InputFocus, InputFocusPlugin},
    window::{Ime, PrimaryWindow},
};

impl Bridge {
    pub(crate) fn mock(epoch: u32) -> Self {
        Self(Arc::new(Mutex::new(Transport {
            epoch,
            ..Default::default()
        })))
    }
    pub(crate) fn inject(
        &self,
        epoch: u32,
        tick: u64,
        ack: u32,
        snapshot: crate::multiplayer::Snapshot,
    ) {
        let mut t = self.0.lock().unwrap();
        t.epoch = epoch;
        t.frames.push_back((tick, ack, 0, Box::new(snapshot)));
    }
    pub(crate) fn take_pending(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap().pending)
    }
}

fn test_panel() -> (Panel, mpsc::Receiver<Command>, mpsc::Sender<Event>) {
    let (tx, rx) = mpsc::channel();
    let (etx, erx) = mpsc::channel();
    (
        Panel {
            tx,
            inbox: Mutex::new(erx),
            register: false,
            repeat: String::new(),
            step: Step::Account,
            user: String::new(),
            password: String::new(),
            name: String::new(),
            preedit: String::new(),
            roles: vec![],
            selected: 0,
            class_index: 0,
            delete_confirm: false,
            notice: String::new(),
        },
        rx,
        etx,
    )
}

fn key_event(
    window: Entity,
    key_code: KeyCode,
    logical_key: Key,
    state: ButtonState,
    text: Option<&str>,
    repeat: bool,
) -> KeyboardInput {
    KeyboardInput {
        key_code,
        logical_key,
        state,
        text: text.map(Into::into),
        repeat,
        window,
    }
}

#[test]
fn auth_tab_validation_and_non_destructive_error_recovery() {
    let (mut p, rx, _etx) = test_panel();
    p.register = true;

    // Forward and backward Tab across Account / Password / Repeat.
    p.input_with_mods(KeyCode::Tab, "", false, false);
    assert_eq!(p.step, Step::Password);
    p.input_with_mods(KeyCode::Tab, "", false, false);
    assert_eq!(p.step, Step::Repeat);
    p.input_with_mods(KeyCode::Tab, "", false, false);
    assert_eq!(p.step, Step::Account);
    p.input_with_mods(KeyCode::Tab, "", true, false);
    assert_eq!(p.step, Step::Repeat);
    p.input_with_mods(KeyCode::Tab, "", true, false);
    assert_eq!(p.step, Step::Password);

    // Frontend validation keeps already entered fields and focuses the offending one.
    p.user = "ab".into();
    p.password = "123456789012".into();
    p.repeat = "123456789012".into();
    p.submit_auth();
    assert_eq!(p.step, Step::Account);
    assert!(p.notice.contains("账号"));
    assert_eq!(p.password, "123456789012");

    p.user = "yangshifu".into();
    p.password = "short".into();
    p.submit_auth();
    assert_eq!(p.step, Step::Password);
    assert!(p.notice.contains("密码"));

    p.password = "123456789012".into();
    p.repeat.clear();
    p.submit_auth();
    assert_eq!(p.step, Step::Repeat);
    assert!(p.notice.contains("确认"));

    p.repeat = "123456789013".into();
    p.submit_auth();
    assert_eq!(p.step, Step::Repeat);
    assert!(p.repeat.is_empty());
    assert_eq!(p.password, "123456789012");
    assert!(p.notice.contains("不一致"));

    p.repeat = "123456789012".into();
    p.submit_auth();
    assert_eq!(p.step, Step::Waiting);
    assert!(
        matches!(rx.try_recv(), Ok(Command::Login(u, pw, true)) if u == "yangshifu" && pw == "123456789012")
    );

    // Duplicate account error keeps register mode and entered passwords intact.
    p.apply_event(Event::AuthFailed("账号、角色名或栏位已被使用".into()));
    assert!(p.register);
    assert_eq!(p.step, Step::Account);
    assert_eq!(p.password, "123456789012");
    assert_eq!(p.repeat, "123456789012");

    // Login error stays in login mode, clears password, focuses Password.
    p.register = false;
    p.apply_event(Event::AuthFailed("账号或密码错误".into()));
    assert!(!p.register);
    assert_eq!(p.step, Step::Password);
    assert!(p.password.is_empty());

    // Create failure keeps Create(slot) and the entered Chinese name.
    p.step = Step::Create(3);
    p.name = "青墨剑客".into();
    p.apply_event(Event::CreateFailed(3, "账号、角色名或栏位已被使用".into()));
    assert_eq!(p.step, Step::Create(3));
    assert_eq!(p.name, "青墨剑客");
}

#[test]
fn tab_submits_the_next_enabled_school_for_creation() {
    let (mut p, rx, _etx) = test_panel();
    p.step = Step::Create(2);
    p.name = "月华".into();
    assert_eq!(classes()[p.class_index], School::Swordsman);
    p.input_with_mods(KeyCode::Tab, "", false, false);
    p.input_with_mods(KeyCode::Enter, "", false, false);
    let expected =
        if game_core::archer_creation_enabled(std::env::var("SWORDMAN_ARCHER").as_deref().ok()) {
            School::Archer
        } else if game_core::umbrella_creation_enabled(
            std::env::var("SWORDMAN_UMBRELLA").as_deref().ok(),
        ) {
            School::Umbrella
        } else if game_core::embroiderer_creation_enabled(
            std::env::var("SWORDMAN_EMBROIDERER").as_deref().ok(),
        ) {
            School::Embroiderer
        } else {
            School::Swordsman
        };
    assert!(matches!(
        rx.try_recv(),
        Ok(Command::Create(2, name, school)) if name == "月华" && school == expected
    ));
}

#[test]
fn paste_and_repeat_backspace_and_modifiers_behave_correctly() {
    let (mut p, _rx, _etx) = test_panel();
    p.step = Step::Create(1);
    p.paste("　萧晚照\r\n");
    assert_eq!(p.name, "萧晚照");
    p.input_with_mods(KeyCode::Backspace, "", false, true);
    assert_eq!(p.name, "萧晚");
    p.input_with_mods(KeyCode::Enter, "", false, true);
    assert_eq!(p.step, Step::Create(1));
    p.clear_active_field();
    assert!(p.name.is_empty());

    p.step = Step::Account;
    p.paste("\t sword_01 \r\n");
    assert_eq!(p.user, "sword_01");

    // Password paste keeps intentional internal spaces while stripping CRLF/tabs.
    p.step = Step::Password;
    p.paste("pass word\r\n\t1234");
    assert_eq!(p.password, "pass word1234");

    // Platform paste and clear shortcut checks.
    let mut keys = ButtonInput::<KeyCode>::default();
    let mut logical = ButtonInput::<Key>::default();
    if cfg!(target_os = "macos") {
        keys.press(KeyCode::SuperLeft);
        logical.press(Key::Super);
    } else {
        keys.press(KeyCode::ControlLeft);
        logical.press(Key::Control);
    }
    let mods = Modifiers::read(&keys, Some(&logical));
    let v_ev = key_event(
        Entity::PLACEHOLDER,
        KeyCode::KeyV,
        Key::Character("v".into()),
        ButtonState::Pressed,
        Some("v"),
        false,
    );
    assert!(mods.is_paste(&v_ev));
    assert!(mods.shortcut());

    let bs_ev = key_event(
        Entity::PLACEHOLDER,
        KeyCode::Backspace,
        Key::Backspace,
        ButtonState::Pressed,
        None,
        false,
    );
    assert!(mods.is_clear(&bs_ev));

    // Resetting ButtonInput<KeyCode> (as update does each frame) must preserve held modifier via ButtonInput<Key>.
    keys.reset_all();
    let next_frame_mods = Modifiers::read(&keys, Some(&logical));
    assert!(next_frame_mods.is_paste(&v_ev));
    assert!(next_frame_mods.shortcut());

    // AltGr (Ctrl + Alt without Super) is allowed to produce printable text.
    let mut altgr_keys = ButtonInput::<KeyCode>::default();
    altgr_keys.press(KeyCode::ControlLeft);
    altgr_keys.press(KeyCode::AltLeft);
    assert!(!Modifiers::read(&altgr_keys, None).shortcut());

    let paste_key_ev = key_event(
        Entity::PLACEHOLDER,
        KeyCode::Insert,
        Key::Paste,
        ButtonState::Pressed,
        None,
        false,
    );
    assert!(Modifiers::default().is_paste(&paste_key_ev));
}

#[test]
fn text_input_plugin_does_not_override_ime_and_ime_commit_enters_chinese() {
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
    .add_message::<Ime>()
    .add_message::<bevy::picking::events::PointerRelease>()
    .configure_sets(
        PreUpdate,
        bevy::ui::UiSystems::Focus.after(bevy::input::InputSystems),
    );

    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let (mut p, _rx, etx) = test_panel();
    p.step = Step::Create(1);
    app.insert_resource(p);
    app.add_systems(
        PreUpdate,
        update
            .in_set(OnlineInput)
            .after(bevy::ui::UiSystems::Focus)
            .after(bevy::ui_widgets::ImeSystems::HandleEvents),
    );

    // Create step keeps window.ime_enabled == true even with TextInputPlugin running.
    app.update();
    assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(window));

    // Preedit blocks Enter from submitting early and updates panel.preedit.
    app.world_mut().write_message(Ime::Preedit {
        window,
        value: "qingmo".into(),
        cursor: Some((6, 6)),
    });
    app.world_mut().write_message(key_event(
        window,
        KeyCode::Enter,
        Key::Enter,
        ButtonState::Pressed,
        Some("\r"),
        false,
    ));
    app.update();
    assert_eq!(app.world().resource::<Panel>().preedit, "qingmo");
    assert_eq!(app.world().resource::<Panel>().step, Step::Create(1));

    // Commit clears preedit, inserts Chinese text, and blocks same-frame Enter.
    app.world_mut().write_message(Ime::Commit {
        window,
        value: "青墨剑客".into(),
    });
    app.world_mut().write_message(key_event(
        window,
        KeyCode::Enter,
        Key::Enter,
        ButtonState::Pressed,
        Some("\r"),
        false,
    ));
    app.update();
    assert_eq!(app.world().resource::<Panel>().name, "青墨剑客");
    assert!(app.world().resource::<Panel>().preedit.is_empty());
    assert_eq!(app.world().resource::<Panel>().step, Step::Create(1));

    // Holding Ctrl on frame 1 and pressing V on frame 2 does not leak 'v' into the name field,
    // and pastes from the OS clipboard when available (e.g. under Xvfb).
    let clipboard_ok = app
        .world_mut()
        .resource_mut::<bevy::clipboard::Clipboard>()
        .set_text("　萧晚照\r\n")
        .is_ok();
    if clipboard_ok {
        app.world_mut().resource_mut::<Panel>().name.clear();
    }
    let (mod_code, mod_key) = if cfg!(target_os = "macos") {
        (KeyCode::SuperLeft, Key::Super)
    } else {
        (KeyCode::ControlLeft, Key::Control)
    };
    app.world_mut().write_message(key_event(
        window,
        mod_code,
        mod_key.clone(),
        ButtonState::Pressed,
        None,
        false,
    ));
    app.update();
    app.world_mut().write_message(key_event(
        window,
        KeyCode::KeyV,
        Key::Character("v".into()),
        ButtonState::Pressed,
        Some("v"),
        false,
    ));
    app.update();
    app.world_mut().write_message(key_event(
        window,
        mod_code,
        mod_key,
        ButtonState::Released,
        None,
        false,
    ));
    app.update();
    if clipboard_ok {
        assert_eq!(app.world().resource::<Panel>().name, "萧晚照");
    } else {
        assert_eq!(app.world().resource::<Panel>().name, "青墨剑客");
    }
    assert!(!app.world().resource::<Panel>().name.contains('v'));

    // Account, Password, Repeat, Pick, and Connected must keep IME disabled.
    for step in [Step::Account, Step::Password, Step::Repeat, Step::Pick] {
        app.world_mut().resource_mut::<Panel>().step = step;
        app.update();
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
    }

    app.world_mut().resource_mut::<Panel>().step = Step::Create(1);
    app.update();
    assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
    etx.send(Event::Connected).unwrap();
    app.update();
    assert_eq!(app.world().resource::<Panel>().step, Step::Connected);
    assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
}

#[test]
fn connection_badge_uses_measured_rtt_and_expires_stale_frames() {
    let b = Bridge::mock(1);
    assert!(b.status(false, 2).is_none());
    let now = Instant::now();
    {
        let mut t = b.0.lock().unwrap();
        t.latency.last = Some(now);
        t.latency.observe(now, Duration::from_millis(40));
        t.latency.observe(now, Duration::from_millis(80));
    }
    let status = b.status(true, 2).unwrap().0;
    assert!(status.contains("2 线") && status.contains("50 ms") && status.contains("抖动 10 ms"));
    b.0.lock().unwrap().latency.last = Some(now - Duration::from_secs(2));
    assert_eq!(b.status(false, 2).unwrap().0, "连接不稳定");
    b.0.lock().unwrap().epoch = 0;
    assert!(b.status(false, 2).is_none());
}

#[test]
fn creation_cycles_through_every_enabled_school_and_wraps() {
    let (mut panel, _, _) = test_panel();
    panel.step = Step::Create(1);
    let mut expected = vec![School::Swordsman];
    if game_core::archer_creation_enabled(std::env::var("SWORDMAN_ARCHER").as_deref().ok()) {
        expected.push(School::Archer);
    }
    if game_core::umbrella_creation_enabled(std::env::var("SWORDMAN_UMBRELLA").as_deref().ok()) {
        expected.push(School::Umbrella);
    }
    if game_core::embroiderer_creation_enabled(
        std::env::var("SWORDMAN_EMBROIDERER").as_deref().ok(),
    ) {
        expected.push(School::Embroiderer);
    }
    for school in expected {
        assert_eq!(classes()[panel.class_index], school);
        panel.input_with_mods(KeyCode::Tab, "", false, false);
    }
    assert_eq!(panel.class_index, 0);
}

#[test]
fn roster_clicks_only_select_until_an_explicit_action() {
    use RoleControl::*;
    let (mut p, rx, _events) = test_panel();
    p.apply_event(Event::Roster(vec![json!({
        "slot":4,"name":"听风","id":"72","school":"Archer","level":7,
        "online":false,"hosted":false,"revision":"105"
    })]));
    assert_eq!(p.selected, 4);
    p.role_click(Slot(6), 0);
    p.insert("初见");
    let school = *classes().last().unwrap();
    p.role_click(Class(school), 0);
    assert_eq!(classes()[p.class_index], school);
    assert_eq!(p.name, "初见");
    p.role_click(Slot(4), 0);
    assert_eq!(p.step, Step::Pick);
    p.role_click(Delete, 0);
    assert_eq!(p.step, Step::Delete);
    p.role_click(Slot(6), 0);
    assert_eq!(p.step, Step::Delete);
    p.input_with_mods(KeyCode::Escape, "", false, false);
    assert_eq!(p.step, Step::Pick);
    p.role_click(ConfirmDelete, 0);
    assert!(rx.try_recv().is_err());
    p.role_click(Delete, 0);
    p.role_click(ConfirmDelete, 0);
    assert!(
        matches!(rx.try_recv(), Ok(Command::Delete {id, revision}) if id=="72" && revision=="105")
    );
    assert_eq!(p.step, Step::Waiting);
    p.apply_event(Event::Roster(vec![]));
    assert!(matches!(p.step, Step::Create(_)));
    p.role_click(Slot(4), 0);
    p.insert("初见");
    p.role_click(Submit, 0);
    assert!(matches!(rx.try_recv(), Ok(Command::Create(4, name, _)) if name=="初见"));
}

#[test]
fn online_and_hosted_characters_allow_entry_but_not_removal() {
    for (online, hosted) in [(true, false), (false, true)] {
        let (mut p, rx, _events) = test_panel();
        p.apply_event(Event::Roster(vec![json!({
            "id":"42","slot":2,"online":online,"hosted":hosted,"revision":"3"
        })]));
        p.role_click(RoleControl::Delete, 0);
        assert_eq!(p.step, Step::Pick);
        p.role_click(RoleControl::Submit, 0);
        assert!(matches!(rx.try_recv(), Ok(Command::Select(id, None)) if id=="42"));
    }
}

#[test]
fn delete_confirmation_supports_tab_and_enter_with_safe_default() {
    use RoleControl::*;
    let (mut p, rx, _events) = test_panel();
    p.apply_event(Event::Roster(vec![json!({
        "slot":1,"name":"青岚","id":"99","school":"Swordsman","level":12,
        "online":false,"hosted":false,"revision":"7"
    })]));
    p.role_click(Delete, 0);
    assert_eq!(p.step, Step::Delete);
    assert!(!p.delete_confirm);

    // Default Enter safely cancels deletion.
    p.input_with_mods(KeyCode::Enter, "", false, false);
    assert_eq!(p.step, Step::Pick);
    assert!(rx.try_recv().is_err());

    // Tab switches focus to ConfirmDelete, then Enter / NumpadEnter sends Delete.
    for enter in [KeyCode::Enter, KeyCode::NumpadEnter] {
        p.role_click(Delete, 0);
        p.input_with_mods(KeyCode::Tab, "", false, false);
        assert!(p.delete_confirm);
        p.input_with_mods(enter, "", false, false);
        assert!(
            matches!(rx.try_recv(), Ok(Command::Delete { id, revision }) if id == "99" && revision == "7")
        );
        assert!(!p.delete_confirm);
        assert_eq!(p.step, Step::Waiting);
        p.step = Step::Pick;
    }
}

#[test]
fn auto_reconnect_policy_retries_transient_drops_and_aborts_on_takeover_or_protocol_errors() {
    use protocol::ErrorCode::*;
    assert!(can_auto_reconnect(None, true));
    assert!(can_auto_reconnect(Some(Timeout), true));
    assert!(can_auto_reconnect(Some(Unavailable), true));
    assert!(can_auto_reconnect(Some(Expired), false));
    assert!(!can_auto_reconnect(Some(Expired), true));
    for fatal in [
        ExpectedJoin,
        Version,
        Malformed,
        InvalidIntent,
        Unsupported,
        RateLimit,
    ] {
        assert!(!can_auto_reconnect(Some(fatal), false), "{fatal:?}");
        assert!(!can_auto_reconnect(Some(fatal), true), "{fatal:?}");
    }

    // Own stale lease (same epoch) auto-confirms, whereas newer epoch (another device) aborts.
    assert_eq!(check_reconnect_takeover(7, 7), Ok(7));
    assert!(check_reconnect_takeover(8, 7).is_err());
    assert!(check_reconnect_takeover(7, 0).is_err());

    let b = Bridge::mock(3);
    b.0.lock().unwrap().reconnecting = true;
    assert_eq!(b.status(false, 1).unwrap().0, "连接中断，正在重连…");
    // Outgoing intents are gated while reconnecting so stale-epoch packets never queue.
    assert!(b.try_send(3, || Some(("x".into(), ()))).is_none());
}
