//! Faceted lacquered armour, horned helmets and articulated cleavers.
mod field;
use crate::wild::Kind::{self, *};
use crate::{
    character::LocalPlayer, court::geometry::Stonework, movement::Hero, scene::Arenas, town::Visit,
};
use bevy::prelude::*;

pub struct Models;
impl Plugin for Models {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(Update, animate);
    }
}

const INK: u32 = 0x181329;
const STEEL: u32 = 0x46344e;
const GOLD: u32 = 0xffb739;
const FIRE: u32 = 0xff5627;

#[derive(Component, Clone, Copy)]
enum Part {
    Body,
    Arm(f32),
    Boot(f32),
}
#[derive(Component)]
pub(crate) struct Guard(pub usize);
#[derive(Resource)]
struct ModelsByKind(Vec<[Handle<Mesh>; 5]>);
// One immutable material for each tick of hit flash, shared across all
// actors and armour pieces. Simultaneous hits never re-upload materials.
#[derive(Resource)]
struct Armour([Handle<StandardMaterial>; 11]);

fn mesh(part: Part, elite: bool) -> Mesh {
    let mut s = Stonework::default();
    let (red, rim) = if elite {
        (0x6d2f58, 0xc64b85)
    } else {
        (0xa72d40, 0xf24a33)
    };
    let mut band = |y, h, r, r2, col| s.taper(Vec3::Y * y, Vec3::Y * (y + h), r, r2, 8, col);
    match part {
        Part::Body => {
            // Layered cuirass, flared skirt, helmet brim, golden crescent horns.
            band(-0.12, 0.35, 0.435, 0.29, INK);
            band(-0.14, 0.055, 0.45, 0.435, rim);
            band(0.12, 0.13, 0.34, 0.345, INK);
            band(0.23, 0.28, 0.34, 0.455, red);
            band(0.5, 0.115, 0.46, 0.345, rim);
            band(0.58, 0.18, 0.29, 0.34, INK);
            band(0.72, 0.22, 0.35, 0.27, STEEL);
            band(0.95, 0.15, 0.32, 0.33, INK);
            band(1.09, 0.11, 0.405, 0.33, red);
            band(1.195, 0.15, 0.34, 0.18, STEEL);
            band(1.33, 0.06, 0.18, 0.055, rim);
            s.block(vec3(0.337, 0.18, 0.), vec3(0.085, 0.115, 0.18), GOLD);
            s.block(vec3(0.29, 0.93, 0.), vec3(0.11, 0.20, 0.49), INK);
            s.block(vec3(0.355, 0.958, 0.), vec3(0.036, 0.058, 0.37), 0xffdd58);
            s.block(vec3(0.36, 0.935, 0.), vec3(0.045, 0.16, 0.055), red);
            s.block(vec3(0.36, 1.107, 0.), vec3(0.1, 0.08, 0.38), rim);
            for sign in [-1., 1.] {
                let base = vec3(0.02, 1.14, sign * 0.25);
                let elbow = vec3(0.1, 1.23, sign * 0.45);
                let tip = vec3(0.21, if elite { 1.66 } else { 1.49 }, sign * 0.52);
                s.taper(base, elbow, 0.115, 0.087, 5, 0xc57e39);
                s.taper(elbow, tip, 0.09, 0.006, 5, GOLD);
                s.taper(
                    vec3(0., 0.405, sign * 0.4),
                    vec3(0., 0.67, sign * 0.435),
                    0.248,
                    0.2,
                    6,
                    red,
                );
                s.taper(
                    vec3(0., 0.651, sign * 0.435),
                    vec3(0., 0.75, sign * 0.43),
                    0.227,
                    0.123,
                    6,
                    if elite { GOLD } else { rim },
                );
                if elite {
                    s.taper(
                        vec3(-0.07, 0.7, sign * 0.47),
                        vec3(-0.23, 0.99, sign * 0.63),
                        0.11,
                        0.008,
                        5,
                        STEEL,
                    );
                }
            }
        }
        Part::Boot(_) => {
            band(-0.39, 0.4, 0.135, 0.152, INK);
            band(-0.27, 0.105, 0.159, 0.156, red);
            s.block(vec3(0.06, -0.39, 0.), vec3(0.37, 0.18, 0.235), STEEL);
        }
        Part::Arm(side) => {
            s.taper(vec3(0.25, -0.26, 0.), Vec3::ZERO, 0.12, 0.14, 6, INK);
            s.taper(
                vec3(0.33, -0.255, 0.),
                vec3(0.21, -0.105, 0.),
                0.159,
                0.155,
                6,
                red,
            );
            s.block(vec3(0.39, -0.25, 0.), vec3(0.235, 0.21, 0.22), STEEL);
            if side > 0. {
                s.block(vec3(0.41, -0.18, 0.), vec3(0.12, 0.65, 0.1), INK);
                s.block(vec3(0.41, 0.063, 0.), vec3(0.43, 0.085, 0.17), GOLD);
                s.taper(
                    vec3(0.41, 0.096, 0.),
                    vec3(0.41, 0.86, 0.),
                    0.087,
                    0.17,
                    4,
                    STEEL,
                );
                s.taper(
                    vec3(0.41, 0.856, 0.),
                    vec3(0.44, 1.05, 0.),
                    0.17,
                    0.006,
                    4,
                    FIRE,
                );
                s.block(vec3(0.55, 0.54, 0.), vec3(0.048, 0.66, 0.06), 0xffc58d);
            }
        }
    }
    s.finish()
}

