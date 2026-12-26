//! The local profile screen lives above both cameras used during chapter warmup.
pub(crate) mod ui;

use crate::save::Session;
use bevy::{
    input_focus::{FocusCause, InputFocus},
    prelude::*,
    text::{EditableText, EditableTextSystems, TextEdit},
    ui::RelativeCursorPosition,
    window::Ime,
};

pub fn install(app: &mut App) {
    app.init_resource::<Login>()
        .add_systems(PostStartup, ui::spawn)
        .add_systems(Update, ui::draw.run_if(resource_exists::<Login>))
        // TextInput queues keyboard, paste and IME edits in PreUpdate. Wait
        // for the corresponding buffer update before reading the name.
        .add_systems(
            PostUpdate,
            interact
                .after(EditableTextSystems)
                .run_if(resource_exists::<Login>),
        );
}

pub use game_core::validate_name;

const NAMES: [&str; 10] = [
    "沈听澜",
    "叶知秋",
    "柳青川",
    "陆行舟",
    "萧晚照",
    "苏枕月",
    "林见山",
    "顾长风",
    "谢微雨",
    "温岚",
];

pub(crate) fn suggestion_excluding(current: &str, taken: &[&str], seed: usize) -> &'static str {
    let trimmed = current.trim();
    let mut choices = NAMES
        .into_iter()
        .filter(|&name| name != trimmed && !taken.contains(&name));
    let count = choices.clone().count();
    if count == 0 {
        return NAMES[seed % NAMES.len()];
    }
    choices.nth(seed % count).unwrap()
}

pub(crate) fn suggestion(current: &str, saved: Option<&str>, seed: usize) -> &'static str {
    match saved {
        Some(name) => suggestion_excluding(current, &[name], seed),
        None => suggestion_excluding(current, &[], seed),
    }
}

pub(crate) fn strip_controls(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_control()).collect()
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    #[default]
    First,
    Returning,
    Rename,
    Recovery,
}

impl Mode {
    fn editing(self) -> bool {
        matches!(self, Self::First | Self::Rename)
    }

    fn controls(self) -> &'static [Control] {
        use Control::*;
        match self {
            Self::First => &[Field, Secondary, Submit],
            Self::Rename => &[Field, Secondary, Submit, Cancel],
            Self::Returning => &[Submit, Secondary],
            Self::Recovery => &[Submit],
        }
    }
}

#[derive(Component, Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Control {
    #[default]
    Field,
    Secondary,
    Submit,
    Cancel,
    Exit,
}

#[derive(Resource, Default)]
pub struct Login {
    mode: Mode,
    focus: Control,
    error: Option<String>,
    draft: String,
    /// Restore the same control and keep the untouched draft on cancellation.
    quit_from: Option<Control>,
}

impl Login {
    fn sync(&mut self, session: &Session) {
        self.mode = if session.error.is_some() {
            Mode::Recovery
        } else if session.name.is_some() {
            Mode::Returning
        } else {
            Mode::First
        };
        self.focus = self.mode.controls()[0];
        self.error = None;
        self.draft.clear();
    }

    fn controls(&self) -> &'static [Control] {
        if self.quit_from.is_some() {
            &[Control::Submit, Control::Cancel]
        } else {
            self.mode.controls()
        }
    }

    fn tab(&mut self, back: bool) {
        let order = self.controls();
        let index = order
            .iter()
            .position(|control| self.focus == *control)
            .unwrap_or_default();
        self.focus = order[(index + if back { order.len() - 1 } else { 1 }) % order.len()];
    }

    fn action(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        composing: bool,
        clicked: Option<Control>,
    ) -> Option<Control> {
        use KeyCode::*;
        if composing {
            return None;
        }
        let escape = keys.just_pressed(Escape);
        if escape && self.mode == Mode::Rename && self.quit_from.is_none() {
            return Some(Control::Cancel);
        }
        if self.quit_from.is_none() && (escape || crate::settings::quit_shortcut(keys)) {
            self.quit_from = Some(self.focus);
            self.focus = Control::Submit;
            return None;
        }
        let selected = if escape {
            Control::Cancel
        } else if keys.just_pressed(Tab) {
            self.tab(keys.pressed(ShiftLeft) || keys.pressed(ShiftRight));
            return None;
        } else if let Some(control) = clicked {
            control
        } else if keys.just_pressed(Enter) || keys.just_pressed(NumpadEnter) {
            if self.focus == Control::Field {
                Control::Submit
            } else {
                self.focus
            }
        } else {
            return None;
        };
        if let Some(original) = self.quit_from {
            if selected == Control::Submit {
                return Some(Control::Exit);
            }
            if selected == Control::Cancel {
                self.quit_from = None;
                self.focus = original;
            }
            return None;
        }
        Some(selected)
    }
}

#[derive(Component)]
struct Screen(Vec2);
#[derive(Component)]
struct OnlineEntry;

