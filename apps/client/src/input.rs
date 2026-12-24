//! Render frames sample controls. Fixed ticks consume each edge once, in order.
use crate::{
    auto::{Halt, Pilot},
    character::{Character, CharacterId, LocalPlayer, WeaponId},
    demo::Recording,
    loading::Loading,
    movement::Hero,
    scene::Arenas,
    settings::{Menu, Settings},
    town::Visit,
};
use bevy::{app::RunFixedMainLoopSystems, ecs::system::SystemParam, prelude::*};

/// Optional client adapter. The fixed simulation can run without any local player.
pub struct LocalControls;
impl Plugin for LocalControls {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .init_resource::<Menu>()
            .init_resource::<Controls>()
            .init_resource::<crate::pacing::WakeGuard>()
            .add_systems(
                First,
                crate::pacing::skip_sleep.after(bevy::time::TimeSystems),
            )
            .add_systems(
                RunFixedMainLoop,
                read_keys.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            );
        app.world_mut().spawn((
            LocalPlayer,
            Character::swordsman(CharacterId(1), "隼", WeaponId(1)),
        ));
    }
}

/// HUD requests share the keyboard's pause, focus and takeover rules.
#[derive(Resource, Default)]
pub(crate) struct Controls {
    toggle: bool,
    // One HUD edge, visible to the menu and panels before read_keys consumes it.
    pub shortcut: Option<KeyCode>,
}
impl Controls {
    pub(crate) fn toggle(&mut self) {
        self.toggle = true;
    }
}

pub fn start_in_town(app: &mut App) {
    let local = app.world().resource_entity::<LocalPlayer>().unwrap();
    app.world_mut()
        .entity_mut(local)
        .insert((Visit::start(), Hero::in_town(crate::town::SPAWN)));
}

pub use game_core::{Actions, PlayerCommand, SlotInput, Travel};

/// Per-character watermark survives respawns, retries and transitions.
#[derive(Component, Default)]
pub struct InputCursor(pub(crate) u64);

#[derive(Resource, Default)]
pub struct InputQueue {
    pending: Vec<PlayerCommand>,
    automatic: Vec<PlayerCommand>,
    pub paused: bool,
}

impl InputQueue {
    pub fn submit(&mut self, command: PlayerCommand) {
        self.cancel_auto(command.actor);
        self.pending.push(command);
    }

    fn cancel_auto(&mut self, actor: CharacterId) {
        self.automatic.retain(|c| c.actor != actor);
    }

    /// One decision per actor and fixed tick. Manual edges always win,
    /// even when several render updates preceded this simulation tick.
    pub(crate) fn submit_auto(
        &mut self,
        actor: CharacterId,
        cursor: &InputCursor,
        actions: Actions,
    ) {
        if self.paused || self.pending.iter().any(|c| c.actor == actor) {
            return;
        }
        self.cancel_auto(actor);
        self.automatic.push(PlayerCommand {
            actor,
            sequence: cursor.0.saturating_add(1),
            actions,
        });
    }

    pub(crate) fn between_samples(&self) -> bool {
        !self.paused && self.pending.is_empty() && self.automatic.is_empty()
    }
    pub(crate) fn drain_online(&mut self) -> Actions {
        let mut actions = Actions::default();
        for cmd in self.pending.drain(..).chain(self.automatic.drain(..)) {
            actions.direction = cmd.actions.direction;
            actions.jump |= cmd.actions.jump;
            actions.medicine |= cmd.actions.medicine;
            actions.travel = cmd.actions.travel.or(actions.travel);
            for (slot, key) in actions.slots.iter_mut().zip(cmd.actions.slots) {
                slot.held = key.held;
                slot.pressed |= key.pressed;
            }
        }
        actions
    }
    fn clear(&mut self) {
        self.pending.clear();
        self.automatic.clear();
    }
}

#[derive(Default)]
pub struct Keyboard {
    sequence: u64,
    wait_release: bool,
    direction: Vec2,
    automatic: bool,
}

impl Keyboard {
    fn sample(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        settings: &Settings,
        shortcut: Option<KeyCode>,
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
        Actions {
            direction: self.direction,
            medicine: keys.just_pressed(medicine),
            jump: keys.just_pressed(jump),
            slots: [first, second, third].map(|key| SlotInput {
                pressed: keys.just_pressed(key),
                held: keys.pressed(key),
            }),
            travel,
        }
    }
}

