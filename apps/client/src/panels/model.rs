//! Independent idle pose of the player's GLB. The outfit systems attach the
//! same armour, blade and particles to both rigs using the same local profile.
use super::{Page, Panels, paper::Library, spin::Spin};
use crate::{
    character::{LocalPlayer, School},
    court::geometry::Stonework,
    loading::Loading,
    progression::Progress,
    view::{AvatarKind, WorldCamera},
};
use bevy::{
    camera::{RenderTarget, ScalingMode, visibility::RenderLayers},
    core_pipeline::tonemapping::Tonemapping,
    light::cluster::ClusterConfig,
    prelude::*,
    render::render_resource::TextureFormat,
    world_serialization::WorldInstanceReady,
};

const STAGE: RenderLayers = RenderLayers::layer(1);
const START_ANGLE: f32 = -0.64;

#[derive(Component)]
struct DisplayModel;

#[derive(Component, PartialEq)]
struct SilkPreview(u16, u8, bool);
#[derive(Component)]
struct PreviewRig {
    handle: Handle<Gltf>,
    kind: AvatarKind,
}
#[derive(Component)]
pub(super) struct Viewport;
#[derive(Component)]
struct Idle(AnimationNodeIndex);
#[derive(Component)]
pub(crate) struct PreviewPart;

pub(super) fn install(app: &mut App) {
    app.add_systems(PostStartup, setup).add_systems(
        Update,
        (sync_preview_rig.in_set(crate::outfit::SyncRigs), display).chain(),
    );
}

pub(super) fn target() -> Image {
    Image::new_target_texture(768, 768, TextureFormat::Rgba8UnormSrgb, None)
}

fn setup(
    mut cmd: Commands,
    library: Res<Library>,
    assets: Res<AssetServer>,
    progress: Single<&Progress, With<LocalPlayer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    cmd.spawn((
        Viewport,
        Camera3d::default(),
        Camera {
            order: -1,
            is_active: false,
            // An opaque background retains the additive sword light when the
            // target is composited by an ordinary UI image.
            clear_color: Color::srgb_u8(13, 45, 53).into(),
            ..default()
        },
        RenderTarget::Image(library.model.clone().into()),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 1.,
            },
            ..OrthographicProjection::default_3d()
        }),
        ClusterConfig::Single,
        Tonemapping::Linear,
        STAGE,
    ));
    for (location, illuminance, color) in [
        (vec3(-4., 6., 6.), 5100., Color::srgb(1., 0.94, 0.85)),
        (vec3(4., 3., -4.), 3300., Color::srgb(0.55, 0.9, 1.)),
    ] {
        cmd.spawn((
            STAGE,
            DirectionalLight {
                illuminance,
                color,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(location).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
    let matte = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    cmd.spawn((
        STAGE,
        Mesh3d(meshes.add(backdrop())),
        MeshMaterial3d(matte.clone()),
        Transform::from_xyz(0., 0.95, -2.8),
    ));
    let root = cmd
        .spawn((DisplayModel, Visibility::Hidden, Transform::default()))
        .with_child((
            Plinth,
            STAGE,
            Mesh3d(meshes.add(plinth())),
            MeshMaterial3d(matte),
        ))
        .id();
    if progress.school == School::Embroiderer {
        return;
    }
    let kind = AvatarKind::for_school(progress.school);
    let model = kind.model();
    cmd.spawn((
        PreviewRig {
            handle: assets.load(model),
            kind,
        },
        ChildOf(root),
        Transform::default(),
        Visibility::Inherited,
        WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(model))),
    ))
    .observe(bind);
}

fn sync_preview_rig(
    mut cmd: Commands,
    assets: Res<AssetServer>,
    actor: Single<(&Progress, &crate::inventory::Bag), With<LocalPlayer>>,
    root: Single<Entity, With<DisplayModel>>,
    rigs: Query<(Entity, &PreviewRig)>,
    previews: Query<(Entity, &SilkPreview)>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
) {
    let (progress, bag) = *actor;
    let silk = progress.school == School::Embroiderer;
    let tassel = bag.unlocked.contains(&crate::inventory::Product::Tassel);
    let key = SilkPreview(progress.look(), progress.glow(), tassel);
    let mut found = false;
    for (entity, current) in &previews {
        if silk && *current == key && !found {
            found = true;
        } else {
            cmd.entity(entity).despawn();
        }
    }
    if silk {
        for (entity, _) in &rigs {
            cmd.entity(entity).despawn();
        }
        if !found {
            cmd.spawn((
                key,
                STAGE,
                ChildOf(*root),
                Mesh3d(meshes.add(crate::longbow::body(&default(), progress, tassel))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    cull_mode: None,
                    ..default()
                })),
            ));
        }
        return;
    }
    let desired = AvatarKind::for_school(progress.school);
    let mut matches = false;
    for (id, rig) in &rigs {
        if rig.kind == desired && !matches {
            matches = true;
        } else {
            cmd.entity(id).despawn();
        }
    }
    if !matches {
        let model = desired.model();
        cmd.spawn((
            PreviewRig {
                handle: assets.load(model),
                kind: desired,
            },
            ChildOf(*root),
            Transform::default(),
            Visibility::Inherited,
            WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(model))),
        ))
        .observe(bind);
    }
}

