//! Optional field-camera model sheet, for silhouette checks without health
//! bars. These are the prewarmed meshes and poses, never simulated monsters.
use super::*;
#[cfg(debug_assertions)]
pub(crate) mod archer;
#[cfg(debug_assertions)]
pub(crate) mod embroidery;
#[cfg(debug_assertions)]
pub(crate) mod umbrella;
use crate::{
    enemy::Demon,
    scene::{Region, Scene},
    wild::STATION,
};
use bevy::{
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

#[derive(Component)]
struct Figure;

pub(crate) fn install(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .add_systems(
            PreUpdate,
            show.run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

const PATROL: [Kind; 12] = [
    Wolf, PackFang, FrostWolf, FrostFang, Hook, HookArmor, CliffBlade, RedArmor, Netter, NetGuard,
    Lieutenant, StoneGuard,
];

fn show(
    mut frame: Local<usize>,
    mut cmd: Commands,
    (models, armour, mut arenas): (Res<ModelsByKind>, Res<Armour>, ResMut<Arenas>),
    local: Single<(&mut Hero, &mut Visit), With<LocalPlayer>>,
    mut ui: Query<&mut Visibility, (With<Node>, Without<ChildOf>)>,
    (old, pending): (Query<Entity, With<Figure>>, Query<(), With<Screenshot>>),
    mut exit: MessageWriter<AppExit>,
) {
    let n = *frame;
    *frame += 1;
    if n == 0 {
        let (mut hero, mut visit) = local.into_inner();
        visit.scene = Scene::Field(Region::Chama);
        hero.reset_to(Hero::field(Region::Chama, STATION));
        *arenas.get_mut(visit.scene) = default();
    }
    for mut vis in &mut ui {
        vis.set_if_neq(Visibility::Hidden);
    }
    let page = n / 9;
    if page >= 20 {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    if n % 9 == 7 {
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/leaders-{page:02}.png")));
    }
    if !n.is_multiple_of(9) {
        return;
    }
    for entity in &old {
        cmd.entity(entity).despawn();
    }
    let turn = if page >= 18 {
        3.
    } else if page >= 16 {
        1.
    } else {
        (page % 8) as f32
    };
    let yaw = Quat::from_rotation_y(-turn * std::f32::consts::FRAC_PI_4);
    let raised = (8..=15).contains(&page);
    for (i, r) in Region::ALL.into_iter().enumerate() {
        let (mut kind, level) = r.leader();
        if page == 16 {
            kind = PATROL[i];
        }
        if page == 17 {
            kind = Kind::FIELD
                .into_iter()
                .filter(|k| k.base() != *k)
                .nth(i)
                .unwrap_or([Warden, StoneGuard][i % 2]);
        }
        let mut m = Demon::new(0., 0., 100, 0);
        m.kind = kind;
        m.level = level;
        if raised {
            m.hp = 49;
        }
        if page == 18 {
            m.windup = m.charge() / 2;
        }
        if page == 19 {
            m.slash = 10;
        }
        let slot = kind as usize + 1;
        let pos = STATION
            + vec2(
                (i % 6) as f32 * 4.047 - 10.1175,
                if i < 6 { -3.174 } else { 3.174 },
            );
        let root = Region::Chama.origin() + vec3(pos.x, 0.003, pos.y);
        let model = Transform::from_translation(root)
            .with_rotation(yaw)
            .with_scale(Vec3::splat(0.9 * m.scale()));
        cmd.spawn((Figure, model, Visibility::Visible))
            .with_children(|parent| {
                for (index, part) in PARTS.into_iter().enumerate() {
                    let mesh = if index == 0 && raised {
                        models.awakened[slot].as_ref().unwrap()
                    } else {
                        &models.parts[slot][index]
                    };
                    let pose = if kind.is_leader() {
                        field::frontier::leader::pose(&m, part, 0., 0.)
                    } else {
                        field::frontier::pose(&m, part, 0., 0., 0., 0., 0.)
                            .unwrap_or_else(|| stand(part, field::beast(kind)))
                    };
                    parent.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(armour.0[0].clone()),
                        pose,
                    ));
                }
            });
    }
}

fn stand(part: Part, beast: bool) -> Transform {
    Transform::from_translation(match (part, beast) {
        (Part::Body, true) => vec3(0., 0.57, 0.),
        (Part::Body, false) => vec3(0., 0.465, 0.),
        (Part::Arm(d), true) => vec3(0.33, 0.56, d * 0.16),
        (Part::Boot(d), true) => vec3(-0.37, 0.56, d * 0.16),
        (Part::Arm(d), false) => vec3(0., 0.99, d * 0.425),
        (Part::Boot(d), false) => vec3(0., 0.482, d * 0.18),
    })
}