#[derive(SystemParam)]
pub struct ClientState<'w, 's> {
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
    if keyboard.wait_release && !keys.any_pressed(settings.bindings()) {
        keyboard.wait_release = false;
    }
    let blocked = client.loading.is_some()
        || client.login.is_some()
        || keyboard.wait_release
        || client.panels.as_ref().is_some_and(|p| p.blocks())
        || client.menu.blocks_game();
    // Map and menu are local UI. They must respond even on a frame with no tick.
    if focused
        && !blocked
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
    queue.paused = blocked || visit.map || halted || (!focused && !automatic);
    if queue.paused {
        queue.clear();
        keyboard.direction = Vec2::ZERO;
        for mut hero in &mut heroes {
            hero.release_input();
        }
        return;
    }
    if !focused {
        // Never interpret another application's keys as gameplay commands.
        keyboard.direction = Vec2::ZERO;
        return;
    }
    let mut actions = keyboard.sample(&keys, &settings, shortcut);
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

pub fn consume(
    mut queue: ResMut<InputQueue>,
    mut actors: Query<(
        &Character,
        &mut InputCursor,
        &mut Visit,
        &mut Hero,
        &mut crate::quests::Quests,
        &crate::progression::Progress,
    )>,
    mut arenas: ResMut<Arenas>,
) {
    if queue.paused {
        queue.clear();
        return;
    }
    // A 120 Hz tap and its release can both precede one simulation tick.
    // A 30 Hz render frame can run two ticks, with no new edges on the second.
    let InputQueue {
        pending, automatic, ..
    } = &mut *queue;
    for cmd in pending.drain(..).chain(automatic.drain(..)) {
        let Some((character, mut cursor, mut visit, mut hero, mut q, p)) =
            actors.iter_mut().find(|(c, ..)| c.id == cmd.actor)
        else {
            continue;
        };
        if cmd.sequence <= cursor.0 {
            continue;
        }
        cursor.0 = cmd.sequence;
        crate::recall::command(
            &mut hero,
            &visit,
            character.inn,
            &cmd.actions,
            arenas.get_mut(visit.scene),
        );
        hero.medicine |= cmd.actions.medicine;
        hero.pickup |= cmd.actions.travel == Some(Travel::Practice) && !visit.in_town();
        if cmd.actions.travel == Some(Travel::Interact)
            && hero.combat.life > 0
            && hero.grounded
            && visit.scene.home() == crate::scene::City::Tianque
            && let Some(msg) = q.inspect_sky(
                match visit.scene {
                    crate::scene::Scene::Field(r) => Some(r),
                    _ => None,
                },
                visit.position(&hero),
            )
        {
            hero.recall.notice = Some(msg);
        } else if cmd.actions.travel == Some(Travel::Interact)
            && hero.combat.life > 0
            && hero.grounded
            && visit.scene.home() == crate::scene::City::Beiming
            && let Some(msg) = q.investigate(
                match visit.scene {
                    crate::scene::Scene::Field(r) => Some(r),
                    _ => None,
                },
                visit.position(&hero),
            )
        {
            hero.recall.notice = Some(msg);
        } else {
            visit.travel(&cmd.actions, &q, p, &mut hero, &mut arenas);
        }
        if hero.combat.life > 0 {
            hero.apply_input(&cmd.actions, character.slots());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn client() -> (App, Entity, Entity) {
        let mut app = crate::tests::simulation();
        app.add_plugins(LocalControls)
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Halt(false));
        let window = app
            .world_mut()
            .spawn(Window {
                focused: true,
                ..default()
            })
            .id();
        let actor = app.world().resource_entity::<LocalPlayer>().unwrap();
        let region = crate::scene::Region::Chama;
        app.world_mut().entity_mut(actor).insert((
            Visit {
                scene: crate::scene::Scene::Field(region),
                ..default()
            },
            Hero::field(region, vec2(0., 13.)),
        ));
        app.world_mut()
            .resource_mut::<Arenas>()
            .get_mut(crate::scene::Scene::Field(region));
        app.finish();
        app.cleanup();
        for _ in 0..6 {
            app.update();
        }
        (app, actor, window)
    }

    fn press(app: &mut App, key: Option<KeyCode>) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        if let Some(key) = key {
            keys.press(key);
        }
        app.update();
    }

    #[test]
    fn remapped_hotkey_and_pointer_share_takeover_and_focus_gates() {
        use KeyCode::*;
        let (mut app, actor, window) = client();
        app.world_mut().resource_mut::<Settings>().extra[11] = KeyO;
        press(&mut app, Some(KeyH));
        assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
        press(&mut app, Some(KeyO));
        assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
        press(&mut app, Some(KeyJ));
        let h = app.world().get::<Hero>(actor).unwrap();
        assert!(h.combat.tick > tick && h.combat.swing.is_none());
        assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        press(&mut app, Some(KeyJ));
        assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
        let started = app
            .world()
            .get::<Hero>(actor)
            .unwrap()
            .combat
            .swing
            .as_ref()
            .unwrap()
            .started_at;
        for enabled in [true, false] {
            app.world_mut().resource_mut::<Controls>().toggle();
            press(&mut app, None);
            assert_eq!(app.world().get::<Pilot>(actor).unwrap().enabled(), enabled);
            assert_eq!(
                app.world()
                    .get::<Hero>(actor)
                    .unwrap()
                    .combat
                    .swing
                    .as_ref()
                    .unwrap()
                    .started_at,
                started
            );
        }
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
        app.world_mut().resource_mut::<Controls>().toggle();
        press(&mut app, Some(KeyO));
        assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
        assert_eq!(app.world().get::<Hero>(actor).unwrap().combat.tick, tick);
    }

    #[test]
    fn automatic_commands_use_the_actor_watermark_and_never_displace_manual_edges() {
        let a = CharacterId(1);
        let b = CharacterId(2);
        let mut queue = InputQueue::default();
        let cursor = InputCursor(71);
        let jump = Actions {
            jump: true,
            ..default()
        };
        queue.submit_auto(a, &cursor, jump);
        queue.submit_auto(b, &cursor, jump);
        queue.submit_auto(b, &cursor, Actions::default());
        queue.submit(PlayerCommand {
            actor: a,
            sequence: 72,
            actions: Actions::default(),
        });
        queue.submit_auto(a, &cursor, jump);
        assert_eq!(queue.automatic.len(), 1);
        let only = &queue.automatic[0];
        assert_eq!(
            (only.actor, only.sequence, only.actions.jump),
            (b, 72, false)
        );
        assert_eq!(queue.pending.len(), 1);
        queue.paused = true;
        queue.clear();
        queue.submit_auto(a, &cursor, jump);
        assert!(queue.automatic.is_empty());
    }

    #[test]
    fn wake_up_stops_auto_even_when_the_monotonic_clock_excludes_sleep() {
        let (mut app, actor, _) = client();
        press(&mut app, Some(KeyCode::KeyH));
        let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
        let now = app.world().resource::<Time<Real>>().last_update().unwrap();
        app.insert_resource(TimeUpdateStrategy::ManualInstant(
            now + Duration::from_millis(17),
        ));
        app.insert_resource(crate::pacing::WakeGuard(Some(
            web_time::SystemTime::now() - Duration::from_secs(600),
        )));
        press(&mut app, None);
        assert_eq!(
            app.world().resource::<Time<Real>>().delta(),
            Duration::from_millis(17)
        );
        assert_eq!(
            app.world().resource::<Time<Virtual>>().delta(),
            Duration::ZERO
        );
        assert_eq!(app.world().get::<Hero>(actor).unwrap().combat.tick, tick);
        assert!(app.world().resource::<Halt>().0);
        assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
    }

    #[test]
    fn sleeping_for_two_seconds_discards_catchup_and_requires_deliberate_restart() {
        let (mut app, actor, _) = client();
        press(&mut app, Some(KeyCode::KeyH));
        let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(2)));
        press(&mut app, None);
        assert!(app.world().resource::<Halt>().0);
        assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
        assert_eq!(
            app.world().resource::<Time<Virtual>>().delta(),
            Duration::ZERO
        );
        let dt = app.world().resource::<Time<Fixed>>().timestep();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(dt));
        press(&mut app, Some(KeyCode::KeyD));
        press(&mut app, Some(KeyCode::KeyH));
        assert_eq!(app.world().get::<Hero>(actor).unwrap().combat.tick, tick);
        assert!(!app.world().resource::<Halt>().0);
        assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
        press(&mut app, None);
        press(&mut app, Some(KeyCode::KeyH));
        assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
    }
}
