#[derive(Default)]
pub struct Keyboard {
    sequence: u64,
    wait_release: bool,
    cancelling: bool,
    direction: Vec2,
    automatic: bool,
    pointer: Option<usize>,
}

impl Keyboard {
    fn sample(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        settings: &Settings,
        shortcut: Option<KeyCode>,
        pointer: Option<usize>,
    ) -> Actions {
        let [medicine, recall, interact, special, leave, ..] = settings.extra;
        let [up, left, down, right, jump, first, second, third] = settings.keys;
        let axis =
            |positive, negative, prior: f32| match (keys.pressed(positive), keys.pressed(negative))
            {
                (true, true) if keys.just_pressed(positive) != keys.just_pressed(negative) => {
                    if keys.just_pressed(positive) {
                        1.
                    } else {
                        -1.
                    }
                }
                (true, true) if prior == 0. => 0.,
                (true, true) => prior.signum(),
                (p, n) => (p as i8 - n as i8) as f32,
            };
        self.direction = Vec2::new(
            axis(right, left, self.direction.x),
            axis(down, up, self.direction.y),
        );
        let pressed = |key| keys.just_pressed(key) || shortcut == Some(key);
        let travel = if pressed(interact) {
            Some(Travel::Interact)
        } else if pressed(special) {
            Some(Travel::Practice)
        } else if pressed(leave) {
            Some(Travel::ReturnToTown)
        } else if pressed(recall) {
            Some(Travel::ReturnToInn)
        } else {
            None
        };
        let previous = std::mem::replace(&mut self.pointer, pointer);
        let mut released = 0;
        let keys_by_slot = [first, second, third];
        let slots = std::array::from_fn(|i| {
            let key = keys_by_slot[i];
            let captured = pointer == Some(i);
            let was_captured = previous == Some(i);
            let held = captured || keys.pressed(key);
            if !held && (was_captured || keys.just_released(key)) {
                released |= 1 << i;
            }
            SlotInput {
                pressed: (!was_captured && keys.just_pressed(key))
                    || (captured && !was_captured && !keys.pressed(key)),
                held,
            }
        });
        Actions {
            direction: self.direction,
            medicine: pressed(medicine),
            jump: pressed(jump),
            released,
            cancel: false,
            slots,
            travel,
        }
    }
}

#[derive(SystemParam)]
pub struct ClientState<'w, 's> {
    hall: Option<Res<'w, crate::multiplayer::hall::Hall>>,
    network: Option<ResMut<'w, crate::multiplayer::Network>>,
    controls: ResMut<'w, Controls>,
    travel: Option<Res<'w, crate::waypoints::Travel>>,
    halt: Option<ResMut<'w, Halt>>,
    menu: ResMut<'w, Menu>,
    login: Option<Res<'w, crate::login::Login>>,
    panels: Option<Res<'w, crate::panels::Panels>>,
    loading: Option<Res<'w, Loading>>,
    windows: Query<'w, 's, &'static Window>,
    recording: Option<Res<'w, Recording>>,
}

type InputActor<'a> = (
    Entity,
    &'a Character,
    &'a InputCursor,
    &'a mut Visit,
    Option<&'a mut Pilot>,
);

