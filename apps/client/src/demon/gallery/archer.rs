//! 独立检查图。列为八向，上三行为强化 0/50/100（真实 moonchaser.glb + 挂点换装与弓光），末两行为勾镰匪和绿洲吹箭客。
//! 使用实机俯角和统一取景大小，便于对比待机与满拉姿态在不同角度下的武器轮廓。
use super::*;
use crate::{
    character::School,
    outfit::{ArcherSlot, archer, archer_light},
    progression::Progress,
    view::{CameraMode, MOONCHASER_MODEL},
};
use bevy::{
    asset::io::embedded::EmbeddedAssetRegistry, camera::ScalingMode,
    core_pipeline::tonemapping::Tonemapping, light::NotShadowCaster,
    world_serialization::WorldInstanceReady,
};
use std::path::Path;

#[derive(Component)]
struct GallerySpec {
    look: u16,
    glow: u8,
    draw: bool,
    model: Handle<Gltf>,
}

#[derive(Resource, Default)]
struct ReadyCount(usize);

pub(crate) fn review() {
    std::fs::create_dir_all("target/archer").expect("preview directory");
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: (1280, 800).into(),
            ..default()
        }),
        ..default()
    }));
    app.world()
        .resource::<EmbeddedAssetRegistry>()
        .insert_asset(
            "assets/moonchaser.glb".into(),
            Path::new("swordman/moonchaser.glb"),
            &include_bytes!("../../../../../assets/moonchaser.glb")[..],
        );
    app.init_resource::<ReadyCount>()
        .insert_resource(ClearColor(Color::srgb(0.33, 0.39, 0.42)))
        .insert_resource(GlobalAmbientLight {
            brightness: 670.,
            color: Color::srgb(0.86, 0.92, 1.),
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(Update, sheet)
        .run();
}

fn setup(mut cmd: Commands) {
    cmd.spawn((
        Camera3d::default(),
        Tonemapping::Linear,
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 28.8,
                min_height: 18.,
            },
            ..OrthographicProjection::default_3d()
        }),
    ));
    cmd.spawn((
        DirectionalLight {
            illuminance: 5300.,
            color: Color::srgb(1., 0.946, 0.878),
            ..default()
        },
        Transform::from_xyz(-5., 9., 4.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

type GalleryAssets<'w> = (
    Res<'w, Assets<Gltf>>,
    ResMut<'w, Assets<AnimationGraph>>,
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<StandardMaterial>>,
);

#[allow(clippy::too_many_arguments)]
fn bind_gallery(
    event: On<WorldInstanceReady>,
    mut cmd: Commands,
    mut ready: ResMut<ReadyCount>,
    specs: Query<&GallerySpec>,
    children: Query<&Children>,
    names: Query<&Name>,
    players: Query<(), With<AnimationPlayer>>,
    (gltfs, mut graphs, mut meshes, mut mats): GalleryAssets,
) {
    let Ok(spec) = specs.get(event.entity) else {
        return;
    };
    let Some(model) = gltfs.get(&spec.model) else {
        return;
    };
    let enamel = mats.add(StandardMaterial {
        perceptual_roughness: 0.46,
        metallic: 0.18,
        cull_mode: None,
        ..default()
    });
    let aura_mat = (spec.glow > 0).then(|| {
        mats.add(StandardMaterial {
            base_color: Color::srgba(1., 1., 1., 0.44 + 0.022 * f32::from(spec.glow)),
            unlit: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Add,
            ..default()
        })
    });
    for id in children.iter_descendants(event.entity) {
        if let Ok(name) = names.get(id) {
            let label = name.as_str();
            if label == "NockArrow" && !spec.draw {
                cmd.entity(id).insert(Visibility::Hidden);
            }
            let slot = match label {
                "Head" => Some(ArcherSlot::AHead),
                "Chest" => Some(ArcherSlot::AChest),
                "WristL" => Some(ArcherSlot::ABracer(-1)),
                "WristR" => Some(ArcherSlot::ABracer(1)),
                "Quiver" => Some(ArcherSlot::AQuiver),
                "CoatR" => Some(ArcherSlot::ACoat(1)),
                "CoatL" => Some(ArcherSlot::ACoat(-1)),
                "BowLimbU" => Some(ArcherSlot::ABowLimb(1)),
                "BowLimbL" => Some(ArcherSlot::ABowLimb(-1)),
                "BowTassel" => Some(ArcherSlot::ATassel),
                "BowGrip" => Some(ArcherSlot::ABowRiser),
                _ => None,
            };
            if let Some(slot) = slot {
                let tassel = slot == ArcherSlot::ATassel;
                if spec.look > 0 || tassel {
                    let mesh = archer::gear(slot, spec.look, tassel);
                    if mesh.count_vertices() > 0 {
                        cmd.spawn((
                            ChildOf(id),
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(enamel.clone()),
                        ));
                    }
                }
            }
            if label == "BowGrip"
                && let Some(mat) = &aura_mat
            {
                for mesh in archer_light::light(spec.glow) {
                    if mesh.count_vertices() > 0 {
                        cmd.spawn((
                            ChildOf(id),
                            NotShadowCaster,
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(mat.clone()),
                        ));
                    }
                }
            }
        }
        if players.contains(id) {
            let clip_name = if spec.draw { "PierceHold" } else { "Idle" };
            let (graph, clip) =
                AnimationGraph::from_clip(model.named_animations[clip_name].clone());
            let mut player = AnimationPlayer::default();
            player
                .play(clip)
                .pause()
                .set_seek_time(if spec.draw { 0.15 } else { 0.6 });
            cmd.entity(id)
                .insert((AnimationGraphHandle(graphs.add(graph)), player));
        }
    }
    ready.0 += 1;
}

#[derive(Resource, Default)]
struct Stage {
    page: usize,
    wait: usize,
    spawned: bool,
}

#[allow(clippy::too_many_arguments)]
fn sheet(
    mut stage: Local<Stage>,
    mut ready: ResMut<ReadyCount>,
    mut cmd: Commands,
    assets: Res<AssetServer>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    (mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    old: Query<Entity, With<Figure>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    if stage.page >= 30 {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    let mode = [CameraMode::Court, CameraMode::Explore, CameraMode::TownMap][stage.page / 10];
    let pitch = mode.pitch();
    let level = [1, 50, 100, 150, 200][stage.page / 2 % 5];
    let draw = stage.page % 2 == 1;
    if !stage.spawned {
        for entity in &old {
            cmd.entity(entity).despawn();
        }
        ready.0 = 0;
        stage.wait = 0;
        stage.spawned = true;
        let rotation = Quat::from_rotation_x(-pitch);
        **camera = Transform::from_translation(rotation * Vec3::Z * 30.).with_rotation(rotation);
        let mat = mats.add(StandardMaterial {
            perceptual_roughness: 0.78,
            cull_mode: None,
            ..default()
        });
        let mut ring = Stonework::default();
        ring.ring(Vec3::ZERO, 1.35, 0.048, 48, 0xee473a);
        let warning = meshes.add(ring.finish());
        let gltf: Handle<Gltf> = assets.load(MOONCHASER_MODEL);
        let scene: Handle<bevy::world_serialization::WorldAsset> =
            assets.load(GltfAssetLabel::Scene(0).from_asset(MOONCHASER_MODEL));
        for row in 0..5 {
            let enhancement = if row < 3 { [0, 50, 100][row] } else { 0 };
            let progress = Progress {
                school: School::Archer,
                level,
                enhancement,
                ..default()
            };
            let enemy_parts = if row >= 3 {
                let mut m = Demon::new(0., 0., 100, 0);
                m.kind = [Hook, Blowgun][row - 3];
                PARTS
                    .into_iter()
                    .map(|part| {
                        let pose = field::frontier::pose(&m, part, 0., 0., 0., 0., 0.)
                            .unwrap_or_else(|| stand(part, false));
                        let tr = Transform::from_scale(Vec3::splat(0.9 * m.scale())) * pose;
                        (meshes.add(field::make(m.kind, part)), tr)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            for col in 0..8 {
                let foot = vec3(
                    (col as f32 - 3.5) * 3.2,
                    0.,
                    ((row as f32 - 2.) * 3.2 + 0.55) / pitch.sin(),
                );
                let root = Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(
                    col as f32 * std::f32::consts::FRAC_PI_4,
                ));
                if row < 3 {
                    cmd.spawn((
                        Figure,
                        GallerySpec {
                            look: progress.look(),
                            glow: progress.glow(),
                            draw,
                            model: gltf.clone(),
                        },
                        WorldAssetRoot(scene.clone()),
                        root,
                    ))
                    .observe(bind_gallery);
                } else {
                    for (mesh, pose) in &enemy_parts {
                        cmd.spawn((
                            Figure,
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(mat.clone()),
                            root * *pose,
                        ));
                    }
                }
                cmd.spawn((
                    Figure,
                    Mesh3d(warning.clone()),
                    MeshMaterial3d(mat.clone()),
                    root,
                ));
            }
        }
        return;
    }
    if ready.0 < 24 {
        return;
    }
    stage.wait += 1;
    let settle = if stage.page == 0 { 36 } else { 4 };
    if stage.wait == settle {
        let path = format!(
            "target/archer/{:.0}-{level:03}-{}.png",
            pitch.to_degrees(),
            if draw { "draw" } else { "idle" }
        );
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    } else if stage.wait >= settle + 2 {
        stage.page += 1;
        stage.spawned = false;
    }
}
