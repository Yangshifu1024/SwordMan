//! Faceted lacquered armour, horned helmets and articulated cleavers.
mod field;
pub(crate) mod gallery;
pub(crate) mod leader_trace;
use crate::wild::Kind::{self, *};
use crate::{
    character::LocalPlayer, court::geometry::Stonework, movement::Hero, scene::Arenas, town::Visit,
};
use bevy::{
    camera::{primitives::Aabb, visibility::VisibleEntities},
    ecs::system::SystemParam,
    prelude::*,
};
use std::any::TypeId;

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
const PARTS: [Part; 5] = [
    Part::Body,
    Part::Arm(1.),
    Part::Arm(-1.),
    Part::Boot(1.),
    Part::Boot(-1.),
];
#[derive(Component)]
pub(crate) struct Guard(pub usize);

// Only local articulation is cached. An actor may move, turn or fall over
// without changing any of its five local transforms. Bosses also pose from
// attack patterns and health phases, so they always take the full path.
#[derive(Component, Default, PartialEq)]
struct LastPose(Option<Pose>);

#[derive(PartialEq)]
struct Pose {
    model: usize,
    grounded: bool,
    overhead: bool,
    walk: f32,
    flash: u8,
    windup: u8,
    slash: u8,
}

// Keep the normal startup pool, including in the empty-scene baseline. Bound
// the diagnostic request before creating models, damage numbers or labels.
pub(crate) fn pool_size() -> usize {
    let count = crate::capacity::requested().unwrap_or_default();
    assert!(
        count <= crate::wild::PRESSURE_LIMIT,
        "not enough free station cells"
    );
    // Fields share one model, nameplate and damage-number pool. Include both
    // types of boss and every point that may respawn, even off camera.
    crate::scene::Region::ALL
        .into_iter()
        .map(crate::scene::Region::population)
        .fold(count, usize::max)
}

#[test]
fn model_and_label_slots_cover_the_last_home_in_every_field() {
    for r in crate::scene::Region::ALL {
        let arena = crate::enemy::Arena::wild(r);
        assert!(
            arena.mobs.len() <= pool_size(),
            "{r:?}: {}",
            arena.mobs.len()
        );
    }
}

/// Use in Last, after world camera culling and transform propagation. This
/// measures complete on-screen models submitted for that camera, not pixel
/// coverage after depth tests against other actors, scenery or the HUD.
#[derive(SystemParam)]
pub(crate) struct VisibleGuards<'w, 's> {
    parts: Query<
        'w,
        's,
        (
            &'static Part,
            &'static ChildOf,
            &'static GlobalTransform,
            &'static Aabb,
        ),
        With<Mesh3d>,
    >,
    guards: Query<'w, 's, &'static Guard>,
    masks: Local<'s, Vec<u8>>,
}

impl VisibleGuards<'_, '_> {
    /// Count living complete models and the subset actively pursuing the hero.
    pub(crate) fn count(
        &mut self,
        camera: &Camera,
        view: &GlobalTransform,
        visible: &VisibleEntities,
        arena: &crate::enemy::Arena,
        hero: Vec3,
    ) -> (usize, usize) {
        if !camera.is_active {
            return (0, 0);
        }
        self.masks.resize(arena.mobs.len(), 0);
        self.masks.fill(0);
        let clip = camera.clip_from_view() * view.to_matrix().inverse();
        for &id in visible.iter(TypeId::of::<Mesh3d>()) {
            let Ok((&part, parent, pose, bounds)) = self.parts.get(id) else {
                continue;
            };
            let Ok(guard) = self.guards.get(parent.parent()) else {
                continue;
            };
            let Some(mask) = self.masks.get_mut(guard.0) else {
                continue;
            };
            // The world camera is orthographic. Transform the full local
            // bounds, not just the pivot or the simulation's current feet.
            let m = clip * pose.to_matrix();
            let center = m.transform_point3(bounds.center.into());
            let half = bounds.half_extents;
            let radius =
                (m.x_axis.abs() * half.x + m.y_axis.abs() * half.y + m.z_axis.abs() * half.z)
                    .truncate();
            if (center - radius).cmpge(vec3(-1., -1., 0.)).all()
                && (center + radius).cmple(Vec3::ONE).all()
            {
                *mask |= match part {
                    Part::Body => 1,
                    Part::Arm(side) if side > 0. => 2,
                    Part::Arm(_) => 4,
                    Part::Boot(side) if side > 0. => 8,
                    Part::Boot(_) => 16,
                };
            }
        }
        let mut total = 0;
        let mut pursuing = 0;
        for (&mask, mob) in self.masks.iter().zip(&arena.mobs) {
            if mask == 0b11111 && mob.hp > 0 {
                total += 1;
                pursuing += usize::from(mob.home.is_some_and(|h| h.active) && mob.can_target(hero));
            }
        }
        (total, pursuing)
    }
}