#[derive(bevy::ecs::system::SystemParam)]
struct LoginInput<'w, 's> {
    focus: ResMut<'w, InputFocus>,
    field: Single<'w, 's, (Entity, &'static mut EditableText), With<ui::NameField>>,
    controls: Query<'w, 's, (&'static Control, &'static RelativeCursorPosition)>,
    ime: MessageReader<'w, 's, Ime>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    online: Query<'w, 's, &'static RelativeCursorPosition, With<OnlineEntry>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window>,
    recording: Option<Res<'w, crate::demo::Recording>>,
}

fn interact(
    mut cmd: Commands,
    mut state: ResMut<Login>,
    mut session: ResMut<Session>,
    mut input: LoginInput,
    screen: Single<Entity, With<Screen>>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (entity, mut text) = input.field.into_inner();
    // The commit and the Enter used to choose a candidate can arrive in
    // either order. is_composing() alone is already false after the commit.
    let mut composing = text.is_composing();
    for event in input.ime.read() {
        composing |= matches!(event, Ime::Commit { .. } | Ime::Preedit { .. });
    }
    if !input.window.focused && input.recording.is_none() {
        return;
    }
    if input.mouse.just_pressed(MouseButton::Left)
        && input.online.iter().any(|c| c.cursor_over)
        && !composing
        && state.quit_from.is_none()
    {
        // Run the online client without the local profile and simulation plugins.
        match std::env::current_exe()
            .and_then(|exe| std::process::Command::new(exe).arg("--online").spawn())
        {
            Ok(_) => {
                exit.write(AppExit::Success);
            }
            Err(_) => state.error = Some("无法启动联网角色".into()),
        }
        return;
    }
    if !composing && state.quit_from.is_none() && state.mode != Mode::Rename {
        use crate::character::{CharacterId, School};
        if input.keys.just_pressed(KeyCode::F2) {
            let slot = CharacterId(3 - session.slot().0);
            session.select_slot(slot);
            text.clear();
            state.sync(&session);
            state.draft.clear();
            state.error = None;
        } else if state.mode == Mode::First
            && input.keys.just_pressed(KeyCode::F3)
            && crate::character::archer_creation()
        {
            let school = match session.slot().1 {
                School::Archer => School::Swordsman,
                School::Swordsman => School::Archer,
            };
            session.select_school(school);
        }
    }
    if state.mode.editing() && state.quit_from.is_none() {
        let value = text.value().to_string();
        let clean = strip_controls(&value);
        if clean != value {
            text.clear();
            text.editor_mut().set_text(&clean);
            text.queue_edit(TextEdit::TextEnd(false));
        }
        if clean != state.draft {
            state.draft = clean;
            state.error = None;
        }
    }

    let clicked = if input.mouse.just_pressed(MouseButton::Left) {
        input
            .controls
            .iter()
            .find(|(c, pos)| pos.cursor_over && state.controls().contains(c))
            .map(|(c, _)| *c)
    } else {
        None
    };
    use Control::*;
    match state.action(&input.keys, composing, clicked) {
        Some(Exit) => {
            exit.write(AppExit::Success);
            return;
        }
        Some(Field) => state.focus = Field,
        Some(Cancel) => {
            text.clear();
            state.sync(&session);
        }
        Some(Secondary) => {
            let value = if state.mode == Mode::Returning {
                state.mode = Mode::Rename;
                session.name.as_deref().unwrap_or_default()
            } else {
                suggestion(
                    &state.draft,
                    session.name.as_deref(),
                    time.elapsed().subsec_nanos() as usize,
                )
            };
            state.error = None;
            state.draft = value.to_owned();
            text.clear();
            text.editor_mut().set_text(value);
            text.queue_edit(TextEdit::SelectAll);
            state.focus = Field;
        }
        Some(Submit) if state.mode == Mode::Recovery => {
            session.reload();
            state.sync(&session);
        }
        Some(Submit) => {
            let result = if state.mode.editing() {
                validate_name(&state.draft).and_then(|name| session.enter(&name))
            } else {
                // Continuing a successfully loaded profile is a read-only action.
                Ok(())
            };
            match result {
                Err(error) => {
                    state.error = Some(error);
                    state.focus = Field;
                }
                Ok(()) if state.mode == Mode::Rename => {
                    text.clear();
                    state.sync(&session);
                }
                Ok(()) => {
                    input.focus.clear();
                    cmd.entity(*screen).despawn();
                    cmd.remove_resource::<Login>();
                    return;
                }
            }
        }
        None => {}
    }
    if state.focus == Field {
        if input.focus.get() != Some(entity) {
            input.focus.set(entity, FocusCause::Navigated);
        }
    } else if input.focus.get() == Some(entity) {
        input.focus.clear();
    }
}

#[cfg(test)]
mod tests {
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
            let suggested = suggestion(" 叶知秋 ", Some("柳青川"), seed);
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
}