// A shallow pool of turquoise light behind the silhouette. Vertex colour
// keeps the backdrop opaque for additive blade particles.
fn backdrop() -> Mesh {
    let mut mesh = Plane3d::new(Vec3::Z, Vec2::splat(4.))
        .mesh()
        .subdivisions(23)
        .build();
    let colors: Vec<_> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .iter()
        .map(|&p| {
            let t = (Vec3::from_array(p).length() / 3.6).clamp(0., 1.);
            Color::srgb_u8(43, 103, 105)
                .to_linear()
                .mix(&Color::srgb_u8(5, 20, 32).to_linear(), t)
                .to_f32_array()
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

fn plinth() -> Mesh {
    let mut stone = Stonework::default();
    stone.taper(-Vec3::Y * 0.085, -Vec3::Y * 0.015, 0.93, 0.96, 32, 0x081c24);
    stone.taper(-Vec3::Y * 0.016, -Vec3::Y * 0.003, 0.96, 0.95, 32, 0x214952);
    stone.ring(Vec3::ZERO, 0.94, 0.016, 64, 0xc69e60);
    stone.ring(Vec3::ZERO, 0.84, 0.01, 64, 0x658580);
    stone.taper(-Vec3::Y * 0.003, Vec3::ZERO, 0.45, 0.46, 24, 0x102b34);
    stone.finish()
}

fn bind(
    event: On<WorldInstanceReady>,
    mut cmd: Commands,
    children: Query<&Children>,
    roots: Query<&PreviewRig>,
    (gltfs, mut graphs): (Res<Assets<Gltf>>, ResMut<Assets<AnimationGraph>>),
    players: Query<(), With<AnimationPlayer>>,
    names: Query<&Name>,
) {
    let Ok(rig) = roots.get(event.entity) else {
        return;
    };
    let Some(model) = gltfs.get(&rig.handle) else {
        return;
    };
    for part in children.iter_descendants(event.entity) {
        cmd.entity(part).insert((PreviewPart, STAGE));
        if let Ok(name) = names.get(part) {
            let label = name.as_str();
            match rig.kind {
                AvatarKind::Kestrel => crate::outfit::bind_preview(&mut cmd, part, label, &STAGE),
                AvatarKind::Raincaller => {
                    crate::outfit::bind_umbrella_preview(&mut cmd, part, label, &STAGE);
                    if label == "HandR_seal" {
                        cmd.entity(part).insert(Visibility::Hidden);
                    }
                }
                AvatarKind::Moonchaser => {
                    crate::outfit::bind_archer_preview(&mut cmd, part, label, &STAGE);
                    if label == "NockArrow" {
                        cmd.entity(part).insert(Visibility::Hidden);
                    }
                }
            }
        }
        if players.contains(part) {
            let (graph, clip) = AnimationGraph::from_clip(model.named_animations["Idle"].clone());
            cmd.entity(part)
                .insert((AnimationGraphHandle(graphs.add(graph)), Idle(clip)));
        }
    }
}

type PreviewCamera = (With<Viewport>, Without<WorldCamera>);
type PreviewModel = (With<DisplayModel>, Without<Viewport>);

fn display(
    (panels, spin): (Res<Panels>, Res<Spin>),
    boot: Option<Res<Loading>>,
    world: Single<&Camera, With<WorldCamera>>,
    progress: Single<&Progress, With<LocalPlayer>>,
    camera: Single<(&mut Camera, &mut Projection, &mut Transform), PreviewCamera>,
    model: Single<(&mut Transform, &mut Visibility), PreviewModel>,
    mut idle: Query<(&Idle, &mut AnimationPlayer)>,
) {
    let (mut cam, mut projection, mut eye) = camera.into_inner();
    let (mut root, mut visibility) = model.into_inner();
    let active = panels.page == Some(Page::Character) || (boot.is_some() && world.is_active);
    if cam.is_active != active {
        cam.is_active = active;
        *visibility = if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (Idle(clip), mut player) in &mut idle {
        if active != player.is_playing_animation(*clip) {
            if active {
                player.play(*clip).repeat();
            } else {
                player.stop_all();
            }
        }
    }
    if !active {
        return;
    }
    // Frame the entire resting weapon, including the longest level-200 tip.
    // Rotate about the hero's feet, with a small framing offset toward the weapon.
    let look = f32::from(progress.look()) / 40.;
    let rotation = Quat::from_rotation_y(START_ANGLE + spin.radians);
    root.set_if_neq(Transform::from_rotation(rotation));
    let (center, height) = match progress.school {
        School::Embroiderer => (rotation * Vec3::X * 0.1 + Vec3::Y * 1.05, 2.6),
        School::Umbrella => (
            rotation * Vec3::X * 0.08 + Vec3::Y * 1.12,
            2.72 + 0.14 * look,
        ),
        School::Archer => (
            rotation * Vec3::X * 0.12 + Vec3::Y * 1.06,
            2.76 + 0.12 * look,
        ),
        _ => (
            rotation * Vec3::X * (0.15 + look * 0.17) + Vec3::Y * (1.23 + 0.26 * look),
            2.94 + 0.62 * look,
        ),
    };
    let camera_pose =
        Transform::from_translation(center + vec3(0., 1.6, 10.)).looking_at(center, Vec3::Y);
    eye.set_if_neq(camera_pose);
    if let Projection::Orthographic(lens) = projection.as_ref()
        && lens.scale != height
        && let Projection::Orthographic(lens) = &mut *projection
    {
        lens.scale = height;
    }
}

#[derive(Component)]
struct Plinth;
