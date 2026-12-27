use super::*;

fn history(s: &Community, offset: usize) -> String {
    wrap_log(&s.messages, offset, 6, 42)
}

#[test]
fn private_chat_leaves_room_for_a_full_party_on_resize() {
    let h = Hall {
        open: true,
        channel: 3,
        lines: Some(12),
        ..default()
    };
    for view in [vec2(800., 600.), vec2(1000., 648.), vec2(1920., 1080.)] {
        let layout = h.layout(view);
        let rows = visible_rows(&h, &layout, 4, 0.);
        let top = layout.height - layout.chat_bottom - chat_height(&h, rows);
        assert!(rows >= 2 && top >= PARTY_TOP + 4. * PARTY_STEP);
    }
    for view in [vec2(1152., 648.), vec2(1920., 1080.)] {
        let layout = h.layout(view);
        let field_rows = visible_rows(&h, &layout, 4, 54.);
        let field_top = layout.height - layout.chat_bottom - chat_height(&h, field_rows);
        assert!(field_rows >= 2);
        assert!(field_top >= PARTY_TOP + 4. * PARTY_STEP + 60.);
    }
    let closed = Hall {
        open: false,
        ..default()
    };
    let narrow = closed.layout(vec2(1000., 648.));
    let narrow_rows = visible_rows(&closed, &narrow, 4, 54.);
    let narrow_top = narrow.height - narrow.chat_bottom - chat_height(&closed, narrow_rows);
    assert!(narrow_rows >= 2);
    assert!(narrow_top >= PARTY_TOP + 4. * PARTY_STEP + 60.);
}

#[test]
fn cardinal_and_edge_indicators_avoid_hud_corners() {
    assert_eq!(cardinal(vec2(10., 0.)), "东");
    assert_eq!(cardinal(vec2(10., -10.)), "东北");
    assert_eq!(cardinal(vec2(0., -10.)), "北");
    assert_eq!(cardinal(vec2(-10., -10.)), "西北");
    assert_eq!(cardinal(vec2(-10., 0.)), "西");
    assert_eq!(cardinal(vec2(-10., 10.)), "西南");
    assert_eq!(cardinal(vec2(0., 10.)), "南");
    assert_eq!(cardinal(vec2(10., 10.)), "东南");

    let screen = vec2(1152., 648.);
    let unit = crate::hud::scale(screen);
    let badge = vec2(96. * unit, 24. * unit);
    let party_len = 4;
    let auto_h = 54.;
    let left_bottom = (crate::auto::overlay::top_for_party(party_len) + auto_h + 10.) * unit;
    for dir in [
        vec2(0., -1.),
        vec2(1., -1.),
        vec2(1., 0.),
        vec2(1., 1.),
        vec2(0., 1.),
        vec2(-1., 1.),
        vec2(-1., 0.),
        vec2(-1., -1.),
    ] {
        let pos = indicator::edge_anchor(screen, unit, dir, badge, party_len, auto_h);
        assert!(pos.x >= 0. && pos.x + badge.x <= screen.x);
        assert!(pos.y >= 52. * unit - 0.1 && pos.y + badge.y <= screen.y - 180. * unit + 0.1);
        assert!(!(pos.x < 286. * unit - 0.1 && pos.y < left_bottom - 0.1));
        assert!(!(pos.x + badge.x > screen.x - 242. * unit + 0.1 && pos.y < 260. * unit - 0.1));
    }
}
#[test]
fn chat_drag_limits_and_reflow_keep_the_original_sender() {
    let mut h = Hall::default();
    let view = vec2(1152., 648.);
    h.resizing = Some((Vec2::ZERO, DEFAULT_CHAT, 3));
    h.resize(view, vec2(1000., -1000.));
    assert!(h.preferred_width() <= view.x * 0.36);
    assert_eq!(line_count(&h), 12);
    let wide = columns(h.preferred_width());
    h.resize(view, vec2(-1000., 1000.));
    assert_eq!(line_count(&h), 2);
    let narrow = columns(h.preferred_width());
    let messages = std::collections::VecDeque::from(["剑".repeat(24)]);
    assert_eq!(logged_lines(&messages, 0, 6, wide).len(), 1);
    let rows = logged_lines(&messages, 0, 6, narrow);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].1, messages[0]);
}
#[test]
fn chat_history_keeps_newest_long_message_and_composes_an_operation() {
    let mut s = Community::default();
    let long = format!(
        "〔私聊 → 甲乙丙丁戊己庚辛〕甲乙丙丁戊己庚辛  {}",
        "剑".repeat(80)
    );
    s.messages.push_back("旧消息".into());
    s.messages.push_back(long.clone());
    // The full private message belongs next to the input field.
    assert_eq!(history(&s, 0).replace('\n', ""), format!("旧消息{long}"));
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

#[test]
fn narrow_private_chat_owns_the_left_column_until_closed() {
    let mut h = Hall {
        open: true,
        channel: 3,
        ..default()
    };
    let layout = h.layout(vec2(1000., 648.));
    let v = Visit {
        scene: crate::scene::Scene::Field(crate::scene::Region::Pine),
        ..default()
    };
    for open in [true, false] {
        if !open {
            h.close();
        }
        let height = h.overlay_height(&v, &crate::auto::Pilot::default(), false, 10);
        assert_eq!(height, if open { 0. } else { 54. });
        let rows = visible_rows(&h, &layout, 4, height);
        let top = layout.height - layout.chat_bottom - chat_height(&h, rows);
        assert!(top >= crate::auto::overlay::top_for_party(4) + height);
    }
}

#[test]
fn chat_releases_space_until_opened_and_keeps_the_selected_feed() {
    let mut hall = Hall {
        channel: 5,
        ..default()
    };
    let b = hall.layout(vec2(1920., 1080.));
    assert_eq!(visible_rows(&hall, &b, 0, 0.), 2);
    assert_eq!(chat_height(&hall, 2), 89.);
    hall.open = true;
    assert_eq!(visible_rows(&hall, &b, 0, 0.), 6);
    assert_eq!(hall.channel, 5);
    hall.open = false;
    hall.lines = Some(4);
    assert_eq!(visible_rows(&hall, &b, 0, 0.), 4);
}
