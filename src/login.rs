//! The local profile screen lives above both cameras used during chapter warmup.
mod ui;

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

// Matches the prototype's Unified_Ideograph plus ideographic zero.
// Include supplementary planes (e.g. 𠮷), but exclude punctuation and radicals.
fn allowed(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c as u32,
        0x3007 | 0x3400..=0x4dbf | 0x4e00..=0x9fff |
        0xfa0e..=0xfa0f | 0xfa11 | 0xfa13..=0xfa14 | 0xfa1f | 0xfa21 |
        0xfa23..=0xfa24 | 0xfa27..=0xfa29 |
        0x20000..=0x2a6df | 0x2a700..=0x2b739 | 0x2b740..=0x2b81d |
        0x2b820..=0x2cea1 | 0x2ceb0..=0x2ebe0 | 0x2ebf0..=0x2ee5d |
        0x30000..=0x3134a | 0x31350..=0x323af | 0x323b0..=0x33479)
}

pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err("请先留下你的江湖名号。".into()),
        n if n > 8 => Err(format!("名号最多 8 个字，请删去 {} 个字。", n - 8)),
        _ if name.chars().any(char::is_whitespace) => Err("名号中间不能留空。".into()),
        _ if !name.chars().all(allowed) => Err("请只使用汉字、英文字母或数字。".into()),
        _ => Ok(name.to_owned()),
    }
}

fn suggestion(current: &str, saved: Option<&str>, seed: usize) -> &'static str {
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
    let choices = NAMES
        .into_iter()
        .filter(|&name| name != current.trim() && Some(name) != saved);
    choices.clone().nth(seed % choices.count()).unwrap()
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
}

#[derive(Resource, Default)]
pub struct Login {
    mode: Mode,
    focus: Control,
    error: Option<String>,
    draft: String,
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

    fn tab(&mut self, back: bool) {
        let order = self.mode.controls();
        let index = order
            .iter()
            .position(|control| self.focus == *control)
            .unwrap_or_default();
        self.focus = order[(index + if back { order.len() - 1 } else { 1 }) % order.len()];
    }

    fn shortcut(&self, keys: &ButtonInput<KeyCode>, composing: bool) -> Option<Control> {
        use KeyCode::*;
        if composing {
            return None;
        }
        if keys.just_pressed(Escape) && self.mode == Mode::Rename {
            return Some(Control::Cancel);
        }
        if keys.just_pressed(Enter) || keys.just_pressed(NumpadEnter) {
            return Some(if self.focus == Control::Field {
                Control::Submit
            } else {
                self.focus
            });
        }
        None
    }
}

#[derive(Component)]
struct Screen(Vec2);

fn interact(
    mut cmd: Commands,
    mut state: ResMut<Login>,
    mut session: ResMut<Session>,
    mut focus: ResMut<InputFocus>,
    field: Single<(Entity, &mut EditableText), With<ui::NameField>>,
    screen: Single<Entity, With<Screen>>,
    controls: Query<(&Control, &RelativeCursorPosition)>,
    mut ime: MessageReader<Ime>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    recording: Option<Res<crate::demo::Recording>>,
    time: Res<Time<Real>>,
) {
    let (entity, mut text) = field.into_inner();
    // The commit and the Enter used to choose a candidate can arrive in
    // either order. is_composing() alone is already false after the commit.
    let mut composing = text.is_composing();
    for event in ime.read() {
        composing |= matches!(event, Ime::Commit { .. } | Ime::Preedit { .. });
    }
    if !window.focused && recording.is_none() {
        return;
    }
    if state.mode.editing() {
        let value = text.value().to_string();
        if value != state.draft {
            state.draft = value;
            state.error = None;
        }
    }

    let action = if composing {
        None
    } else if keys.just_pressed(KeyCode::Tab) {
        state.tab(keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight));
        None
    } else if mouse.just_pressed(MouseButton::Left) {
        controls
            .iter()
            .find(|(c, pos)| pos.cursor_over && state.mode.controls().contains(c))
            .map(|(c, _)| *c)
    } else {
        state.shortcut(&keys, composing)
    };
    use Control::*;
    match action {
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
                    focus.clear();
                    cmd.entity(*screen).despawn();
                    cmd.remove_resource::<Login>();
                    return;
                }
            }
        }
        None => {}
    }
    if state.focus == Field {
        if focus.get() != Some(entity) {
            focus.set(entity, FocusCause::Navigated);
        }
    } else if focus.get() == Some(entity) {
        focus.clear();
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
    }

    #[test]
    fn ime_selection_cannot_submit_or_cancel_an_edit() {
        let state = Login {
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
            assert_eq!(state.shortcut(&keys, true), None);
            assert_eq!(state.shortcut(&keys, false), Some(control));
        }
    }
}
