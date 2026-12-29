use crate::{
    character::LocalPlayer,
    combat::Strike,
    movement::{FLIP_TICKS, HALF_HEIGHT, Hero, JUMP_SPEED},
    scene::Scene,
    town::Visit,
};
use avian3d::prelude::SpatialQuery;
use bevy::animation::AnimationTargetId;
use bevy::{
    asset::io::embedded::EmbeddedAssetRegistry,
    camera::{
        ScalingMode,
        primitives::{Frustum, Sphere as BoundingSphere},
    },
    core_pipeline::tonemapping::Tonemapping,
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    prelude::*,
    world_serialization::WorldInstanceReady,
};
use std::{f32::consts::FRAC_PI_2, path::Path};

pub(crate) const MODEL: &str = crate::character::School::Swordsman.definition().model;
pub(crate) const RAINCALLER_MODEL: &str = crate::character::School::Umbrella.definition().model;
pub(crate) const MOONCHASER_MODEL: &str = crate::character::School::Archer.definition().model;

const RAIN_CLIPS: [&str; 19] = [
    "Idle",
    "IdleBare",
    "Run",
    "RunBare",
    "Jump",
    "Jump",
    "Land",
    "Flip",
    "Recall",
    "Glide",
    "GlideCast",
    "Ink1",
    "Ink2",
    "Ink3",
    "Finger1",
    "Finger2",
    "Finger3",
    "Throw",
    "Slide",
];

const ARCHER_CLIPS: [&str; 17] = [
    "Idle",
    "Run",
    "Jump",
    "Jump",
    "Land",
    "Flip",
    "Recall",
    "Volley1",
    "Volley2",
    "Volley3",
    "PierceDraw",
    "PierceHold",
    "PierceRelease",
    "Retreat",
    "AirVolley",
    "AirPierce",
    "AirRetreat",
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum AvatarKind {
    Kestrel,
    Raincaller,
    Moonchaser,
}

impl AvatarKind {
    pub(crate) fn for_school(school: crate::character::School) -> Self {
        match school {
            crate::character::School::Umbrella => Self::Raincaller,
            crate::character::School::Archer => Self::Moonchaser,
            _ => Self::Kestrel,
        }
    }

    pub(crate) fn model(self) -> &'static str {
        match self {
            Self::Kestrel => MODEL,
            Self::Raincaller => RAINCALLER_MODEL,
            Self::Moonchaser => MOONCHASER_MODEL,
        }
    }
}

/// Gameplay and startup systems must ignore offscreen views and their lights.
#[derive(Component)]
#[cfg_attr(
    target_os = "macos",
    derive(Clone, bevy::render::extract_component::ExtractComponent)
)]
#[cfg_attr(target_os = "macos", extract_app(bevy::render::RenderApp))]
pub(crate) struct WorldCamera;

/// 近处始终更新。远处还要检查世界相机，避免宽屏或镜头跟随时漏掉可见对象。
pub(crate) struct RemoteView<'a> {
    feet: Vec3,
    frustum: Option<&'a Frustum>,
}

impl<'a> RemoteView<'a> {
    pub(crate) fn new(
        feet: Vec3,
        visit: &Visit,
        camera: &'a Query<&Frustum, With<WorldCamera>>,
    ) -> Self {
        Self {
            feet,
            frustum: if visit.map {
                None
            } else {
                camera.single().ok()
            },
        }
    }

    pub(crate) fn culled(&self, position: Vec3, keep_distance: f32) -> bool {
        position.distance_squared(self.feet) > keep_distance * keep_distance
            && self.frustum.is_some_and(|frustum| {
                // 为角色武器、箭尾及相邻两帧的镜头位移留出余量。
                let bounds = BoundingSphere {
                    center: position.into(),
                    radius: 3.,
                };
                !frustum.intersects_sphere(&bounds, true)
            })
    }
}

#[derive(Component)]
pub(crate) struct WorldSun;

/// The orthographic frame determines apparent distance. Only the practice
/// court uses a close-up, including when entered directly from the command line.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum CameraMode {
    Explore,
    Court,
    TownMap,
    FieldMap,
}

impl Visit {
    pub(crate) fn camera_mode(&self) -> CameraMode {
        match (self.scene, self.map) {
            (Scene::Court(_), _) => CameraMode::Court,
            (Scene::Trial(..), _) => CameraMode::Explore,
            (Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque, true) => {
                CameraMode::TownMap
            }
            (Scene::Field(_), true) => CameraMode::FieldMap,
            (_, false) => CameraMode::Explore,
        }
    }
}

