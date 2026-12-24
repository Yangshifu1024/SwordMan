//! Fixed-step game rules, shared by the desktop, Web and headless harness.
use crate::{
    input::{InputQueue, consume},
    movement::step,
    scene::Arenas,
};
use bevy::prelude::*;

pub struct Simulation;
impl Plugin for Simulation {
    fn build(&self, app: &mut App) {
        crate::auto::simulation(app);
        app.insert_resource(Time::<Fixed>::from_hz(60.))
            .init_resource::<InputQueue>()
            .init_resource::<Arenas>()
            .add_systems(Startup, crate::endgame::colliders)
            .add_systems(
                FixedUpdate,
                (consume, step, crate::loot::settle, crate::endgame::advance).chain(),
            );
    }
}
