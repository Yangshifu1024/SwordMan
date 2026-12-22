//! Separate simulation state for each occupied map instance.
use crate::enemy::Arena;
use bevy::prelude::*;
use std::collections::BTreeMap;

/// Courts share static geometry but never share guards across instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scene {
    Town,
    Court(u64),
}

impl Default for Scene {
    fn default() -> Self {
        Self::Court(0)
    }
}

#[derive(Resource)]
pub struct Arenas {
    next: u64,
    rooms: BTreeMap<Scene, Arena>,
}

impl Default for Arenas {
    fn default() -> Self {
        Self {
            next: 1,
            rooms: BTreeMap::from([
                (Scene::Town, Arena::default()),
                (Scene::default(), Arena::default()),
            ]),
        }
    }
}

impl Arenas {
    pub fn get(&self, scene: Scene) -> &Arena {
        &self.rooms[&scene]
    }

    pub fn get_mut(&mut self, scene: Scene) -> &mut Arena {
        self.rooms.entry(scene).or_default()
    }

    pub fn enter(&mut self, challenge: bool) -> Scene {
        let scene = Scene::Court(self.next);
        self.next += 1;
        self.rooms.insert(
            scene,
            if challenge {
                Arena::battle()
            } else {
                Arena::default()
            },
        );
        scene
    }

    pub fn restart(&mut self, previous: Scene) -> Scene {
        // Command consumption precedes the first simulation step. A new
        // participant's empty practice court may not have been allocated yet.
        let challenge = self
            .rooms
            .get(&previous)
            .is_some_and(|arena| !arena.mobs.is_empty());
        self.enter(challenge)
    }

    pub fn retain_occupied(&mut self, occupied: impl Fn(Scene) -> bool) {
        self.rooms
            .retain(|&scene, _| scene == Scene::Town || occupied(scene));
    }
}
