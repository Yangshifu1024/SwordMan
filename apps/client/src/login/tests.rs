use super::*;

#[test]
fn names_are_trimmed_and_counted_by_character() {
    assert_eq!(validate_name("　𠮷野〇Ab012  ").unwrap(), "𠮷野〇Ab012");
    assert_eq!(validate_name("萧").unwrap(), "萧");
    for invalid in [
        "",
        " \t　",
        "顾 长风",
        "长\n风",
        "叶-青",
        "青⚔",
        "０",
        "九八七六五四三二一",
    ] {
        assert!(validate_name(invalid).is_err(), "{invalid:?}");
    }
}

#[test]
fn suggestions_exclude_the_current_and_saved_name() {
    for seed in 0..30 {
        let suggested = suggestion_excluding(" 叶知秋 ", &["柳青川"], seed);
        assert!(!["叶知秋", "柳青川"].contains(&suggested));
        assert!(validate_name(suggested).is_ok());
    }
    assert!(validate_name(suggestion_excluding("沈听澜", &NAMES, 3)).is_ok());
}

#[test]
fn strip_controls_removes_pasted_newlines_and_tabs() {
    assert_eq!(strip_controls("萧晚照\r\n\t"), "萧晚照");
    assert_eq!(strip_controls("青\n墨\r剑客\0"), "青墨剑客");
    assert_eq!(strip_controls("Ab 12"), "Ab 12");
}

#[test]
fn ime_selection_cannot_submit_or_cancel_an_edit() {
    let mut state = Login {
        mode: Mode::Rename,
        ..default()
    };
    for (key, control) in [
        (KeyCode::Enter, Control::Submit),
        (KeyCode::NumpadEnter, Control::Submit),
        (KeyCode::Escape, Control::Cancel),
    ] {
        let mut keys = ButtonInput::default();
        keys.press(key);
        assert_eq!(state.action(&keys, true, None), None);
        assert_eq!(state.action(&keys, false, None), Some(control));
    }
}

fn keys(pressed: &[KeyCode]) -> ButtonInput<KeyCode> {
    let mut keys = ButtonInput::default();
    for &key in pressed {
        keys.press(key);
    }
    keys
}

#[test]
fn quit_requires_a_second_key_and_never_submits_the_login_form() {
    use KeyCode::*;
    for mode in [Mode::First, Mode::Returning, Mode::Recovery] {
        for enter in [Enter, NumpadEnter] {
            let mut state = Login {
                mode,
                focus: mode.controls()[0],
                draft: "听澜".into(),
                ..default()
            };
            let escape = keys(&[Escape]);
            assert_eq!(state.action(&escape, true, None), None);
            assert_eq!(state.quit_from, None);
            assert_eq!(state.action(&keys(&[Escape, enter]), false, None), None);
            assert_eq!(state.quit_from, Some(mode.controls()[0]));
            assert_eq!(state.action(&escape, false, None), None);
            assert_eq!(state.focus, mode.controls()[0]);
            assert_eq!(state.quit_from, None);
            assert_eq!(state.draft, "听澜");
            assert_eq!(state.action(&escape, false, None), None);
            assert_eq!(state.action(&keys(&[enter]), true, None), None);
            assert_eq!(
                state.action(&keys(&[enter]), false, None),
                Some(Control::Exit)
            );
        }
    }
}

#[test]
fn quit_shortcuts_preserve_a_rename_and_allow_returning_to_the_field() {
    use KeyCode::*;
    for pair in [[SuperLeft, KeyQ], [ControlRight, KeyQ], [AltLeft, F4]] {
        let mut state = Login {
            mode: Mode::Rename,
            draft: "叶知秋".into(),
            ..default()
        };
        assert_eq!(state.action(&keys(&pair), true, None), None);
        assert_eq!(state.quit_from, None);
        assert_eq!(state.action(&keys(&pair), false, None), None);
        assert_eq!(state.controls(), &[Control::Submit, Control::Cancel]);
        assert_eq!(state.action(&keys(&[Tab]), false, None), None);
        assert_eq!(state.action(&keys(&[Enter]), false, None), None);
        assert_eq!(state.focus, Control::Field);
        assert_eq!(state.quit_from, None);
        assert_eq!(state.draft, "叶知秋");
        assert_eq!(
            state.action(&keys(&[Escape]), false, None),
            Some(Control::Cancel)
        );
    }
}

