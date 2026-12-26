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
    camera::primitives::MeshAabb,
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
        let mut mesh = geometry.finish();
        // Collision uses the independent lot plan. The render world can
        // take the vertex buffers instead of cloning them on extraction.
        mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
        // Supply bounds for culling even before the first extraction.
        mesh.final_aabb = mesh.get_aabb().map(Into::into);
        Self { mesh, cover }
    }
}

// Keep the original draw order and seeds. Only low props join the terrain
// batches. Each possible camera obstruction needs an independent material.
fn generate(region: Region) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut land = Stonework::default();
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
        let mut model = Stonework::default();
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
mod tests {
    use super::*;

    #[test]
    #[ignore = "Field mesh generation only, excludes ECS insertion, rendering and presentation"]
    fn field_generation_cost() {
        use std::{
            hash::{DefaultHasher, Hash, Hasher},
            hint::black_box,
            time::Instant,
        };
        for r in Region::ALL {
            // Warm immutable collision data as at startup. Fingerprint the
            // ordered mesh attributes outside the measured interval.
            let parts = generate(r);
            let mut hash = DefaultHasher::new();
            let mut vertices = 0;
            for part in &parts {
                vertices += part.mesh.count_vertices();
                part.cover.is_some().hash(&mut hash);
                for (_, values) in part.mesh.attributes() {
                    values.get_bytes().hash(&mut hash);
                }
            }
            eprintln!(
                "mesh {r:?} parts={} vertices={vertices} attributes={:016x}",
                parts.len(),
                hash.finish()
            );
        }
        for round in 1..=5 {
            for r in Region::ALL {
                let start = Instant::now();
                let mut parts = black_box(generate(black_box(r)));
                let us = start.elapsed().as_micros();
                // Mirror the two Bevy extraction paths. Exclude drop, asset
                // events, scheduling, GPU upload and drawing from both times.
                let start = Instant::now();
                let extracted: Vec<_> = parts
                    .iter_mut()
                    .map(|part| {
                        if part.mesh.asset_usage == RenderAssetUsages::RENDER_WORLD {
                            part.mesh.take_gpu_data().unwrap()
                        } else {
                            part.mesh.clone()
                        }
                    })
                    .collect();
                let extract_us = start.elapsed().as_micros();
                eprintln!("generate {round} {r:?} {us} {extract_us}");
                drop(black_box(extracted));
            }
        }
    }

    #[test]
    fn prefetch_starts_outside_the_interaction_radius_only_at_an_open_gate() {
        assert_eq!(nearby(Scene::Town, crate::town::SPAWN, true), None);
        assert_eq!(nearby(Scene::Town, Vec2::ZERO, true), None);
        for r in Region::ALL {
            let approach = r.gate() - r.gate().normalize() * 6.;
            assert_eq!(r.city().gate_at(approach), None);
            assert_eq!(nearby(r.city(), approach, true), Some(r));
            assert_eq!(
                nearby(r.city(), approach, false),
                (r != Region::Gorge).then_some(r)
            );
        }
    }

