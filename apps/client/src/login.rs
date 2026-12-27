//! The local profile screen lives above both cameras used during chapter warmup.
pub(crate) mod roster;
pub(crate) mod ui;
use crate::{
    character::{CharacterId, School, creation_schools},
    save::{LOCAL_SLOTS, Session},
};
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

pub(crate) fn strip_controls(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_control()).collect()
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    #[default]
    First,
    Returning,
    Rename,
    Recovery,
    Delete,
    Quit,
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
            Self::Returning => &[Submit, Secondary, Delete],
            Self::Delete => &[Cancel, ConfirmDelete],
            Self::Quit => &[Submit, Cancel],
            Self::Recovery => &[Submit],
        }
    }
}

#[derive(Component, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Control {
    #[default]
    Field,
    Secondary,
    Submit,
    Cancel,
    Exit,
    Slot(u8),
    Class(School),
    Delete,
    ConfirmDelete,
    Refresh,
    Logout,
}

#[derive(Resource, Default)]
pub struct Login {
    mode: Mode,
    cards: [roster::Card; LOCAL_SLOTS as usize],
    focus: Control,
    error: Option<String>,
    draft: String,
    /// Restore the same control and keep the untouched draft on cancellation.
    quit_from: Option<Control>,
}

impl Login {
    fn sync(&mut self, session: &Session) {
        self.cards =
            std::array::from_fn(|i| match session.preview_slot(CharacterId(i as u64 + 1)) {
                Ok(Some(p)) => roster::Card::Role {
                    name: if p.name.is_empty() {
                        "尚未取名".into()
                    } else {
                        p.name
                    },
                    school: Some(p.school),
                    level: p.progress.level,
                    status: "",
                },
                Ok(None) => roster::Card::Empty,
                Err(_) => roster::Card::Broken,
            });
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
            Mode::Quit.controls()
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

    fn slot_shortcut(&self, keys: &ButtonInput<KeyCode>, current: u8) -> Option<Control> {
        use KeyCode::*;
        if self.quit_from.is_some()
            || keys.any_pressed([
                ControlLeft,
                ControlRight,
                AltLeft,
                AltRight,
                SuperLeft,
                SuperRight,
            ])
        {
            return None;
        }
        if matches!(self.mode, Mode::First | Mode::Returning | Mode::Recovery)
            && keys.just_pressed(F2)
        {
            return Some(Control::Slot((current % LOCAL_SLOTS) + 1));
        }
        if matches!(self.mode, Mode::Returning | Mode::Recovery) {
            for (slot, pair) in [
                (1, [Digit1, Numpad1]),
                (2, [Digit2, Numpad2]),
                (3, [Digit3, Numpad3]),
                (4, [Digit4, Numpad4]),
                (5, [Digit5, Numpad5]),
                (6, [Digit6, Numpad6]),
            ] {
                if pair.into_iter().any(|key| keys.just_pressed(key)) {
                    return Some(Control::Slot(slot));
                }
            }
        }
        None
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
        if escape && matches!(self.mode, Mode::Rename | Mode::Delete) && self.quit_from.is_none() {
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
        match selected {
            Control::Slot(1..=LOCAL_SLOTS) if self.mode != Mode::Delete => Some(selected),
            Control::Class(s) if self.mode == Mode::First && creation_schools().contains(&s) => {
                Some(selected)
            }
            _ if self.controls().contains(&selected) => Some(selected),
            _ => None,
        }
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
    controls: Query<
        'w,
        's,
        (
            &'static Control,
            &'static RelativeCursorPosition,
            &'static Node,
        ),
    >,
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
        && state.mode != Mode::Delete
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
            .find(|(_, pos, node)| pos.cursor_over && node.display != Display::None)
            .map(|(c, _, _)| *c)
    } else if let Some(shortcut) = state.slot_shortcut(&input.keys, session.slot().0 as u8) {
        Some(shortcut)
    } else if state.mode == Mode::First && input.keys.just_pressed(KeyCode::F3) {
        let schools = creation_schools();
        let index = schools
            .iter()
            .position(|&s| s == session.slot().1)
            .unwrap_or_default();
        Some(Control::Class(schools[(index + 1) % schools.len()]))
    } else {
        None
    };
    use Control::*;
    match state.action(&input.keys, composing, clicked) {
        Some(Exit) => {
            exit.write(AppExit::Success);
            return;
        }
        Some(Slot(slot)) => {
            if u64::from(slot) != session.slot().0 {
                session.select_slot(CharacterId(slot.into()));
                text.clear();
                state.sync(&session);
            } else if state.mode == Mode::Recovery {
                session.reload();
                state.sync(&session);
            }
        }
        Some(Class(school)) => {
            session.select_school(school);
            state.focus = Field;
        }
        Some(Delete) => {
            state.mode = Mode::Delete;
            state.focus = Cancel;
            state.error = None;
        }
        Some(ConfirmDelete) => {
            let result = session.delete_selected();
            text.clear();
            state.sync(&session);
            state.error = result.err();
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
                let taken = state.cards.each_ref().map(|card| match card {
                    roster::Card::Role { name, .. } => name.as_str(),
                    _ => "",
                });
                suggestion_excluding(&state.draft, &taken, time.elapsed().subsec_nanos() as usize)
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
                    crate::diagnostics::step("单机进入游戏");
                    cmd.entity(*screen).despawn();
                    cmd.remove_resource::<Login>();
                    return;
                }
            }
        }
        None | Some(Refresh | Logout) => {}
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
mod tests;