#[derive(Resource)]
struct ModelsByKind {
    parts: Vec<[Handle<Mesh>; 5]>,
    // Stage one is the regular Puppeteer model. Both later shoulder
    // assemblies are built alongside it, never at a health threshold.
    bells: [Handle<Mesh>; 2],
    dials: [Handle<Mesh>; 2],
    // A second back/torso silhouette for each field leader. No new geometry,
    // material or pipeline is allocated when the player crosses half life.
    awakened: Vec<Option<Handle<Mesh>>>,
    glints: [Handle<StandardMaterial>; 3],
}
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

// Run once per shared rigid part, before upload. Bevy compares all attribute
// bytes, preserving hard edges, flat colours and the original triangle order.
fn shared_mesh(mut model: Mesh) -> Mesh {
    if model.indices().is_some() {
        return model;
    }
    let original = model.get_vertex_buffer_size();
    model
        .merge_duplicate_vertices()
        .expect("fresh unindexed model");
    model.compress_indices(); // Keep U32 above 65,535 distinct vertices.
    if model.get_vertex_buffer_size() + model.get_index_buffer_bytes().unwrap().len() >= original {
        model.duplicate_vertices();
    }
    model
}

fn spawn(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let models =
        [false, true].map(|elite| PARTS.map(|part| meshes.add(shared_mesh(mesh(part, elite)))));
    let mut models = models.to_vec();
    for k in Kind::FIELD {
        debug_assert_eq!(models.len(), k as usize + 1);
        // Deputies carry their own back pennant. Reuse the original four
        // limb meshes, including the weapons and their attachment points.
        if k.base() != k {
            let mut variant = models[k.base() as usize + 1].clone();
            variant[0] = meshes.add(shared_mesh(field::make(k, Part::Body)));
            models.push(variant);
        } else {
            models.push(PARTS.map(|part| meshes.add(shared_mesh(field::make(k, part)))));
        }
    }
    let armour = Armour(std::array::from_fn(|tick| {
        let flash = (tick as f32 / 10.).powi(2);
        mats.add(StandardMaterial {
            emissive: LinearRgba::rgb(flash * 0.64, flash * 0.23, flash * 0.055),
            perceptual_roughness: 0.8,
            ..default()
        })
    }));
    for index in 0..pool_size() {
        cmd.spawn((
            Guard(index),
            LastPose::default(),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|root| {
            for (part, mesh) in PARTS.into_iter().zip(&models[0]) {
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
    let bells = [2, 3].map(|stage| meshes.add(shared_mesh(field::frontier::north::frame(stage))));
    let mut awakened = vec![None; models.len()];
    for kind in Kind::FIELD.into_iter().filter(|k| k.is_leader()) {
        awakened[kind as usize + 1] =
            Some(meshes.add(shared_mesh(field::frontier::leader::awakened(kind))));
    }
    let glints = [
        LinearRgba::rgb(0.02, 0.126, 0.204), // raised ice shield
        LinearRgba::rgb(0.25, 0.069, 0.007), // iron furnace
        LinearRgba::rgb(0.146, 0.104, 0.04), // weapon catches light on release
    ]
    .map(|emissive| {
        mats.add(StandardMaterial {
            emissive,
            perceptual_roughness: 0.8,
            ..default()
        })
    });
    cmd.insert_resource(ModelsByKind {
        dials: [2, 3].map(|stage| meshes.add(shared_mesh(field::frontier::sky::frame(stage)))),
        awakened,
        glints,
        parts: models,
        bells,
    });
}

fn animate(
    models: Res<ModelsByKind>,
    (arenas, network): (Res<Arenas>, Option<Res<crate::multiplayer::Network>>),
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    fixed: Res<Time<Fixed>>,
    armour: Res<Armour>,
    mut roots: Query<
        (
            &Guard,
            &Children,
            &mut LastPose,
            &mut Transform,
            &mut Visibility,
        ),
        Without<Part>,
    >,
    mut parts: Query<(
        &Part,
        &mut Transform,
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let (hero, visit) = player.into_inner();
    let arena = arenas.get(visit.scene);
    let feet = hero.feet(1.);
    let alpha = if hero.combat.stop > 0 {
        1.
    } else {
        fixed.overstep_fraction()
    };
    for (guard, children, mut last, mut root, mut vis) in &mut roots {
        let mob = arena
            .mobs
            .get(guard.0)
            .filter(|m| visit.map || m.pos.distance_squared(feet) < 19. * 19.);
        let Some(m) = mob else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if m.hp == 0 && m.fallen == 0 {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        vis.set_if_neq(Visibility::Visible);
        let age = network.as_ref().map_or(0., |n| n.motion.age());
        let timer = |v: u8| (v as f32 - age).max(0.);
        let (position, face, walk) = if let Some(n) = &network {
            n.motion.pose(m)
        } else {
            let distance = (m.pos - m.previous).xz().length();
            let walk = if m.grounded && distance > 0.002 {
                (m.stride - (1. - alpha) * distance * crate::enemy::STRIDE_RATE).sin()
            } else {
                0.
            };
            (m.previous.lerp(m.pos, alpha), m.face, walk)
        };
        let dead = if m.hp == 0 {
            1. - timer(m.fallen) / 20.
        } else {
            0.
        };
        root.set_if_neq(Transform {
            translation: position,
            rotation: Quat::from_rotation_y((-face.y).atan2(face.x))
                * Quat::from_rotation_z(dead * 1.43),
            scale: Vec3::splat(0.9 * m.scale() * (1. - dead * dead)),
        });
        let kind = if m.kind == Kind::Guard {
            usize::from(m.elite())
        } else {
            1 + m.kind as usize
        };
        let pose = (!m.kind.is_boss() && !m.kind.is_leader()).then_some(Pose {
            model: kind,
            grounded: m.grounded,
            overhead: m.overhead,
            walk,
            flash: m.flash,
            windup: m.windup,
            slash: m.slash,
        });
        if !last.set_if_neq(LastPose(pose))
            && last.0.is_some()
            && (network.is_none() || (m.slash == 0 && m.flash == 0 && m.windup == 0))
        {
            continue;
        }
        let flash = (timer(m.flash) / 10.).powi(2);
        let leader = m.kind.is_leader();
        let awakened = leader && m.leader_phase();
        let breathing = if leader {
            (fixed.elapsed_secs() * 2.63).sin()
        } else {
            0.
        };
        let wind = timer(m.windup) / m.charge() as f32;
        let strike = timer(m.slash) / 10.;
        let bob = 0.032 * walk.abs() - 0.085 * strike;
        let lift = if m.windup > 0 {
            (1. - wind).min(0.35) / 0.35
        } else {
            0.
        };
        for (i, child) in children.iter().enumerate() {
            let Ok((part, mut t, mut model, mut paint)) = parts.get_mut(child) else {
                continue;
            };
            let material = if m.flash > 0 || !leader {
                &armour.0[m.flash as usize]
            } else if matches!(part, Part::Body) && m.shielding() {
                &models.glints[0]
            } else if matches!(part, Part::Body) && m.kind == IronGiant && awakened {
                &models.glints[1]
            } else if matches!(part, Part::Arm(_)) && (matches!(m.windup, 1..=8) || m.slash > 6) {
                &models.glints[2]
            } else {
                &armour.0[0]
            };
            if paint.0 != *material {
                paint.0 = material.clone();
            }
            let handle = if awakened && matches!(part, Part::Body) {
                models.awakened[kind]
                    .as_ref()
                    .expect("missing field leader")
            } else if m.kind == Arbiter && matches!(part, Part::Body) && m.boss_phase() > 1 {
                &models.dials[usize::from(m.boss_phase() - 2)]
            } else if m.kind == Puppeteer && matches!(part, Part::Body) && m.boss_phase() > 1 {
                &models.bells[usize::from(m.boss_phase() - 2)]
            } else {
                &models.parts[kind][i]
            };
            if model.0 != *handle {
                model.0 = handle.clone();
            }
            if leader {
                t.set_if_neq(field::frontier::leader::pose(m, *part, walk, breathing));
                continue;
            }
            if let Some(pose) = field::frontier::pose(m, *part, walk, bob, lift, strike, flash) {
                t.set_if_neq(pose);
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
                t.set_if_neq(
                    Transform::from_translation(p)
                        .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll)),
                );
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
                t.set_if_neq(
                    Transform::from_translation(p).with_rotation(Quat::from_rotation_z(a)),
                );
                continue;
            }
            let (p, angle) = match *part {
                Part::Body => (
                    vec3(0., 0.465 + bob, 0.),
                    0.18 * flash + 0.16 * lift - 0.32 * strike,
                ),
                Part::Arm(s) => (
                    vec3(0., 0.99 + bob, s * 0.425),
                    if m.kind.base() == ReedBow && s > 0. {
                        -0.24 * (1. - lift) - 0.09 * walk + 0.21 * strike
                    } else if m.kind.base() == Claw {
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
            t.set_if_neq(
                Transform::from_translation(p).with_rotation(Quat::from_rotation_z(angle)),
            );
        }
    }
}

#[test]
fn shared_meshes_preserve_every_face_colour_normal_and_bounds() {
    use bevy::camera::primitives::MeshAabb;

    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Startup, spawn);
    app.update();
    let models = &app.world().resource::<ModelsByKind>().parts;
    let meshes = app.world().resource::<Assets<Mesh>>();
    assert_eq!(models.len(), Kind::FIELD.len() + 2);
    for (i, handles) in models.iter().enumerate() {
        let mut before = 0;
        let mut after = 0;
        for (part, handle) in PARTS.into_iter().zip(handles) {
            let source = if i < 2 {
                mesh(part, i == 1)
            } else {
                field::make(Kind::FIELD[i - 2], part)
            };
            let actual = meshes.get(handle).unwrap();
            assert_eq!(actual.primitive_topology(), source.primitive_topology());
            assert_eq!(actual.get_aabb(), source.get_aabb());
            let size = actual.get_vertex_buffer_size()
                + actual.get_index_buffer_bytes().map_or(0, |data| data.len());
            assert!(size <= source.get_vertex_buffer_size());
            before += source.count_vertices();
            after += actual.count_vertices();
            let expanded = actual.clone().with_duplicated_vertices();
            assert!(
                expanded.create_packed_vertex_buffer_data()
                    == source.create_packed_vertex_buffer_data(),
                "altered vertex data in model {i}"
            );
        }
        if i == Bandit as usize + 1 {
            assert!(after < before);
            eprintln!("bandit shared mesh vertices {before} -> {after}");
        }
    }
}

#[test]
fn shared_mesh_respects_existing_indices_and_the_u16_limit() {
    use bevy::mesh::{Indices, PrimitiveTopology};

    let triangle = Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![Vec3::ZERO, Vec3::X, Vec3::Z]);
    assert!(shared_mesh(triangle.clone()).indices().is_none());
    let indices = Indices::U32(vec![2, 1, 0]);
    let indexed = triangle.with_inserted_indices(indices.clone());
    assert_eq!(shared_mesh(indexed).indices(), Some(&indices));

    let limit = u16::MAX as usize;
    for distinct in [limit, limit + 1] {
        let points: Vec<_> = (0..2 * limit)
            .map(|i| [(i % distinct) as f32, 0., 0.])
            .collect();
        let source = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points);
        let model = shared_mesh(source);
        assert_eq!(model.count_vertices(), distinct);
        let indices = model.indices().unwrap();
        assert_eq!(matches!(indices, Indices::U16(_)), distinct == limit);
        assert!(indices.iter().eq((0..2 * limit).map(|i| i % distinct)));
    }
}

#[test]
fn capacity_counts_complete_living_models_from_the_current_camera_once() {
    use crate::{
        enemy::{Arena, Target},
        scene::Region,
        wild::{STATION, capacity},
    };
    use bevy::ecs::system::SystemState;

    let hero = Region::Chama.origin() + vec3(STATION.x, 0., STATION.y);
    let mut arena = capacity(1);
    let mut world = World::new();
    let guard = world
        .spawn((Guard(0), Transform::default(), Visibility::Visible))
        .id();
    let mut visible = VisibleEntities::default();
    let mut camera = Camera::default();
    camera.computed.clip_from_view = Mat4::IDENTITY;
    let mesh = TypeId::of::<Mesh3d>();
    let ids = PARTS.map(|part| {
        world
            .spawn((
                ChildOf(guard),
                part,
                Mesh3d::default(),
                Aabb::from_min_max(vec3(-0.2, -0.2, 0.2), vec3(0.2, 0.2, 0.6)),
                GlobalTransform::IDENTITY,
            ))
            .id()
    });
    let mut state = SystemState::<VisibleGuards>::new(&mut world);
    let mut measure = |w: &World, camera: &Camera, list: &VisibleEntities, arena: &Arena| {
        state
            .get(w)
            .unwrap()
            .count(camera, &GlobalTransform::IDENTITY, list, arena, hero)
    };
    for &part in &ids[..4] {
        visible.push(part, mesh);
    }
    visible.push(ids[0], mesh); // A duplicate body cannot replace a missing boot.
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
    visible.push(ids[4], mesh);
    assert_eq!(measure(&world, &camera, &visible, &arena), (1, 0));
    arena.wild.as_mut().unwrap().prepare(
        &mut arena.mobs,
        &[Target {
            id: crate::character::CharacterId(1),
            pos: hero,
            combat: &mut default(),
        }],
    );
    assert_eq!(measure(&world, &camera, &visible, &arena), (1, 1));
    // A sliver of the arm crosses the edge even though its pivot is inside.
    world
        .entity_mut(ids[1])
        .insert(GlobalTransform::from_translation(vec3(0.9, 0., 0.)));
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
    world.entity_mut(ids[1]).insert(GlobalTransform::IDENTITY);
    camera.is_active = false;
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
    camera.is_active = true;
    arena.mobs[0].hp = 0;
    assert_eq!(measure(&world, &camera, &visible, &arena), (0, 0));
}

#[test]
fn stationary_parts_stay_clean_and_reuse_tracks_motion_hit_and_species() {
    use crate::{
        scene::{Region::Chama, Scene},
        wild,
    };
    #[derive(Default, Resource)]
    struct Writes([usize; 4]);
    fn count(
        roots: Query<(), (With<Guard>, Changed<Transform>)>,
        parts: Query<(), (With<Part>, Changed<Transform>)>,
        meshes: Query<(), (With<Part>, Changed<Mesh3d>)>,
        paints: Query<(), (With<Part>, Changed<MeshMaterial3d<StandardMaterial>>)>,
        mut writes: ResMut<Writes>,
    ) {
        writes.0 = [
            roots.iter().count(),
            parts.iter().count(),
            meshes.iter().count(),
            paints.iter().count(),
        ];
    }
    let scene = Scene::Field(Chama);
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Time<Fixed>>()
        .init_resource::<Arenas>()
        .init_resource::<Writes>()
        .add_plugins(Models)
        .add_systems(Last, count);
    app.world_mut().spawn((
        LocalPlayer,
        Visit { scene, ..default() },
        Hero::field(Chama, wild::STATION),
    ));
    *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = wild::capacity(1);
    app.update();
    let check = |app: &mut App, expected: [usize; 4]| {
        app.update();
        assert_eq!(app.world().resource::<Writes>().0, expected);
    };
    check(&mut app, [0; 4]);
    {
        let mut scenes = app.world_mut().resource_mut::<Arenas>();
        let m = &mut scenes.get_mut(scene).mobs[0];
        m.pos.x += 0.1;
        m.previous = m.pos;
    }
    check(&mut app, [1, 0, 0, 0]);
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].flash = 10;
    check(&mut app, [0, 1, 0, 5]);
    check(&mut app, [0; 4]);
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].kind = Wolf;
    check(&mut app, [0, 5, 5, 0]);
    app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].flash = 0;
    check(&mut app, [0, 1, 0, 5]);
}