impl CameraMode {
    pub(crate) fn pitch(self) -> f32 {
        match self {
            Self::Court => 39_f32.to_radians(),
            Self::Explore => crate::town::PITCH,
            Self::TownMap | Self::FieldMap => crate::town::OVERHEAD,
        }
    }
    pub(crate) fn scale(self) -> ScalingMode {
        let (min_width, min_height) = match self {
            Self::Court => (10., 10.3),
            Self::Explore => (15., 16.2),
            Self::TownMap => (188., 144.),
            Self::FieldMap => (245., 254.),
        };
        ScalingMode::AutoMin {
            min_width,
            min_height,
        }
    }
}

pub struct Presentation;
impl Plugin for Presentation {
    fn build(&self, app: &mut App) {
        let registry = app.world().resource::<EmbeddedAssetRegistry>();
        registry.insert_asset(
            "assets/kestrel.glb".into(),
            Path::new("swordman/kestrel.glb"),
            &include_bytes!("../../../assets/kestrel.glb")[..],
        );
        registry.insert_asset(
            "assets/raincaller.glb".into(),
            Path::new("swordman/raincaller.glb"),
            &include_bytes!("../../../assets/raincaller.glb")[..],
        );
        registry.insert_asset(
            "assets/moonchaser.glb".into(),
            Path::new("swordman/moonchaser.glb"),
            &include_bytes!("../../../assets/moonchaser.glb")[..],
        );
        app.init_resource::<SharedGraph>()
            .insert_resource(GlobalAmbientLight {
                brightness: 670.,
                color: Color::srgb(0.86, 0.92, 1.),
                ..default()
            })
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    sync_avatar.in_set(crate::outfit::SyncRigs),
                    pose,
                    toggle_umbrella_hand,
                    sync_archer_parts,
                    follow,
                    markers,
                )
                    .chain(),
            );
    }
}

#[derive(Component)]
pub(crate) struct Kestrel {
    kind: AvatarKind,
}

#[derive(Component)]
pub(crate) struct AvatarScene {
    owner: Entity,
    handle: Handle<Gltf>,
    kind: AvatarKind,
}

#[derive(Component)]
pub(crate) struct Rig {
    owner: Entity,
    kind: AvatarKind,
    layers: [Layer; 2],
}

#[derive(Component)]
struct UmbrellaHeld {
    owner: Entity,
}

#[derive(Component)]
struct UmbrellaSeal {
    owner: Entity,
}

#[derive(Component)]
struct ArcherArrow {
    owner: Entity,
}

#[derive(Component)]
struct ArcherPitch {
    owner: Entity,
    angle: f32,
}

#[derive(Resource, Default)]
struct SharedGraph {
    kestrel: Option<(Handle<AnimationGraph>, [Layer; 2])>,
    raincaller: Option<(Handle<AnimationGraph>, [Layer; 2])>,
    moonchaser: Option<(Handle<AnimationGraph>, [Layer; 2])>,
}
#[derive(Clone)]
struct Layer {
    clips: std::sync::Arc<[AnimationNodeIndex]>,
    weights: Vec<f32>,
    current: usize,
}

#[derive(Component)]
enum Marker {
    Foot,
    Landing,
    AirStep,
}

fn spawn_avatar_scene(cmd: &mut Commands, assets: &AssetServer, owner: Entity, kind: AvatarKind) {
    let model = kind.model();
    cmd.spawn((
        AvatarScene {
            owner,
            handle: assets.load(model),
            kind,
        },
        ChildOf(owner),
        Transform::default(),
        Visibility::Inherited,
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(model))),
    ))
    .observe(bind);
}

pub(crate) fn remote(
    cmd: &mut Commands,
    assets: &AssetServer,
    other: crate::multiplayer::Other,
) -> Entity {
    let kind = AvatarKind::for_school(other.progress.school);
    let root = cmd
        .spawn((
            Kestrel { kind },
            Transform::from_translation(other.hero.display_feet(1.)),
            other,
        ))
        .id();
    spawn_avatar_scene(cmd, assets, root, kind);
    root
}

