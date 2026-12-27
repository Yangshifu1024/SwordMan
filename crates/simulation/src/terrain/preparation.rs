//! Field meshes can be built off the main thread. Only the renderable scene
//! waits for them. Static collision and gameplay still use the same lots.
use super::{FieldTriangles, Kind::*, Region, Stonework, ground, scenery};
use crate::{
    character::LocalPlayer,
    loading::Loading,
    login::Login,
    movement::Hero,
    quests::Quests,
    scene::Scene,
    town::{
        Visit,
        occlusion::{Cover, Finishes},
    },
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, futures::check_ready},
};
use std::{collections::BTreeMap, vec::IntoIter};

// The inn spawn is 8 m from the south gate. Start on approach, before the
// 4.5 m interaction radius, without scheduling work for a stationary login.
fn nearby(scene: Scene, pos: Vec2, north_open: bool) -> Option<Region> {
    scene
        .gates()
        .find(|&r| (r != Region::Gorge || north_open) && pos.distance_squared(r.gate()) < 7.5 * 7.5)
}

struct Part {
    mesh: Mesh,
    cover: Option<Cover>,
}

impl Part {
    fn new(geometry: Stonework, cover: Option<Cover>) -> Self {
        // Supply bounds for culling even before the first extraction.
        let final_aabb = geometry.aabb().map(Into::into);
        let mut mesh = geometry.finish();
        // Collision uses the independent lot plan. The render world can
        // take the vertex buffers instead of cloning them on extraction.
        mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
        mesh.final_aabb = final_aabb;
        Self { mesh, cover }
    }
}

// Keep the original draw order and seeds. Only low props join the terrain
// batches. Each possible camera obstruction needs an independent material.
fn generate(region: Region) -> Vec<Part> {
    let mut parts = Vec::new();
    let land_cap = if matches!(
        region,
        Region::Reed | Region::Dunes | Region::Chama | Region::Pine | Region::Stars | Region::Empyrean
    ) {
        524_288
    } else {
        327_680
    };
    let mut land = Stonework::with_capacity(land_cap);
    ground::draw(&mut land, region);
    crate::waypoints::landmark(&mut land, Scene::Field(region));
    for &lot in region.lots() {
        if lot.height < 1.2
            || lot.raised_path()
            || matches!(lot.kind, Water | Steps | Terrace | Railing)
        {
            scenery::draw(&mut land, lot, region);
            continue;
        }
        let capacity = match lot.kind {
            Pine | SnowFir => 1152,
            Gold | Shed => 2304,
            Rock | Cliff | Crystal | IceShard | SunColumn | Watchtower => 1024,
            _ => 512,
        };
        let mut model = Stonework::with_capacity(capacity);
        scenery::draw(&mut model, lot, region);
        let width = if matches!(lot.kind, Pine | Gold | Palm | SnowFir) {
            lot.height * 0.84
        } else {
            lot.size.x
        };
        let center = vec3(lot.center.x, lot.height * 0.5, lot.center.y);
        let half = vec3(width, lot.height, lot.size.y.max(width * 0.5)) * 0.5;
        parts.push(Part::new(model, Some(Cover::field(region, center, half))));
    }
    parts.extend(land.spatial_batches(30.).map(|cell| Part::new(cell, None)));
    parts
}

enum Stage {
    Generating(Task<Vec<Part>>),
    Uploading(IntoIter<Part>),
    Ready,
}

struct Field {
    root: Entity,
    stage: Stage,
}

impl Field {
    fn new(cmd: &mut Commands, region: Region, entering: bool) -> Self {
        let root = cmd
            .spawn((
                Visibility::Hidden,
                Transform::from_translation(region.origin()),
            ))
            .id();
        let stage = if entering {
            // Scripted teleports can skip the approach altogether.
            Stage::Uploading(generate(region).into_iter())
        } else {
            Stage::Generating(AsyncComputeTaskPool::get().spawn(async move { generate(region) }))
        };
        Self { root, stage }
    }

