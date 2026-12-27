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

/// 2 槽扫掠缓存：地面静置时 Parry3D 接触求解器可能在相邻两个浮点位模式间往返，单槽缓存会持续失配。
#[derive(Clone, Copy)]
pub(crate) struct SweepMemo<T: Copy> {
    slots: [Option<([u32; 8], T)>; 2],
    next: u8,
}

impl<T: Copy> Default for SweepMemo<T> {
    fn default() -> Self {
        Self {
            slots: [None, None],
            next: 0,
        }
    }
}

impl<T: Copy> SweepMemo<T> {
    #[inline]
    pub(crate) fn get(&self, key: &[u32; 8]) -> Option<T> {
        for entry in self.slots.into_iter().flatten() {
            if entry.0 == *key {
                return Some(entry.1);
            }
        }
        None
    }

    #[inline]
    pub(crate) fn insert(&mut self, key: [u32; 8], value: T) {
        for entry in &mut self.slots {
            if let Some((cached, val)) = entry
                && *cached == key
            {
                *val = value;
                return;
            }
        }
        let idx = usize::from(self.next & 1);
        self.slots[idx] = Some((key, value));
        self.next ^= 1;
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
