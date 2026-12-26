//! Fade only the scenery between the local hero and the exploration camera.
use super::{ORIGIN, Visit};
use crate::{
    character::LocalPlayer,
    loading::Loading,
    movement::Hero,
    scene::{Region, Scene},
    terrain::FieldTriangles,
};
use bevy::{
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
    prelude::*,
    render::render_resource::{
        AsBindGroup, ColorWrites, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
};

const STEPS: usize = 24;
const OPACITY: f32 = 0.36;

pub(super) fn install(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Depth>::default())
        .add_systems(PreStartup, prepare)
        .add_systems(PostStartup, prewarm.run_if(resource_exists::<Loading>))
        .add_systems(
            PostUpdate,
            (
                reveal.before(TransformSystems::Propagate),
                (|mut cmd: Commands, sample: Single<Entity, With<Warmup>>| {
                    cmd.entity(*sample).despawn();
                })
                .run_if(resource_removed::<Loading>),
            ),
        );
}

// A roof contains many overlapping tiles, beams and walls. Blending each
// one separately would make the building opaque again. Record only its nearest
// surface after the hero has rendered, immediately before the colour pass.
type Depth = ExtendedMaterial<StandardMaterial, DepthOnly>;

#[derive(Asset, Clone, TypePath, AsBindGroup, Debug)]
struct DepthOnly {}

impl MaterialExtension for DepthOnly {
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.depth_write_enabled = Some(true);
        }
        if let Some(fragment) = &mut descriptor.fragment {
            for target in fragment.targets.iter_mut().flatten() {
                target.write_mask = ColorWrites::empty();
            }
        }
        Ok(())
    }
}

type Palette = [Handle<StandardMaterial>; STEPS + 1];

#[derive(Resource)]
pub(crate) struct Finishes {
    town: Palette,
    field: Palette,
    depth: Handle<Depth>,
}

impl Finishes {
    fn palette(&self, scene: Scene) -> &Palette {
        match scene {
            Scene::Field(_) => &self.field,
            _ => &self.town,
        }
    }
    pub(crate) fn solid(&self, scene: Scene) -> &Handle<StandardMaterial> {
        &self.palette(scene)[0]
    }
}

fn prepare(
    mut cmd: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut depth: ResMut<Assets<Depth>>,
) {
    let mut palette = |roughness| {
        std::array::from_fn(|i| {
            let t = i as f32 / STEPS as f32;
            let alpha = 1. - (1. - OPACITY) * t;
            // Subdue bright lacquer so the hero's silhouette stays distinct.
            let light = 1. - 0.42 * t;
            materials.add(StandardMaterial {
                perceptual_roughness: roughness,
                reflectance: 0.15,
                base_color: Color::linear_rgba(light, light, light, alpha),
                alpha_mode: if i == 0 {
                    AlphaMode::Opaque
                } else {
                    AlphaMode::Blend
                },
                ..default()
            })
        })
    };
    cmd.insert_resource(Finishes {
        town: palette(0.93),
        field: palette(0.94),
        depth: depth.add(Depth {
            base: StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                // Fractional bias affects sorting but leaves hardware depth unchanged.
                depth_bias: -0.01,
                unlit: true,
                ..default()
            },
            extension: DepthOnly {},
        }),
    });
}

// Submit both pipelines while the loading screen still covers the world.
// A tiny copy below ground shares the vertex layout of GLBs and built scenery.
#[derive(Component)]
struct Warmup;

fn prewarm(
    mut cmd: Commands,
    hero: Single<&Hero, With<LocalPlayer>>,
    paint: Res<Finishes>,
    covers: Query<&Mesh3d, With<Cover>>,
) {
    let Some(mesh) = covers.iter().next() else {
        return;
    };
    cmd.spawn((
        Warmup,
        NotShadowCaster,
        mesh.clone(),
        MeshMaterial3d(paint.town[STEPS].clone()),
        Transform::from_translation(hero.feet(1.) - Vec3::Y).with_scale(Vec3::splat(0.001)),
        children![(mesh.clone(), MeshMaterial3d(paint.depth.clone()))],
    ));
}

#[derive(Component)]
pub(crate) struct Cover {
    scene: Scene,
    center: Vec3,
    half: Vec3,
    fade: f32,
    depth: Option<Entity>,
}

impl Cover {
    fn new(scene: Scene, center: Vec3, half: Vec3) -> Self {
        Self {
            scene,
            center,
            half,
            fade: 0.,
            depth: None,
        }
    }
    pub(super) fn town(pos: Vec3, half: Vec3) -> Self {
        Self::new(Scene::Town, ORIGIN + pos + Vec3::Y * half.y, half)
    }
    pub(super) fn in_city(mut self, scene: Scene) -> Self {
        self.scene = scene;
        self.center += scene.origin() - ORIGIN;
        self
    }
    pub(crate) fn field(region: Region, center: Vec3, half: Vec3) -> Self {
        Self::new(Scene::Field(region), region.origin() + center, half)
    }

    fn blocks(&self, feet: Vec3, slope: f32) -> bool {
        let d = self.center - feet;
        let near = (d.z - self.half.z).max(0.);
        d.x.abs() < self.half.x + 0.62
            && d.z + self.half.z > -0.1
            && near * slope < d.y + self.half.y + 0.25
    }
}

fn reveal(
    time: Res<Time>,
    local: Single<(&Hero, &Visit), With<LocalPlayer>>,
    mut previous: Local<Option<(Scene, bool, u64)>>,
    paint: Res<Finishes>,
    mut cmd: Commands,
    field_triangles: Query<&FieldTriangles>,
    mut covers: Query<(
        Entity,
        &mut Cover,
        &Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let (hero, visit) = local.into_inner();
    let camera = (visit.scene, visit.map, hero.placement);
    let cut = previous.replace(camera) != Some(camera);
    let feet = hero.display_feet(1.);
    let slope = visit.camera_mode().pitch().tan();
    for (entity, mut c, mesh, mut mat) in &mut covers {
        let blocked = !visit.map && c.scene == visit.scene && c.blocks(feet, slope);
        if !blocked && c.fade == 0. {
            continue;
        }
        let t = if cut {
            if blocked { 1. } else { 0. }
        } else if blocked {
            (c.fade + time.delta_secs() / 0.14).min(1.)
        } else {
            (c.fade - time.delta_secs() / 0.22).max(0.)
        };
        if t == c.fade {
            continue;
        }
        c.fade = t;
        let step = (t * t * (3. - 2. * t) * STEPS as f32).round() as usize;
        let target = &paint.palette(c.scene)[step];
        if mat.0 == *target {
            continue;
        }
        mat.0 = target.clone();
        if step == 0 {
            if let Some(depth) = c.depth.take() {
                cmd.entity(depth).despawn();
                cmd.entity(entity).remove::<NotShadowCaster>();
            }
        } else if c.depth.is_none() {
            // Release the occluder's shadow as well so it doesn't black out the hero.
            cmd.entity(entity).insert(NotShadowCaster);
            let mut depth = cmd.spawn((
                ChildOf(entity),
                mesh.clone(),
                MeshMaterial3d(paint.depth.clone()),
            ));
            if let Ok(count) = field_triangles.get(entity) {
                depth.insert(*count);
            }
            c.depth = Some(depth.id());
        }
    }
}

#[cfg(test)]
mod tests;