    #[test]
    fn revisiting_regions_keeps_only_three_render_trees_and_releases_old_meshes() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>();
        let mut cache = Cache::default();
        let mut previous = None;
        let matte = Handle::default();
        for (i, r) in Region::ALL
            .into_iter()
            .chain([Region::Chama, Region::Palace].into_iter().cycle().take(20))
            .enumerate()
        {
            let old = cache.fields.get(&r).map(|field| field.root);
            let next = app
                .world_mut()
                .resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
                    let mut cmd = world.commands();
                    let next = cache.prepare(&mut cmd, &mut meshes, r, &matte, true);
                    cache.show(&mut cmd, next);
                    cache.prune(&mut cmd);
                    next.unwrap()
                });
            app.world_mut().flush();
            app.update();
            app.update();
            let world = app.world_mut();
            if let Some(root) = old {
                assert_eq!(root, next);
            }
            if let Some(last) = previous {
                assert_eq!(world.get::<Visibility>(last), Some(&Visibility::Hidden));
            }
            previous = Some(next);
            assert_eq!(world.get::<Visibility>(next), Some(&Visibility::Inherited));
            assert_eq!(cache.fields.len(), 3.min(i + 1));
            let in_use = world.query::<&Mesh3d>().iter(world).count();
            assert!(in_use > 0);
            assert_eq!(
                in_use,
                world.resource::<Assets<Mesh>>().len(),
                "orphaned mesh after {r:?}"
            );
        }
    }

    #[test]
    fn approach_stages_hidden_meshes_and_fast_entry_reuses_every_part() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let world = app.world_mut();
        let mut cache = Cache::default();
        let mut meshes = Assets::<Mesh>::default();
        let r = Region::Chama;
        let matte = Handle::default();
        let prepare = |cache: &mut Cache, world: &mut World, meshes: &mut Assets<Mesh>, enter| {
            let visible = cache.prepare(&mut world.commands(), meshes, r, &matte, enter);
            cache.show(&mut world.commands(), visible);
            world.flush();
        };
        // Capture the generated set before polling it. Even a worker that
        // finishes immediately cannot publish a batch before this snapshot.
        let mut field = Field::new(&mut world.commands(), r, false);
        let root = field.root;
        let Stage::Generating(task) = &mut field.stage else {
            panic!("expected a pending worker")
        };
        let parts = block_on(task);
        let count = parts.len();
        let covers = parts.iter().filter(|p| p.cover.is_some()).count();
        assert!(covers > 0 && covers < count);
        let vertices: usize = parts.iter().map(|p| p.mesh.count_vertices()).sum();
        field.stage = Stage::Uploading(parts.into_iter());
        cache.fields.insert(r, field);
        prepare(&mut cache, world, &mut meshes, false);
        assert!((1..count).contains(&meshes.len()));
        assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Hidden));

        prepare(&mut cache, world, &mut meshes, true);
        assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Inherited));
        assert_eq!(
            world.get::<Transform>(root).unwrap().translation,
            r.origin()
        );
        assert_eq!(world.get::<Children>(root).unwrap().len(), count);
        assert_eq!(world.query::<&Cover>().iter(world).count(), covers);
        assert_eq!(
            meshes
                .iter()
                .map(|(_, m)| m.count_vertices())
                .sum::<usize>(),
            vertices
        );
        assert!(meshes.iter().all(|(_, m)| m.final_aabb.is_some()));
        for (_, mesh) in meshes.iter_mut() {
            assert_eq!(mesh.asset_usage, RenderAssetUsages::RENDER_WORLD);
            let extracted = mesh.take_gpu_data().unwrap();
            assert!(mesh.try_attributes().is_err());
            assert_eq!(mesh.get_aabb(), extracted.get_aabb());
        }
        cache.show(&mut world.commands(), None);
        world.flush();
        assert_eq!(world.get::<Visibility>(root), Some(&Visibility::Hidden));
        prepare(&mut cache, world, &mut meshes, true);
        assert_eq!(cache.visible, Some(root));
        assert_eq!(meshes.len(), count);
        assert_eq!(cache.fields.len(), 1);

        // A revisit can mix already-extracted terrain and CPU-readable
        // indexed models. Keep the same camera statistics for both.
        use bevy::{camera::visibility::VisibleEntities, ecs::system::RunSystemOnce};
        let cube = world.spawn(Mesh3d(meshes.add(Cuboid::default()))).id();
        let mut visible = VisibleEntities::default();
        for child in world.get::<Children>(root).unwrap().iter().chain([cube]) {
            visible.push(child, std::any::TypeId::of::<Mesh3d>());
        }
        world.insert_resource(meshes);
        let stats = world
            .run_system_once(move |stats: crate::profile::MeshStats| stats.count(&visible))
            .unwrap();
        assert_eq!(stats, (count + 1, vertices / 3 + 12));
    }
}
