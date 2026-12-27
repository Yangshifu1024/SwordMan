//! Fixed-step game rules, shared by the desktop and headless harness.
use crate::{
    input::{InputQueue, consume},
    movement::step,
    scene::Arenas,
};
use bevy::prelude::*;

#[derive(Default, Resource)]
pub(crate) struct Costs(pub [u64; 6]);

/// 静态碰撞体变更纪元：任何 Collider 新增、修改、变换或移除时递增，使跨帧扫掠缓存安全失效。
#[derive(Resource)]
pub(crate) struct ColliderEpoch(pub u32);

impl Default for ColliderEpoch {
    fn default() -> Self {
        Self(1)
    }
}

type ChangedColliders = (
    Or<(
        Added<avian3d::prelude::Collider>,
        Changed<avian3d::prelude::Collider>,
        Changed<GlobalTransform>,
    )>,
    With<avian3d::prelude::Collider>,
);

fn track_colliders(
    mut epoch: ResMut<ColliderEpoch>,
    changed: Query<(), ChangedColliders>,
    mut removed: RemovedComponents<avian3d::prelude::Collider>,
) {
    if !changed.is_empty() || removed.read().next().is_some() {
        epoch.0 = epoch.0.wrapping_add(1).max(1);
    }
}

pub struct Simulation;
impl Plugin for Simulation {
    fn build(&self, app: &mut App) {
        crate::auto::simulation(app);
        app.insert_resource(Time::<Fixed>::from_hz(game_core::TICK_HZ.into()))
            .init_resource::<InputQueue>()
            .init_resource::<Arenas>()
            .init_resource::<ColliderEpoch>()
            .add_systems(Startup, crate::endgame::colliders)
            .add_systems(
                FixedUpdate,
                (
                    track_colliders,
                    consume,
                    step,
                    crate::loot::settle,
                    crate::endgame::advance,
                )
                    .chain(),
            );
    }
}
