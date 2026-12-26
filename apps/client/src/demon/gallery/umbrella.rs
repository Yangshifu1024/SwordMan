//! 独立检查图。列为八向，上三行为强化 0/50/100，末两行为悬铃使和绿洲吹箭客。
//! 使用实机俯角和统一取景大小，便于对比不同角度下的武器轮廓。
use super::*;
use crate::{character::School, progression::Progress, view::CameraMode};
use bevy::{camera::ScalingMode, core_pipeline::tonemapping::Tonemapping};

#[derive(Resource)]
struct Review(School, &'static str, bool);

pub(crate) fn review(school: School) {
    let folder = if school == School::Embroiderer {
        "target/embroiderer"
    } else {
        "target/umbrella"
    };
    std::fs::create_dir_all(folder).expect("preview directory");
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
        .insert_resource(Review(
            school,
            folder,
            school == School::Embroiderer && std::env::args().any(|arg| arg == "--poses"),
        ))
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
    (review, mut frame): (Res<Review>, Local<usize>),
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
    if page >= if review.2 { 2 } else { 30 } {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    if review.2 {
        if n % 6 == 4 {
            cmd.spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{}/pose-{page}.png", review.1)));
        }
        if *frame == 1 || (n > 0 && n.is_multiple_of(6)) {
            for entity in &old {
                cmd.entity(entity).despawn();
            }
            let rotation = Quat::from_rotation_x(-0.33);
            **camera =
                Transform::from_translation(rotation * Vec3::Z * 30.).with_rotation(rotation);
            closeup(&mut cmd, &mut meshes, &mut mats, rotation, page);
        }
        return;
    }
    let mode = [CameraMode::Court, CameraMode::Explore, CameraMode::TownMap][page / 10];
    let pitch = mode.pitch();
    let level = [1, 50, 100, 150, 200][page / 2 % 5];
    let open = page % 2 == 1;
    if n % 6 == 4 {
        let path = format!(
            "{}/{:.0}-{level:03}-{}.png",
            review.1,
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
            let school = review.0;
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
                if school == School::Umbrella {
                    assert!(h.combat.rain.as_ref().unwrap().glide());
                } else {
                    let action = h.combat.silk.as_mut().unwrap().action.as_mut().unwrap();
                    action.age = action.duration / 2;
                }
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

// Use the same geometry at a closer inspection distance. Row 1 is the three
// separate needle strokes. Row 2 shows the glide, gather and closure.
fn closeup(
    cmd: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    camera: Quat,
    page: usize,
) {
    let mat = mats.add(StandardMaterial {
        perceptual_roughness: 0.78,
        cull_mode: None,
        ..default()
    });
    for i in 0..6 {
        let mut h = Hero::default();
        h.grounded = true;
        let school = School::Embroiderer;
        let progress = Progress {
            school,
            level: if page == 0 { [1, 100, 200][i % 3] } else { 200 },
            enhancement: if page == 0 { [0, 50, 100][i % 3] } else { 100 },
            ..default()
        };
        let mut yaw = if i < 3 { -1.03 } else { 1.96 };
        if page == 1 {
            let (slot, index, age) = [
                (0, 0, 6),
                (0, 1, 6),
                (0, 2, 8),
                (1, 0, 10),
                (2, 0, 4),
                (2, 0, 8),
            ][i];
            let mut input = [crate::input::SlotInput::default(); 3];
            input[slot].pressed = true;
            h.combat.read(input, false, school.definition().slots);
            if slot == 2 {
                let id = Demon::new(0., 0., 1, 0).id();
                h.combat.silk.as_mut().unwrap().pins.push((id, 100));
            }
            h.combat.begin_for(school, false, &progress, false);
            let a = h.combat.silk.as_mut().unwrap().action.as_mut().unwrap();
            a.index = index;
            a.age = age;
            if slot == 0 {
                a.duration = [12, 13, 17][index as usize];
            }
            yaw = if i == 3 { -2.57 } else { -0.58 };
        }
        let center = camera
            * vec3(
                ((i % 3) as f32 - 1.) * 9.,
                if i < 3 { 4.3 } else { -4.3 },
                0.,
            );
        let root = Transform::from_translation(center - Vec3::Y * 3.1)
            .with_scale(Vec3::splat(3.44))
            .with_rotation(Quat::from_rotation_y(yaw));
        let mut plate = Stonework::default();
        plate.taper(Vec3::Y * (-0.11), Vec3::ZERO, 0.855, 0.84, 48, 0x243946);
        plate.ring(Vec3::Y * 0.01, 0.798, 0.009, 48, 0xd5ae64);
        for mesh in [plate.finish(), crate::longbow::body(&h, &progress, false)] {
            cmd.spawn((
                Figure,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat.clone()),
                root,
            ));
        }
    }
}
