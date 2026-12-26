//! Render frames sample controls. Fixed ticks consume each edge once, in order.
#[cfg(not(headless))]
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
#[cfg(headless)]
use crate::{
    character::{Character, CharacterId},
    movement::Hero,
    scene::Arenas,
    town::Visit,
};
use bevy::{app::RunFixedMainLoopSystems, ecs::system::SystemParam, prelude::*};
#[cfg(not(headless))]
include!("input_plugin.rs");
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
        // A held refresh can coalesce with its press. Opposite edges must
        // travel in separate, ordered intents even on a slow render frame.
        let mut edges = 0;
        let mut count = 0;
        for cmd in &self.pending {
            let a = cmd.actions;
            let pressed = a
                .slots
                .iter()
                .enumerate()
                .fold(0u8, |m, (i, k)| m | (u8::from(k.pressed) << i));
            let changes = pressed | a.released;
            if count > 0 && (a.cancel || edges & changes != 0) {
                break;
            }
            count += 1;
            edges |= changes;
            if a.cancel {
                break;
            }
        }
        for cmd in self.pending.drain(..count).chain(self.automatic.drain(..)) {
            actions.cancel |= cmd.actions.cancel;
            actions.released |= cmd.actions.released;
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

#[cfg(not(headless))]
include!("input_keyboard.rs");
pub fn consume(
    mut queue: ResMut<InputQueue>,
    mut actors: Query<(
        Entity,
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
    // Resolve bursts in linear time without changing manual/auto order or
    // sorting commands. For a single player keep the allocation-free scan.
    let index = (pending.len() + automatic.len() > 4).then(|| {
        actors
            .iter()
            .map(|(entity, c, ..)| (c.id, entity))
            .collect::<std::collections::HashMap<_, _>>()
    });
    for cmd in pending.drain(..).chain(automatic.drain(..)) {
        let actor = if let Some(index) = &index {
            index.get(&cmd.actor).and_then(|e| actors.get_mut(*e).ok())
        } else {
            actors.iter_mut().find(|(_, c, ..)| c.id == cmd.actor)
        };
        let Some((_, character, mut cursor, mut visit, mut hero, mut q, p)) = actor else {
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

#[cfg(all(test, not(headless)))]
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
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.update();
        assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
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