    fn prepare(
        &mut self,
        cmd: &mut Commands,
        meshes: &mut Assets<Mesh>,
        matte: &Handle<StandardMaterial>,
        entering: bool,
    ) {
        if let Stage::Generating(task) = &mut self.stage {
            let parts = if entering {
                // A dash may beat the worker. Finish this one map before
                // revealing it instead of showing a partial first frame.
                block_on(task)
            } else if let Some(parts) = check_ready(task) {
                parts
            } else {
                return;
            };
            self.stage = Stage::Uploading(parts.into_iter());
        }
        let Stage::Uploading(parts) = &mut self.stage else {
            return;
        };
        // Bound both small prop count and dense ground uploads per town frame.
        let mut vertices = 0;
        for (i, part) in parts.by_ref().enumerate() {
            let count = part.mesh.count_vertices();
            vertices += count;
            let mut entity = cmd.spawn((
                ChildOf(self.root),
                FieldTriangles(count / 3),
                Mesh3d(meshes.add(part.mesh)),
                MeshMaterial3d(matte.clone()),
            ));
            if let Some(cover) = part.cover {
                entity.insert(cover);
            }
            if !entering && (i >= 31 || vertices >= 80_000) {
                return;
            }
        }
        self.stage = Stage::Ready;
    }
}

#[derive(Default)]
pub(super) struct Cache {
    fields: BTreeMap<Region, Field>,
    visible: Option<Entity>,
    recent: std::collections::VecDeque<Region>,
}

impl Cache {
    fn prune(&mut self, cmd: &mut Commands) {
        // Evict only render trees. Populations, drops, timers and collision persist.
        while self.recent.len() > 3 {
            let r = self.recent.pop_back().unwrap();
            let field = self.fields.remove(&r).unwrap();
            cmd.entity(field.root).despawn();
        }
    }

    fn prepare(
        &mut self,
        cmd: &mut Commands,
        meshes: &mut Assets<Mesh>,
        region: Region,
        matte: &Handle<StandardMaterial>,
        entering: bool,
    ) -> Option<Entity> {
        if self.recent.front() != Some(&region) {
            self.recent.retain(|&r| r != region);
            self.recent.push_front(region);
        }
        let field = self
            .fields
            .entry(region)
            .or_insert_with(|| Field::new(cmd, region, entering));
        field.prepare(cmd, meshes, matte, entering);
        entering.then_some(field.root)
    }

    fn show(&mut self, cmd: &mut Commands, root: Option<Entity>) {
        if self.visible == root {
            return;
        }
        if let Some(previous) = self.visible {
            cmd.entity(previous).insert(Visibility::Hidden);
        }
        if let Some(next) = root {
            cmd.entity(next).insert(Visibility::Inherited);
        }
        self.visible = root;
    }
}

pub(super) fn build(
    mut cmd: Commands,
    local: Single<(&Hero, &Visit, &Quests), With<LocalPlayer>>,
    mut cache: Local<Cache>,
    mut meshes: ResMut<Assets<Mesh>>,
    finishes: Res<Finishes>,
    (loading, login): (Option<Res<Loading>>, Option<Res<Login>>),
    travel: Option<ResMut<crate::waypoints::Travel>>,
) {
    let (hero, visit, quests) = local.into_inner();
    let target = match visit.scene {
        Scene::Field(region) => Some(region),
        scene if scene.is_city() && loading.is_none() && login.is_none() => {
            nearby(scene, visit.position(hero), quests.north_open())
        }
        _ => None,
    };
    let visible = target.and_then(|region| {
        let scene = Scene::Field(region);
        cache.prepare(
            &mut cmd,
            &mut meshes,
            region,
            finishes.solid(scene),
            visit.scene == scene,
        )
    });
    cache.show(&mut cmd, visible);
    if let Some(mut travel) = travel
        && let Some(r) = travel.preparing()
    {
        let scene = Scene::Field(r);
        cache.prepare(&mut cmd, &mut meshes, r, finishes.solid(scene), false);
        if matches!(cache.fields[&r].stage, Stage::Ready) {
            travel.prepared = Some(scene);
        }
    }
    cache.prune(&mut cmd);
}

#[cfg(test)]
mod tests;