#[test]
fn delete_confirmation_defaults_to_cancel_and_locks_slot_and_class() {
    use Control::*;
    let mut state = Login {
        mode: Mode::Delete,
        focus: Cancel,
        ..default()
    };
    for clicked in [Slot(2), Class(School::Archer), Submit, Delete] {
        assert_eq!(state.action(&keys(&[]), false, Some(clicked)), None);
    }
    for key in [KeyCode::Escape, KeyCode::Enter] {
        assert_eq!(state.action(&keys(&[key]), false, None), Some(Cancel));
    }
    assert_eq!(
        state.action(&keys(&[]), false, Some(ConfirmDelete)),
        Some(ConfirmDelete)
    );
    state.mode = Mode::Returning;
    assert_eq!(state.action(&keys(&[]), false, Some(ConfirmDelete)), None);
    assert_eq!(
        state.action(&keys(&[]), false, Some(Slot(2))),
        Some(Slot(2))
    );
    assert_eq!(
        state.action(&keys(&[]), false, Some(Class(School::Archer))),
        None
    );
}

#[test]
fn six_slots_support_range_checks_shortcuts_and_initial_selection() {
    use Control::*;
    use KeyCode::*;
    for mode in [Mode::First, Mode::Returning, Mode::Recovery] {
        let mut state = Login {
            mode,
            focus: mode.controls()[0],
            ..default()
        };
        for slot in 1..=LOCAL_SLOTS {
            assert_eq!(
                state.action(&keys(&[]), false, Some(Slot(slot))),
                Some(Slot(slot))
            );
        }
        assert_eq!(state.action(&keys(&[]), false, Some(Slot(0))), None);
        assert_eq!(
            state.action(&keys(&[]), false, Some(Slot(LOCAL_SLOTS + 1))),
            None
        );
        for slot in 1..=LOCAL_SLOTS {
            let expected = (slot % LOCAL_SLOTS) + 1;
            assert_eq!(
                state.slot_shortcut(&keys(&[F2]), slot),
                Some(Slot(expected))
            );
        }
    }
    let mut delete = Login {
        mode: Mode::Delete,
        focus: Cancel,
        ..default()
    };
    for slot in 1..=LOCAL_SLOTS {
        assert_eq!(delete.action(&keys(&[]), false, Some(Slot(slot))), None);
        assert_eq!(delete.slot_shortcut(&keys(&[F2]), slot), None);
    }

    let digit_pairs = [
        (1, [Digit1, Numpad1]),
        (2, [Digit2, Numpad2]),
        (3, [Digit3, Numpad3]),
        (4, [Digit4, Numpad4]),
        (5, [Digit5, Numpad5]),
        (6, [Digit6, Numpad6]),
    ];
    for mode in [Mode::Returning, Mode::Recovery] {
        let state = Login { mode, ..default() };
        for (slot, pair) in digit_pairs {
            for key in pair {
                assert_eq!(state.slot_shortcut(&keys(&[key]), 1), Some(Slot(slot)));
                for modifier in [ControlLeft, AltLeft, SuperLeft] {
                    assert_eq!(state.slot_shortcut(&keys(&[modifier, key]), 1), None);
                }
            }
        }
        let quitting = Login {
            mode,
            quit_from: Some(Submit),
            ..default()
        };
        assert_eq!(quitting.slot_shortcut(&keys(&[F2]), 1), None);
        assert_eq!(quitting.slot_shortcut(&keys(&[Digit2]), 1), None);
    }
    for mode in [Mode::First, Mode::Rename, Mode::Delete] {
        let state = Login { mode, ..default() };
        for (_, pair) in digit_pairs {
            for key in pair {
                assert_eq!(state.slot_shortcut(&keys(&[key]), 1), None);
            }
        }
    }

    let role = || roster::Card::Role {
        name: "听雨".into(),
        school: Some(School::Umbrella),
        level: 1,
        status: "",
    };
    let mut cards = std::array::from_fn::<_, 6, _>(|_| roster::Card::Empty);
    assert_eq!(ui::initial_slot(&cards), None);
    cards[3] = role();
    assert_eq!(ui::initial_slot(&cards), Some(CharacterId(4)));
    cards[1] = roster::Card::Broken;
    assert_eq!(ui::initial_slot(&cards), Some(CharacterId(4)));
    cards[3] = roster::Card::Empty;
    assert_eq!(ui::initial_slot(&cards), None);
    cards[3] = role();
    cards[0] = roster::Card::Broken;
    assert_eq!(ui::initial_slot(&cards), None);
    cards[0] = role();
    assert_eq!(ui::initial_slot(&cards), None);
}
