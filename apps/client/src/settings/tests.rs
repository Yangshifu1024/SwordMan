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
fn missing_alert_preferences_default_to_enabled_without_changing_existing_settings() {
    let mut prefs = Settings {
        fps_limit: 60,
        mute_in_background: true,
        ..default()
    };
    let mut old = serde_json::to_value(prefs).unwrap();
    old.as_object_mut().unwrap().remove("notifications");
    assert_eq!(decode_legacy(&old).unwrap(), prefs);
    assert!(prefs.notifications.friend_online && prefs.notifications.guild_online);
    old["notifications"] = serde_json::json!({"guild_online": false});
    prefs.notifications.guild_online = false;
    assert_eq!(decode_legacy(&old).unwrap(), prefs);
    assert_roundtrip(prefs);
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
    json.as_object_mut().unwrap().remove("mute_in_background");
    json.as_object_mut().unwrap().remove("fullscreen");
    let mut current = decode_legacy(&json).unwrap();
    assert_eq!(current, old);
    assert_eq!(current.volumes, [25, 25, 45, 35]);
    current.volumes = [0, 100, 31, 76];
    current.mute_in_background = true;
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

#[test]
fn legacy_layout_is_ignored_without_losing_other_settings() {
    let mut prefs = Settings {
        mute_in_background: true,
        show_fps: false,
        ..default()
    };
    prefs.extra.swap(0, 9);
    let mut json = serde_json::to_value(prefs).unwrap();
    for old in ["Standard", "Compact", "Focus"] {
        json["hud"] = old.into();
        let loaded = Settings::decode(&serde_json::to_vec(&json).unwrap()).unwrap();
        assert_eq!(loaded, prefs);
        let saved: serde_json::Value = serde_json::from_slice(&loaded.encode().unwrap()).unwrap();
        assert!(saved.get("hud").is_none());
    }
}
