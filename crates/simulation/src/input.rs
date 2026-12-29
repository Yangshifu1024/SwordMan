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
    fn pure_hold(a: &Actions) -> bool {
        !a.cancel
            && a.released == 0
            && !a.jump
            && !a.medicine
            && a.travel.is_none()
            && a.slots.iter().all(|s| !s.pressed)
    }

    pub fn submit(&mut self, command: PlayerCommand) {
        self.cancel_auto(command.actor);
        if self.pending.len() >= 64
            && Self::pure_hold(&command.actions)
            && let Some(last) = self.pending.last_mut()
            && last.actor == command.actor
            && Self::pure_hold(&last.actions)
        {
            last.sequence = command.sequence;
            last.actions = command.actions;
            return;
        }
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

    pub(crate) fn peek_continuous(&self) -> Option<Actions> {
        if self.paused {
            return None;
        }
        self.pending
            .last()
            .or_else(|| self.automatic.last())
            .map(|cmd| Actions {
                direction: cmd.actions.direction,
                slots: cmd.actions.slots.map(|s| SlotInput {
                    pressed: false,
                    held: s.held,
                }),
                ..default()
            })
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
    pub(crate) fn clear(&mut self) {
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
            && (hero.grounded || hero.has_grace())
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
            && (hero.grounded || hero.has_grace())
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
        } else if cmd.actions.travel == Some(Travel::Interact)
            && hero.combat.life > 0
            && (hero.grounded || hero.has_grace())
            && matches!(
                visit.scene,
                crate::scene::Scene::Town | crate::scene::Scene::Field(_)
            )
            && visit.scene.home() == crate::scene::City::Qingmo
            && let Some(msg) = q.inspect_qingmo(
                match visit.scene {
                    crate::scene::Scene::Field(r) => Some(r),
                    _ => None,
                },
                visit.position(&hero),
                hero.feet(1.).y,
            )
        {
            hero.recall.notice = Some(msg);
        } else if cmd.actions.travel == Some(Travel::Interact)
            && hero.combat.life > 0
            && (hero.grounded || hero.has_grace())
            && matches!(
                visit.scene,
                crate::scene::Scene::Chixia | crate::scene::Scene::Field(_)
            )
            && visit.scene.home() == crate::scene::City::Chixia
            && let Some(msg) = q.inspect_chixia(
                match visit.scene {
                    crate::scene::Scene::Field(r) => Some(r),
                    _ => None,
                },
                visit.position(&hero),
                hero.feet(1.).y,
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
mod tests;