fn spawn(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let pieces = [
        Part::Body,
        Part::Arm(1.),
        Part::Arm(-1.),
        Part::Boot(1.),
        Part::Boot(-1.),
    ];
    let models = [false, true].map(|elite| pieces.map(|part| meshes.add(mesh(part, elite))));
    let mut models = models.to_vec();
    for k in Kind::FIELD {
        debug_assert_eq!(models.len(), k as usize + 1);
        models.push(pieces.map(|part| meshes.add(field::make(k, part))));
    }
    let armour = Armour(std::array::from_fn(|tick| {
        let flash = (tick as f32 / 10.).powi(2);
        mats.add(StandardMaterial {
            emissive: LinearRgba::rgb(flash * 0.64, flash * 0.23, flash * 0.055),
            perceptual_roughness: 0.8,
            ..default()
        })
    }));
    for index in 0..93 {
        cmd.spawn((Guard(index), Transform::default(), Visibility::default()))
            .with_children(|root| {
                for (part, mesh) in pieces.into_iter().zip(&models[0]) {
                    root.spawn((
                        part,
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(armour.0[0].clone()),
                        Transform::default(),
                    ));
                }
            });
    }
    cmd.insert_resource(armour);
    cmd.insert_resource(ModelsByKind(models));
}

fn animate(
    models: Res<ModelsByKind>,
    arenas: Res<Arenas>,
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    fixed: Res<Time<Fixed>>,
    armour: Res<Armour>,
    mut roots: Query<(&Guard, &Children, &mut Transform, &mut Visibility), Without<Part>>,
    mut parts: Query<(
        &Part,
        &mut Transform,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let (hero, visit) = player.into_inner();
    let arena = arenas.get(visit.scene);
    for (guard, children, mut root, mut vis) in &mut roots {
        let mob = arena
            .mobs
            .get(guard.0)
            .filter(|m| visit.map || m.pos.distance_squared(hero.feet(1.)) < 19. * 19.);
        let Some(m) = mob else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if m.hp == 0 && m.fallen == 0 {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        vis.set_if_neq(Visibility::Visible);
        let dead = if m.hp == 0 {
            1. - m.fallen as f32 / 20.
        } else {
            0.
        };
        let alpha = if hero.combat.stop > 0 {
            1.
        } else {
            fixed.overstep_fraction()
        };
        root.translation = m.previous.lerp(m.pos, alpha);
        root.rotation =
            Quat::from_rotation_y((-m.face.y).atan2(m.face.x)) * Quat::from_rotation_z(dead * 1.43);
        root.scale = Vec3::splat(0.9 * m.scale() * (1. - dead * dead));
        let flash = (m.flash as f32 / 10.).powi(2);
        let material = &armour.0[m.flash as usize];
        let wind = m.windup as f32 / m.charge() as f32;
        let strike = m.slash as f32 / 10.;
        let distance = (m.pos - m.previous).xz().length();
        let walk = if m.grounded && distance > 0.002 {
            (m.stride - (1. - alpha) * distance * crate::enemy::STRIDE_RATE).sin()
        } else {
            0.
        };
        let bob = 0.032 * walk.abs() - 0.085 * strike;
        let lift = if m.windup > 0 {
            (1. - wind).min(0.35) / 0.35
        } else {
            0.
        };
        let kind = if m.kind == Kind::Guard {
            usize::from(m.elite())
        } else {
            1 + m.kind as usize
        };
        for (i, child) in children.iter().enumerate() {
            let Ok((part, mut t, mut model, mut paint)) = parts.get_mut(child) else {
                continue;
            };
            if paint.0 != *material {
                paint.0 = material.clone();
            }
            let handle = &models.0[kind][i];
            if model.0 != *handle {
                model.0 = handle.clone();
            }
            if let Some(pose) = field::frontier::pose(m, *part, walk, bob, lift, strike, flash) {
                *t = pose;
                continue;
            }
            if m.kind == Boss {
                use crate::enemy::boss::Pattern;
                let tide = m.sequence.pattern == Pattern::Tide;
                let split = matches!(m.sequence.pattern, Pattern::Split | Pattern::Finish);
                let raised = lift * (1. - 0.18 * wind);
                let rest = if m.windup == 0 && m.slash == 0 {
                    1.
                } else {
                    0.
                };
                let (p, roll, yaw) = match *part {
                    Part::Body => (
                        vec3(0., 0.465 + bob, 0.),
                        0.13 * raised - 0.26 * strike,
                        if split || tide {
                            0.
                        } else {
                            0.46 * raised - 0.39 * strike
                        },
                    ),
                    Part::Arm(s) if s > 0. => {
                        let (a, yaw) = if split {
                            (0.16 + 0.8 * raised - 1.46 * strike, 0.)
                        } else if tide {
                            (0.18 + 0.28 * raised - 0.65 * strike, -0.66 * raised)
                        } else {
                            (
                                0.16 * rest - 0.9 * (raised + strike),
                                0.93 * raised - 1.11 * strike,
                            )
                        };
                        (vec3(0., 1.05 + bob, s * 0.505), a - 0.18 * walk, yaw)
                    }
                    Part::Arm(s) => (
                        vec3(0., 1.05 + bob, s * 0.505),
                        -0.28
                            + 0.2 * walk
                            + if tide {
                                1.6 * raised - 0.62 * strike
                            } else {
                                0.2 * raised
                            },
                        0.,
                    ),
                    Part::Boot(s) => (
                        vec3(0., 0.482 + 0.08 * (s * walk).max(0.), s * 0.20),
                        0.45 * s * walk,
                        0.,
                    ),
                };
                t.translation = p;
                t.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll);
                continue;
            }
            if field::beast(m.kind) {
                let (p, a) = match *part {
                    Part::Body => (
                        vec3(0., 0.57 + bob, 0.),
                        0.18 * flash + 0.19 * lift - 0.22 * strike,
                    ),
                    Part::Arm(side) => (
                        vec3(0.33, 0.56 + bob, side * 0.16),
                        0.55 * side * walk + 0.3 * lift,
                    ),
                    Part::Boot(side) => (vec3(-0.37, 0.56 + bob, side * 0.16), -0.55 * side * walk),
                };
                t.translation = p;
                t.rotation = Quat::from_rotation_z(a);
                continue;
            }
            let (p, angle) = match *part {
                Part::Body => (
                    vec3(0., 0.465 + bob, 0.),
                    0.18 * flash + 0.16 * lift - 0.32 * strike,
                ),
                Part::Arm(s) => (
                    vec3(0., 0.99 + bob, s * 0.425),
                    if m.kind == ReedBow && s > 0. {
                        -0.24 * (1. - lift) - 0.09 * walk + 0.21 * strike
                    } else if m.kind == Claw {
                        0.22 + 0.85 * lift - 1.18 * strike - 0.17 * s * walk
                    } else if m.kind == InkSpirit {
                        -0.1 + 0.64 * lift - 0.35 * strike
                    } else if s > 0. {
                        0.3 + 1.11 * lift - 1.6 * strike - 0.24 * walk
                    } else {
                        -0.27 + 0.26 * walk - 0.48 * lift
                    },
                ),
                Part::Boot(s) => (
                    vec3(0., 0.482 + 0.08 * (s * walk).max(0.), s * 0.18),
                    0.48 * s * walk + if m.grounded { 0. } else { s * 0.55 },
                ),
            };
            t.translation = p;
            t.rotation = Quat::from_rotation_z(angle);
        }
    }
}