pub fn read_keys(
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    mut client: ClientState,
    local: Single<InputActor<'_>, With<LocalPlayer>>,
    mut heroes: Query<&mut Hero>,
    mut keyboard: Local<Keyboard>,
    mut queue: ResMut<InputQueue>,
) {
    let (entity, character, cursor, mut visit, mut pilot) = local.into_inner();
    let shortcut = client.controls.shortcut.take();
    let clicked = std::mem::take(&mut client.controls.toggle);
    let automatic = pilot.as_ref().is_some_and(|p| p.enabled());
    let focused = client.recording.is_some() || client.windows.iter().all(|w| w.focused);
    if keyboard.automatic && !automatic {
        // A stop initiated by the controller (death, failed transfer, etc.).
        heroes.get_mut(entity).unwrap().release_input();
        queue.cancel_auto(character.id);
    }
    keyboard.automatic = automatic;
    if client.login.is_some()
        || client.menu.blocks_game()
        || client.panels.as_ref().is_some_and(|p| p.blocks())
    {
        keyboard.wait_release = true;
    }
    // The map toggle is a UI action. Let it close while a combat key
    // is still down, but never replay that held key on resume.
    if visit.map || !focused {
        keyboard.wait_release = keys.any_pressed(settings.keys);
    }
    // A fresh manual press after refocusing may take over a running
    // pilot. A held key from the other application cannot take over.
    let resume_pilot = automatic && focused && !visit.map && keys.any_just_pressed(settings.keys);
    if keyboard.wait_release && (!keys.any_pressed(settings.bindings()) || resume_pilot) {
        keyboard.wait_release = false;
    }
    let ui_blocked = client.hall.as_ref().is_some_and(|h| h.captures_input())
        || client.loading.is_some()
        || client.login.is_some()
        || client.panels.as_ref().is_some_and(|p| p.blocks())
        || client.menu.blocks_game();
    let blocked = ui_blocked || keyboard.wait_release;
    // Map and menu are local UI. They must respond even on a frame with no tick.
    if focused
        && !ui_blocked
        && (!keyboard.wait_release || visit.map)
        && (!matches!(
            visit.scene,
            crate::scene::Scene::Court(_) | crate::scene::Scene::Trial(..)
        ) || client
            .travel
            .as_deref()
            .is_some_and(crate::waypoints::Travel::is_tour))
        && (keys.just_pressed(settings.extra[9])
            || shortcut == Some(settings.extra[9])
            || visit.map && keys.just_pressed(KeyCode::Escape))
    {
        visit.map = !visit.map;
        visit.reading = false;
    }
    let toggle = !matches!(visit.scene, crate::scene::Scene::Trial(..))
        && focused
        && !blocked
        && !visit.map
        && (clicked || keys.just_pressed(settings.extra[11]));
    if toggle && let Some(net) = client.network.as_mut() {
        net.hosting_panel();
        return;
    }
    let halted = client.halt.as_ref().is_some_and(|h| h.0);
    if toggle
        && halted
        && let Some(halt) = &mut client.halt
    {
        // Acknowledge the interruption. Starting a new run requires a new press.
        halt.0 = false;
    }
    if blocked || visit.map || halted || !focused {
        client.controls.held_slot = None;
        keyboard.pointer = None;
    }
    let online = client.network.is_some();
    if online {
        // Online worlds keep advancing while settings, panels, or the map are
        // open (or when unfocused). Only suppress manual gameplay keys and
        // cleanly release held manual input; never pause simulation or autopilot.
        let pre_world = client.loading.is_some() || client.login.is_some();
        queue.paused = pre_world;
        if pre_world {
            queue.clear();
            keyboard.direction = Vec2::ZERO;
            for mut hero in &mut heroes {
                hero.release_input();
            }
            return;
        }
        if blocked || visit.map || halted || !focused {
            keyboard.direction = Vec2::ZERO;
            if !automatic && !keyboard.cancelling {
                keyboard.cancelling = true;
                keyboard.wait_release |= keys.any_pressed(settings.keys);
                keyboard.sequence = keyboard.sequence.max(cursor.0).saturating_add(1);
                queue.submit(PlayerCommand {
                    actor: character.id,
                    sequence: keyboard.sequence,
                    actions: Actions {
                        cancel: true,
                        ..default()
                    },
                });
            }
            return;
        }
    } else {
        queue.paused = ui_blocked
            || visit.map
            || halted
            || (!automatic && (!focused || keyboard.wait_release));
        if queue.paused {
            queue.clear();
            keyboard.direction = Vec2::ZERO;
            for mut hero in &mut heroes {
                hero.release_input();
            }
            return;
        }
        if !focused || keyboard.wait_release {
            // Never interpret another application's keys as gameplay commands.
            keyboard.direction = Vec2::ZERO;
            return;
        }
    }
    keyboard.cancelling = false;
    let mut actions = keyboard.sample(&keys, &settings, shortcut, client.controls.held_slot);
    if client.menu.take_restart() {
        actions.travel = Some(Travel::Restart);
    }
    if let Some(pilot) = &mut pilot {
        if automatic && (actions.manual() || matches!(visit.scene, crate::scene::Scene::Trial(..)))
        {
            pilot.stop("手动接管");
            heroes.get_mut(entity).unwrap().release_input();
            keyboard.automatic = false;
        } else if toggle && !actions.manual() {
            pilot.toggle();
            keyboard.automatic = pilot.enabled();
            queue.cancel_auto(character.id);
            heroes.get_mut(entity).unwrap().release_input();
            return;
        } else if automatic {
            // A blank keyboard sample would replace the bot's held attack.
            return;
        }
        if actions.manual() {
            pilot.manual_input();
        }
    }
    keyboard.sequence = keyboard.sequence.max(cursor.0).saturating_add(1);
    queue.submit(PlayerCommand {
        actor: character.id,
        sequence: keyboard.sequence,
        actions,
    });
}

#[test]
fn hud_capture_follows_remaps_and_releases_only_after_both_inputs_lift() {
    let mut k = Keyboard::default();
    let mut prefs = Settings::default();
    prefs.keys.swap(5, 6);
    let mut keys = ButtonInput::default();
    let start = k.sample(&keys, &prefs, None, Some(1));
    assert!(start.slots[1].pressed && start.slots[1].held);
    assert!(!k.sample(&keys, &prefs, None, Some(1)).slots[1].pressed);
    keys.press(KeyCode::KeyJ);
    assert!(!k.sample(&keys, &prefs, None, Some(1)).slots[1].pressed);
    keys.clear();
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 0);
    keys.release(KeyCode::KeyJ);
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 2);
    keys.clear();
    k.sample(&keys, &prefs, None, Some(1));
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 2);
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 0);
    assert!(k.sample(&keys, &prefs, Some(prefs.keys[4]), None).jump);
    assert!(k.sample(&keys, &prefs, Some(prefs.extra[0]), None).medicine);
}