fn setup(
    mut cmd: Commands,
    assets: Res<AssetServer>,
    progress: Single<&crate::progression::Progress, With<LocalPlayer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    cmd.spawn((
        WorldCamera,
        Camera3d::default(),
        if cfg!(target_os = "macos") {
            bevy::light::cluster::ClusterConfig::Single
        } else {
            default()
        },
        bevy::anti_alias::fxaa::Fxaa {
            enabled: false,
            ..default()
        },
        bevy::light::ShadowFilteringMethod::default(),
        Tonemapping::Linear,
        Projection::from(OrthographicProjection {
            scaling_mode: CameraMode::Court.scale(),
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_rotation(Quat::from_rotation_x(-CameraMode::Court.pitch())),
    ));
    cmd.spawn((
        WorldSun,
        DirectionalLight {
            illuminance: 5300.,
            shadow_maps_enabled: true,
            color: Color::srgb(1., 0.946, 0.878),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 8.,
            maximum_distance: 43.,
            ..default()
        }
        .build(),
        Transform::from_xyz(-5., 9., 4.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let kind = AvatarKind::for_school(progress.school);
    let root = cmd.spawn((Kestrel { kind }, Transform::default())).id();
    spawn_avatar_scene(&mut cmd, &assets, root, kind);

    for (kind, mesh, color) in [
        (
            Marker::Foot,
            Mesh::from(Circle::new(0.405)),
            Color::srgba_u8(13, 30, 49, 113),
        ),
        (
            Marker::Landing,
            Mesh::from(Annulus::new(0.38, 0.425)),
            Color::srgb_u8(138, 255, 242),
        ),
        (
            Marker::AirStep,
            Mesh::from(Annulus::new(0.43, 0.47)),
            Color::srgb_u8(255, 230, 148),
        ),
    ] {
        cmd.spawn((
            kind,
            Mesh3d(meshes.add(mesh)),
            NotShadowCaster,
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })),
            Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        ));
    }
}

fn sync_avatar(
    mut cmd: Commands,
    progress: Single<&crate::progression::Progress, With<LocalPlayer>>,
    assets: Res<AssetServer>,
    children: Query<&Children>,
    scenes: Query<(), With<AvatarScene>>,
    mut roots: Query<(Entity, &mut Kestrel, Option<&crate::multiplayer::Other>)>,
) {
    for (entity, mut root, other) in &mut roots {
        let school = other.map_or(progress.school, |o| o.progress.school);
        let desired = AvatarKind::for_school(school);
        if root.kind == desired {
            continue;
        }
        if let Ok(list) = children.get(entity) {
            for child in list.iter() {
                if scenes.contains(child) {
                    cmd.entity(child).despawn();
                }
            }
        }
        root.kind = desired;
        spawn_avatar_scene(&mut cmd, &assets, entity, desired);
    }
}

type BindTargets<'w, 's> = (
    Query<'w, 's, (), With<AnimationPlayer>>,
    Query<'w, 's, (&'static Name, Option<&'static AnimationTargetId>)>,
);

fn bind(
    event: On<WorldInstanceReady>,
    mut cmd: Commands,
    children: Query<&Children>,
    (scenes, others): (
        Query<&AvatarScene>,
        Query<(), With<crate::multiplayer::Other>>,
    ),
    (gltfs, mut graphs, mut cache): (
        Res<Assets<Gltf>>,
        ResMut<Assets<AnimationGraph>>,
        ResMut<SharedGraph>,
    ),
    (players, joints): BindTargets,
) {
    let Ok(scene) = scenes.get(event.entity) else {
        return;
    };
    let Some(model) = gltfs.get(&scene.handle) else {
        return;
    };
    let is_remote = others.contains(scene.owner);
    let slot = match scene.kind {
        AvatarKind::Kestrel => &mut cache.kestrel,
        AvatarKind::Raincaller => &mut cache.raincaller,
        AvatarKind::Moonchaser => &mut cache.moonchaser,
    };
    let need_graph = slot.is_none();
    let mut graph = AnimationGraph::new();
    let grip_name = match scene.kind {
        AvatarKind::Kestrel => crate::character::School::Swordsman.definition().mount.grip,
        AvatarKind::Raincaller => crate::character::School::Umbrella.definition().mount.grip,
        AvatarKind::Moonchaser => crate::character::School::Archer.definition().mount.grip,
    };
    for id in children.iter_descendants(event.entity) {
        let Ok((name, joint)) = joints.get(id) else {
            continue;
        };
        let label = name.as_str();
        match scene.kind {
            AvatarKind::Kestrel => crate::outfit::bind(&mut cmd, id, label),
            AvatarKind::Raincaller => {
                crate::outfit::bind_umbrella(&mut cmd, id, label);
                if matches!(label, "Umbrella" | "HandR_grip") {
                    cmd.entity(id).insert(UmbrellaHeld { owner: scene.owner });
                } else if label == "HandR_seal" {
                    cmd.entity(id)
                        .insert((UmbrellaSeal { owner: scene.owner }, Visibility::Hidden));
                }
            }
            AvatarKind::Moonchaser => {
                crate::outfit::bind_archer(&mut cmd, id, label);
                if label == "NockArrow" {
                    cmd.entity(id)
                        .insert((ArcherArrow { owner: scene.owner }, Visibility::Hidden));
                } else if label == "PitchRoot" {
                    cmd.entity(id).insert(ArcherPitch {
                        owner: scene.owner,
                        angle: 0.,
                    });
                }
            }
        }
        if !is_remote && label == grip_name {
            cmd.entity(id).insert(crate::feedback::Grip);
        }
        if need_graph && let Some(joint) = joint {
            let legs = ["Thigh", "Shin", "Foot"]
                .iter()
                .any(|p| label.starts_with(p));
            graph.add_target_to_mask_group(*joint, if legs { 0 } else { 1 });
        }
    }
    // Run the legs independently while the arms swing. The two jump samples
    // let the second takeoff blend from any point of the first jump.
    let (handle, layers) = slot
        .get_or_insert_with(|| {
            let clip_names: Vec<&str> = match scene.kind {
                AvatarKind::Kestrel => ["Idle", "Run", "Jump", "Jump", "Land"]
                    .into_iter()
                    .chain(Strike::ALL.map(|k| k.data().clip))
                    .chain(["Flip"])
                    .collect(),
                AvatarKind::Raincaller => RAIN_CLIPS.into_iter().collect(),
                AvatarKind::Moonchaser => ARCHER_CLIPS.into_iter().collect(),
            };
            let layers = [1, 2].map(|mask| {
                let clips: Vec<_> = clip_names
                    .iter()
                    .map(|name| {
                        graph.add_clip_with_mask(
                            model.named_animations[*name].clone(),
                            mask,
                            1.,
                            graph.root,
                        )
                    })
                    .collect();
                let mut weights = vec![0.; clips.len()];
                weights[0] = 1.;
                Layer {
                    clips: clips.into(),
                    weights,
                    current: 0,
                }
            });
            (graphs.add(graph), layers)
        })
        .clone();
    let player = children
        .iter_descendants(event.entity)
        .find(|&id| players.contains(id))
        .expect("character animation root");
    cmd.entity(player).insert((
        AnimationGraphHandle(handle),
        Rig {
            layers,
            kind: scene.kind,
            owner: scene.owner,
        },
    ));
}

fn toggle_umbrella_hand(
    hero: Single<&Hero, With<LocalPlayer>>,
    models: Query<Option<&crate::multiplayer::Other>, With<Kestrel>>,
    mut held: Query<(&UmbrellaHeld, &mut Visibility), Without<UmbrellaSeal>>,
    mut seal: Query<(&UmbrellaSeal, &mut Visibility), Without<UmbrellaHeld>>,
) {
    let is_away = |owner| {
        let Ok(remote) = models.get(owner) else {
            return false;
        };
        let h = remote.map_or(*hero, |o| &o.hero);
        h.display_rain().is_some_and(|r| r.flight.is_some())
    };
    for (item, mut vis) in &mut held {
        vis.set_if_neq(if is_away(item.owner) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    for (item, mut vis) in &mut seal {
        vis.set_if_neq(if is_away(item.owner) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn sync_archer_parts(
    time: Res<Time>,
    hero: Single<&Hero, With<LocalPlayer>>,
    models: Query<Option<&crate::multiplayer::Other>, With<Kestrel>>,
    mut arrows: Query<(&ArcherArrow, &mut Visibility)>,
    mut pitches: Query<(&mut ArcherPitch, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let bow_of = |owner| {
        let Ok(remote) = models.get(owner) else {
            return None;
        };
        remote.map_or(*hero, |o| &o.hero).display_bow()
    };
    for (item, mut vis) in &mut arrows {
        let show = bow_of(item.owner)
            .and_then(|b| b.draw)
            .is_some_and(|d| !d.fired);
        vis.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let blend = 1. - (-dt * 18.).exp();
    for (mut pitch, mut tr) in &mut pitches {
        let target = bow_of(pitch.owner)
            .filter(|b| b.draw.is_some())
            .map_or(0., |b| b.direction.y.clamp(-0.72, 0.72).asin() * 0.65);
        pitch.angle += (target - pitch.angle) * blend;
        if pitch.angle.abs() < 1e-4 && target == 0. {
            pitch.angle = 0.;
        }
        let rot = Quat::from_rotation_z(pitch.angle);
        if tr.rotation != rot {
            tr.rotation = rot;
        }
    }
}

fn pose_moonchaser(
    hero: &Hero,
    time: &Time,
    alpha: f32,
    flip: Option<f32>,
    rig: &mut Rig,
    player: &mut AnimationPlayer,
) {
    let bow = hero.display_bow();
    let draw = bow.and_then(|b| b.draw);
    let tick = hero.display_tick();
    let (base_clip, base_frame) = if hero.recall.ticks > 0 {
        (6, ((hero.recall.ticks - 1) as f32) % 48.)
    } else if let Some(frame) = flip {
        (5, frame.clamp(0., 24.))
    } else if !hero.grounded {
        let index = if hero.jumps() <= 1 { 3 } else { 2 };
        (
            index,
            ((JUMP_SPEED - hero.vertical_speed()) * 2.).clamp(0., 36.),
        )
    } else if hero.landing > 0 {
        (4, (7 - hero.landing) as f32)
    } else if hero.running() {
        (1, (hero.stride_at(alpha) * 60. / 5.) % 28.)
    } else {
        (0, (time.elapsed_secs() * 60.) % 144.)
    };
    let action_pose = draw.map(|d| {
        let age = d.age(tick);
        let dur = f32::from(d.duration).max(1.);
        match d.kind.slot() {
            0 => {
                if !hero.grounded {
                    (14, (age * 20. / dur).clamp(0., 20.), true)
                } else {
                    let seg = (d.segment as usize).min(2);
                    (7 + seg, (age * 20. / dur).clamp(0., 20.), !hero.running())
                }
            }
            1 => {
                if d.fired {
                    let rel = bow
                        .map_or(0., |b| (tick - b.last_shot as f64).max(0.) as f32)
                        .clamp(0., 14.);
                    (12, rel, hero.grounded && !hero.running())
                } else if d.full {
                    (
                        11,
                        (time.elapsed_secs() * 60.) % 24.,
                        hero.grounded && !hero.running(),
                    )
                } else {
                    let full = f32::from(d.full_at()).max(1.);
                    if !hero.grounded {
                        (15, (age * 36. / full).clamp(0., 36.), true)
                    } else {
                        (10, (age * 36. / full).clamp(0., 36.), !hero.running())
                    }
                }
            }
            _ => {
                let clip = if hero.grounded { 13 } else { 16 };
                (clip, (age * 24. / dur).clamp(0., 24.), true)
            }
        }
    });
    for (idx, layer) in rig.layers.iter_mut().enumerate() {
        let (clip, frame) = match action_pose {
            Some((c, f, full_body)) if idx == 0 || full_body => (c, f),
            _ => (base_clip, base_frame),
        };
        let blend = if hero.combat.stop > 0 {
            1.
        } else {
            1. - (-time.delta_secs() * if clip >= 4 { 65. } else { 26. }).exp()
        };
        apply_layer(layer, player, clip, frame, blend);
    }
}

fn pose_raincaller(
    hero: &Hero,
    time: &Time,
    alpha: f32,
    flip: Option<f32>,
    rig: &mut Rig,
    player: &mut AnimationPlayer,
) {
    let rain = hero.display_rain();
    let away = rain.is_some_and(|r| r.flight.is_some());
    let glide = rain.is_some_and(|r| r.glide);
    let act = rain.and_then(|r| r.action);
    let (base_clip, base_frame) = if hero.recall.ticks > 0 {
        (8, ((hero.recall.ticks - 1) as f32) % 48.)
    } else if let Some(frame) = flip {
        (7, frame.clamp(0., 24.))
    } else if glide {
        (9, (time.elapsed_secs() * 60.) % 48.)
    } else if !hero.grounded {
        let index = if hero.jumps() <= 1 { 5 } else { 4 };
        (
            index,
            ((JUMP_SPEED - hero.vertical_speed()) * 2.).clamp(0., 36.),
        )
    } else if hero.landing > 0 {
        (6, (7 - hero.landing) as f32)
    } else if hero.running() {
        (
            if away { 3 } else { 2 },
            (hero.stride_at(alpha) * 60. / 5.) % 28.,
        )
    } else {
        (if away { 1 } else { 0 }, (time.elapsed_secs() * 60.) % 144.)
    };
    let action_pose = act.map(|a| {
        let norm = (a.age / f32::from(a.duration).max(1.)).clamp(0., 1.);
        match a.slot {
            2 => (18, norm * 22., true),
            1 => (17, norm * 24., hero.grounded && !hero.running()),
            _ if glide => (10, norm * 18., false),
            _ => {
                let idx = a.index.min(2) as usize;
                let base = if away { 14 } else { 11 };
                let len = [13., 14., 18.][idx];
                (base + idx, norm * len, hero.grounded && !hero.running())
            }
        }
    });
    for (idx, layer) in rig.layers.iter_mut().enumerate() {
        let (clip, frame) = match action_pose {
            Some((c, f, full_body)) if idx == 0 || full_body => (c, f),
            _ => (base_clip, base_frame),
        };
        let blend = if hero.combat.stop > 0 {
            1.
        } else {
            1. - (-time.delta_secs() * if clip >= 6 { 65. } else { 26. }).exp()
        };
        apply_layer(layer, player, clip, frame, blend);
    }
}

fn apply_layer(
    layer: &mut Layer,
    player: &mut AnimationPlayer,
    clip: usize,
    frame: f32,
    blend: f32,
) {
    let previous = std::mem::replace(&mut layer.current, clip);
    let Layer { clips, weights, .. } = layer;
    for (i, (&node, weight)) in clips.iter().zip(weights.iter_mut()).enumerate() {
        // Inactive clips have already been stopped. Keep the exact
        // residual weight for the next transition but avoid redundant
        // AnimationPlayer hash table removals.
        if i != clip && i != previous && *weight == 0. {
            continue;
        }
        let was_active = i == previous || *weight > 0.001;
        *weight *= 1. - blend;
        if i == clip {
            *weight += blend;
            player
                .play(node)
                .pause()
                .set_seek_time(frame / 60.)
                .set_weight(*weight);
        } else if *weight > 0.001 {
            player.play(node).pause().set_weight(*weight);
        } else if was_active {
            player.stop(node);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn pose(
    progress: Single<&crate::progression::Progress, With<LocalPlayer>>,
    hero: Single<&Hero, With<LocalPlayer>>,
    visit: Single<&Visit, With<LocalPlayer>>,
    camera: Query<&Frustum, With<WorldCamera>>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut models: Query<(&mut Transform, Option<&crate::multiplayer::Other>), With<Kestrel>>,
    mut rigs: Query<(&mut Rig, &mut AnimationPlayer)>,
) {
    let view = RemoteView::new(
        hero.display_feet(fixed.overstep_fraction()),
        &visit,
        &camera,
    );
    for (mut rig, mut player) in &mut rigs {
        let Ok((mut model, remote)) = models.get_mut(rig.owner) else {
            continue;
        };
        let (hero, progress) = remote.map_or((*hero, *progress), |o| (&o.hero, &o.progress));
        let alpha = if hero.combat.stop > 0 {
            1.
        } else {
            fixed.overstep_fraction()
        };
        let mut next = *model;
        next.translation = hero.display_feet(alpha);
        let facing = hero.display_yaw();
        // A slight side-on guard keeps the blade visible when running along the view axis.
        let guard_angle = if progress.school != crate::character::School::Swordsman {
            0.
        } else {
            0.36 * facing.sin().powi(6)
        };
        let flip = hero.flip_at(alpha);
        let attack = hero.visible_swing();
        let dir = hero.combat.face;
        let yaw = if let Some(a) = hero.combat.silk.as_ref().and_then(|s| s.action) {
            (-a.dir.y).atan2(a.dir.x)
        } else if let Some(a) = hero.display_rain().and_then(|r| r.action) {
            (-a.dir.y).atan2(a.dir.x)
        } else if let Some(b) = hero.display_bow()
            && b.draw.is_some()
            && b.direction.xz().length_squared() > 1e-4
        {
            let xz = b.direction.xz();
            (-xz.y).atan2(xz.x)
        } else if attack.is_some() {
            (-dir.y).atan2(dir.x)
        } else {
            facing - guard_angle
        };
        next.rotation = Quat::from_rotation_y(yaw);
        if hero.combat.life == 0 {
            next.rotation *= Quat::from_rotation_z(-1.32);
        } else if let Some(frame) = flip {
            // Rotate the entire rig (including both hands and the equipped weapon)
            // about the capsule centre. Local +X is forward, +Y is up.
            let t = frame / f32::from(FLIP_TICKS);
            let turn = -std::f32::consts::TAU * t * t * (3. - 2. * t);
            let guard = guard_angle * (2. * t - 1.).powi(6);
            let rotation = Quat::from_rotation_y(hero.yaw - guard) * Quat::from_rotation_z(turn);
            let pivot = Vec3::Y * HALF_HEIGHT;
            next.rotation = rotation;
            next.translation += pivot - rotation * pivot;
        }

        model.set_if_neq(next);
        if progress.school == crate::character::School::Embroiderer {
            for layer in &mut rig.layers {
                for (&node, weight) in layer.clips.iter().zip(layer.weights.iter_mut()) {
                    if *weight != 0. {
                        player.stop(node);
                        *weight = 0.;
                    }
                }
            }
            continue;
        }
        if remote.is_some() && view.culled(next.translation, 24.) {
            continue;
        }
        if rig.kind == AvatarKind::Raincaller {
            pose_raincaller(hero, &time, alpha, flip, &mut rig, &mut player);
            continue;
        }
        if rig.kind == AvatarKind::Moonchaser {
            pose_moonchaser(hero, &time, alpha, flip, &mut rig, &mut player);
            continue;
        }
        let (clip, frame) = if hero.recall.ticks > 0 {
            // Retain the two-handed guard from the rising sword's preparation.
            // Ease into the pose, breathe, then raise the head on the final beat.
            let t = (hero.recall.ticks - 1) as f32;
            (
                5 + Strike::Heavy as usize,
                (t / 36.).clamp(0., 1.)
                    * (3.35 + 0.33 * (t / 20.).sin() + 1.4 * ((t - 252.) / 48.).max(0.)),
            )
        } else if let Some(frame) = flip {
            (5 + Strike::ALL.len(), frame)
        } else if !hero.grounded {
            let index = if hero.jumps() <= 1 { 3 } else { 2 };
            (
                index,
                ((JUMP_SPEED - hero.vertical_speed()) * 2.).clamp(0., 36.),
            )
        } else if hero.landing > 0 {
            (4, (7 - hero.landing) as f32)
        } else if hero.running() {
            (1, (hero.stride_at(alpha) * 60. / 5.) % 28.)
        } else {
            (0, (time.elapsed_secs() * 60.) % 144.)
        };
        for (idx, layer) in rig.layers.iter_mut().enumerate() {
            let (clip, frame) = match attack {
                Some(a)
                    if idx == 0
                        || a.kind.aerial()
                        || a.diving()
                        || hero.combat.lifted()
                        || (hero.grounded
                            && (!hero.running() || a.kind == Strike::Plunge && a.t <= 18)) =>
                {
                    if idx == 1 && a.kind == Strike::Rising && !a.has_hit() && a.t > 7 {
                        (0, 0.)
                    } else {
                        let pose = if a.kind == Strike::Plunge && (14..=20).contains(&a.frame()) {
                            let contact = 14. + progress.look() as f32 * 0.5;
                            contact + (34. - contact) * a.frame().saturating_sub(17) as f32 / 3.
                        } else {
                            a.animation_frame()
                        };
                        (5 + a.kind as usize, pose)
                    }
                }
                _ => (clip, frame),
            };
            let blend = if hero.combat.stop > 0 {
                1.
            } else {
                1. - (-time.delta_secs() * if clip >= 4 { 65. } else { 26. }).exp()
            };
            apply_layer(layer, &mut player, clip, frame, blend);
        }
    }
}

pub(crate) fn follow(
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut camera: Single<&mut Transform, With<WorldCamera>>,
    mut placement: Local<Option<u64>>,
) {
    let (hero, visit) = player.into_inner();
    let pitch = visit.camera_mode().pitch();
    camera.rotation = Quat::from_rotation_x(-pitch);
    let offset = vec3(0., pitch.sin(), pitch.cos());
    if visit.map {
        camera.translation = (if let Scene::Field(r) = visit.scene {
            r.origin() + vec3(0., 0., 120.)
        } else {
            visit.scene.origin() + vec3(4., 0., 3.)
        }) + offset * 180.;
        *placement = None;
        return;
    }
    let feet = hero.display_feet(fixed.overstep_fraction());
    let mut focus = feet;
    if visit.in_town() {
        // Ease north a little so the three storeys fit above the approaching hero.
        let distance = (feet - visit.scene.origin()).xz().distance(vec2(0., -55.));
        let t = ((20. - distance) / 15.).clamp(0., 1.);
        focus.z -= 5.4 * t * t * (3. - 2. * t);
    }
    let step_speed = (hero.feet(1.) - hero.feet(0.)).xz() / fixed.delta_secs().max(1e-4);
    let motion = if step_speed.length_squared() > hero.velocity.xz().length_squared() {
        step_speed
    } else {
        hero.velocity.xz()
    };
    let ahead = motion.clamp_length_max(crate::movement::SPEED * 1.45) * 0.22;
    focus.x += ahead.x;
    focus.z += ahead.y;
    // Track terrain height, but only partly track the arc to keep the landing in view.
    focus.y = 1.34 + hero.support_y.lerp(feet.y, 0.2);
    let target = focus + offset * 25.;
    if *placement != Some(hero.placement) {
        camera.translation = target;
        *placement = Some(hero.placement);
    } else {
        let dt = time.delta_secs();
        let next = camera.translation.lerp(target, 1. - (-12. * dt).exp());
        camera.translation =
            next.with_y(camera.translation.y.lerp(target.y, 1. - (-9. * dt).exp()));
    }
}

fn markers(
    hero: Single<&Hero, With<LocalPlayer>>,
    fixed: Res<Time<Fixed>>,
    query: SpatialQuery,
    mut marks: Query<(
        &Marker,
        &mut Transform,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cached_floor: Local<Option<(Vec2, u64, f32)>>,
) {
    let feet = hero.display_feet(fixed.overstep_fraction());
    let key = (feet.xz(), hero.placement);
    let floor = match *cached_floor {
        Some((xz, placement, y)) if xz == key.0 && placement == key.1 => y,
        _ => {
            let origin = feet + Vec3::Y * 0.12;
            let y = query
                .cast_ray(origin, Dir3::NEG_Y, 12., false, &default())
                .map(|hit| origin.y - hit.distance)
                .unwrap_or(0.);
            *cached_floor = Some((key.0, key.1, y));
            y
        }
    };
    for (kind, mut transform, mut visibility, material) in &mut marks {
        let mut next_tr = *transform;
        next_tr.translation = feet.with_y(floor + 0.032);
        let mut next_vis = Visibility::Visible;
        match kind {
            Marker::Foot => {}
            Marker::Landing => {
                next_tr.translation.y += 0.004;
                if hero.grounded {
                    next_vis = Visibility::Hidden;
                }
            }
            Marker::AirStep => {
                if let Some((pos, age)) = hero.air_step_origin {
                    let phase = age as f32 / 16.;
                    next_tr.translation = pos + Vec3::Y * 0.05;
                    next_tr.scale = Vec3::splat(0.75 + phase * 1.2);
                    let alpha = 1. - phase;
                    if materials
                        .get(&material.0)
                        .is_some_and(|m| m.base_color.alpha() != alpha)
                    {
                        materials
                            .get_mut(&material.0)
                            .unwrap()
                            .base_color
                            .set_alpha(alpha);
                    }
                } else {
                    next_vis = Visibility::Hidden;
                }
            }
        }
        transform.set_if_neq(next_tr);
        visibility.set_if_neq(next_vis);
    }
}

// Count animated character roots inside the viewport. This does not test occlusion.
pub(crate) fn measure_online(
    mut net: ResMut<crate::multiplayer::Network>,
    time: Res<Time<Real>>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    models: Query<&GlobalTransform, With<Kestrel>>,
    rigs: Query<&Rig>,
    mut samples: Local<Vec<(f64, usize)>>,
    mut elapsed: Local<f64>,
) {
    let (cam, transform) = *camera;
    let Some(size) = cam.logical_viewport_size() else {
        return;
    };
    let visible = rigs
        .iter()
        .filter_map(|rig| models.get(rig.owner).ok())
        .filter(|model| {
            cam.world_to_viewport(transform, model.translation() + Vec3::Y)
                .is_ok_and(|p| Rect::from_corners(Vec2::ZERO, size).contains(p))
        })
        .count();
    let dt = time.delta_secs_f64();
    samples.push((dt * 1000., visible));
    *elapsed += dt;
    if *elapsed >= 5. {
        samples.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let n = samples.len();
        let percentile = |p: usize| samples[(n * p).div_ceil(100) - 1].0;
        eprintln!(
            "online viewport={size} min_visible={} fps={:.2} frame_ms p50={:.2} p95={:.2} p99={:.2}",
            samples.iter().map(|s| s.1).min().unwrap(),
            n as f64 / *elapsed,
            percentile(50),
            percentile(95),
            percentile(99)
        );
        net.report_motion();
        samples.clear();
        *elapsed = 0.;
    }
}

#[cfg(test)]
mod tests;
