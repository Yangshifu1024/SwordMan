//! 独立检查图。列为八向，上三行为强化 0/50/100，末两行为悬铃使和绿洲吹箭客。
//! 使用实机俯角和统一取景大小，便于对比不同角度下的武器轮廓。
use super::*;
use crate::{character::School, progression::Progress, view::CameraMode};
use bevy::{camera::ScalingMode, core_pipeline::tonemapping::Tonemapping};

pub(crate) fn review() {
    std::fs::create_dir_all("target/umbrella").expect("preview directory");
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                resolution: (1280, 800).into(),
                ..default()
            }),
            ..default()
        }))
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

fn sheet(
    mut frame: Local<usize>,
    mut cmd: Commands,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    (mut meshes, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    old: Query<Entity, With<Figure>>,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    // Build the first meshes before warm-up so the material pipeline is
    // ready by the first capture, even with software rendering.
    let n = frame.saturating_sub(32);
    let page = n / 6;
    if page >= 30 {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    let mode = [CameraMode::Court, CameraMode::Explore, CameraMode::TownMap][page / 10];
    let pitch = mode.pitch();
    let level = [1, 50, 100, 150, 200][page / 2 % 5];
    let open = page % 2 == 1;
    if n % 6 == 4 {
        let path = format!(
            "target/umbrella/{:.0}-{level:03}-{}.png",
            pitch.to_degrees(),
            if open { "open" } else { "closed" }
        );
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
    }
    if *frame != 1 && (n == 0 || !n.is_multiple_of(6)) {
        return;
    }
    for entity in &old {
        cmd.entity(entity).despawn();
    }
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
    for row in 0..5 {
        let mut parts = Vec::new();
        if row < 3 {
            let school = School::Umbrella;
            let progress = Progress {
                school,
                level,
                enhancement: [0, 50, 100][row],
                ..default()
            };
            let mut h = Hero::default();
            if open {
                h.grounded = false;
                let mut input = [crate::input::SlotInput::default(); 3];
                input[0].held = true;
                h.combat.read(input, true, school.definition().slots);
                h.combat.begin_for(school, true, &progress, false);
                assert!(h.combat.rain.as_ref().unwrap().glide());
            }
            parts.push((
                meshes.add(crate::longbow::body(&h, &progress, true)),
                Transform::default(),
            ));
        } else {
            let mut m = Demon::new(0., 0., 100, 0);
            m.kind = [BellCaster, Blowgun][row - 3];
            for part in PARTS {
                let pose = field::frontier::pose(&m, part, 0., 0., 0., 0., 0.)
                    .unwrap_or_else(|| stand(part, false));
                let transform = Transform::from_scale(Vec3::splat(0.9 * m.scale())) * pose;
                parts.push((meshes.add(field::make(m.kind, part)), transform));
            }
        }
        for col in 0..8 {
            let foot = vec3(
                (col as f32 - 3.5) * 3.2,
                0.,
                ((row as f32 - 2.) * 3.2 + 0.55) / pitch.sin(),
            );
            let root = Transform::from_translation(foot).with_rotation(Quat::from_rotation_y(
                col as f32 * std::f32::consts::FRAC_PI_4,
            ));
            for (mesh, pose) in &parts {
                cmd.spawn((
                    Figure,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    root * *pose,
                ));
            }
            cmd.spawn((
                Figure,
                Mesh3d(warning.clone()),
                MeshMaterial3d(mat.clone()),
                root,
            ));
        }
    }
}
