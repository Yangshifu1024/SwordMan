//! Articulated archer rig in local +X. Bowstring, nock and forearms share
//! coordinates. The world uses the same pose as the character sheet.
use crate::{
    character::{LocalPlayer, School},
    court::geometry::Stonework,
    movement::Hero,
    multiplayer::Other,
    progression::Progress,
    scene::Arenas,
    town::Visit,
    view::Kestrel,
};
use bevy::{camera::visibility::NoFrustumCulling, prelude::*};

const INK: u32 = 0x151833;
const INDIGO: u32 = 0x364676;
const WHITE: u32 = 0xe5fbff;
const GOLD: u32 = 0xffc35c;
const TEAL: u32 = 0x1196a3;
const WOOD: u32 = 0x944728;
const SKIN: u32 = 0xf8bc87;

pub fn install(app: &mut App) {
    app.add_systems(Update, (dress, flights));
}

#[derive(Component)]
struct ArcherBody;
#[derive(Component)]
struct Replaced;
#[derive(Component)]
struct FlightMesh;

// Polygonal frusta oriented along arbitrary joint axes.
fn limb(s: &mut Stonework, a: Vec3, b: Vec3, r: f32, t: f32, color: u32) {
    let axis = (b - a).normalize_or(Vec3::Y);
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let radial = |i: i32| {
        let (sin, cos) = (std::f32::consts::TAU * i as f32 / 6.).sin_cos();
        u * cos + v * sin
    };
    for i in 0..6 {
        let l = radial(i);
        let h = radial(i + 1);
        s.quad([a + l * r, a + h * r, b + h * t, b + l * t], 1., color);
    }
}

fn shaft(s: &mut Stonework, tip: Vec3, d: Vec3, color: u32) {
    limb(s, tip - d * 0.85, tip, 0.021, 0.017, color);
    limb(s, tip - d * 0.14, tip, 0.068, 0.005, GOLD);
    limb(s, tip - d * 0.86, tip - d * 0.66, 0.058, 0.018, WHITE);
}

pub(crate) fn body(h: &Hero, p: &Progress) -> Mesh {
    let mut s = Stonework::default();
    let phase = h.stride_at(1.) * 4.;
    let draw = h.combat.bow.as_ref().and_then(|b| b.draw);
    let tension = draw.map_or(0., |d| {
        if d.fired {
            0.
        } else {
            (d.age(h.combat.tick) as f32 / 5.).min(1.)
        }
    });
    let bob = if h.running() {
        0.036 * phase.sin().abs()
    } else {
        0.
    };
    let hips = Vec3::Y * (0.71 + bob);
    let chest = hips + Vec3::Y * 0.43;
    for side in [-1., 1.] {
        let leg = hips + Vec3::Z * side * 0.115;
        let step = if h.running() {
            phase.sin() * 0.25 * side
        } else {
            0.09 * side
        };
        let foot = vec3(
            step,
            0.1 + if h.running() {
                (phase.cos() * side).max(0.) * 0.18
            } else {
                0.
            },
            0.16 * side,
        );
        let knee = foot.lerp(leg, 0.52) + Vec3::X * 0.055;
        limb(&mut s, leg, knee, 0.13, 0.1, INDIGO);
        limb(&mut s, knee, foot, 0.103, 0.078, INK);
        s.block(foot + Vec3::X * 0.038, vec3(0.27, 0.15, 0.175), INK);
        limb(
            &mut s,
            leg,
            leg + vec3(-0.23, -0.29, 0.094 * side),
            0.135,
            0.095,
            TEAL,
        );
    }
    s.taper(hips, chest + Vec3::Y * 0.07, 0.175, 0.25, 8, INDIGO);
    s.taper(hips - Vec3::Y * 0.12, hips, 0.28, 0.18, 8, INDIGO);
    s.taper(hips, hips + Vec3::Y * 0.085, 0.2, 0.205, 8, 0xc4382e);
    s.block(hips + vec3(0.2, 0.047, 0.), vec3(0.05, 0.075, 0.09), GOLD);
    s.taper(chest, chest + Vec3::Y * 0.11, 0.265, 0.17, 8, TEAL);
    let face = chest + Vec3::Y * 0.31;
    s.taper(
        face - Vec3::Y * 0.18,
        face + Vec3::Y * 0.12,
        0.152,
        0.235,
        8,
        SKIN,
    );
    s.taper(
        face + Vec3::Y * 0.045,
        face + Vec3::Y * 0.24,
        0.254,
        0.144,
        8,
        INK,
    );
    s.taper(
        face + Vec3::Y * 0.12,
        face + Vec3::Y * 0.17,
        0.23,
        0.205,
        8,
        TEAL,
    );
    limb(
        &mut s,
        face + vec3(-0.13, 0.18, 0.),
        face + vec3(-0.28, 0.31, 0.),
        0.095,
        0.085,
        INK,
    );
    for side in [-1., 1.] {
        s.block(
            face + vec3(0.19, -0.018, side * 0.079),
            vec3(0.024, 0.047, 0.036),
            INK,
        );
    }
    let quiver = chest + vec3(-0.24, 0.23, 0.24);
    limb(
        &mut s,
        hips + vec3(-0.19, 0., -0.16),
        quiver,
        0.092,
        0.14,
        WOOD,
    );
    limb(&mut s, quiver - Vec3::Y * 0.045, quiver, 0.148, 0.148, GOLD);
    for i in -1..=1 {
        let tail = quiver + vec3(i as f32 * 0.08, 0.29 + i as f32 * 0.045, 0.16);
        limb(&mut s, quiver, tail, 0.018, 0.018, WOOD);
        limb(
            &mut s,
            tail - vec3(0., 0.15, 0.08),
            tail,
            0.03,
            0.057,
            WHITE,
        );
    }
    let grip = chest + vec3(0.55, -0.09 + 0.12 * tension, -0.12);
    let nock = grip + vec3(-0.235 - 0.43 * tension, 0., -0.015);
    for (side, hand) in [(-1., grip), (1., nock)] {
        let shoulder = chest + Vec3::Z * 0.218 * side;
        let elbow = shoulder.lerp(hand, 0.52)
            + if side > 0. {
                vec3(-0.15 * tension, -0.14 + 0.18 * tension, 0.195)
            } else {
                vec3(0., -0.11 + 0.08 * tension, -0.07)
            };
        limb(&mut s, shoulder, elbow, 0.11, 0.082, INDIGO);
        limb(&mut s, elbow, hand, 0.088, 0.053, WOOD);
        s.block(hand, Vec3::splat(0.114), SKIN);
    }
    for sign in [-1., 1.] {
        let a = grip + vec3(0.095, 0.36 * sign, 0.);
        let b = grip + vec3(-0.115 - 0.12 * tension, 0.73 * sign, 0.);
        let tip = b + vec3(0.042, 0.105 * sign, 0.);
        limb(&mut s, grip, a, 0.05, 0.044, WOOD);
        limb(&mut s, a, b, 0.044, 0.027, WOOD);
        limb(&mut s, b, tip, 0.038, 0.02, GOLD);
        limb(&mut s, tip, nock, 0.009, 0.009, WHITE);
    }
    if draw.is_some_and(|d| !d.fired) {
        shaft(&mut s, nock + Vec3::X * 0.85, Vec3::X, WHITE);
    }
    let _ = p;
    s.finish()
}

fn dress(
    mut cmd: Commands,
    local: Single<(&Hero, &Progress), With<LocalPlayer>>,
    roots: Query<(Entity, &Children, Option<&Other>), With<Kestrel>>,
    parts: Query<&Mesh3d, With<ArcherBody>>,
    hidden: Query<(), With<Replaced>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, children, other) in &roots {
        let (h, p) = other.map_or(*local, |o| (&o.hero, &o.progress));
        let archer = p.school == School::Archer;
        let mut found = false;
        for e in children.iter() {
            if let Ok(mesh) = parts.get(e) {
                found = true;
                if !archer {
                    cmd.entity(e).despawn();
                } else if let Some(mut asset) = meshes.get_mut(&mesh.0) {
                    *asset = body(h, p);
                }
            } else if archer && !hidden.contains(e) {
                cmd.entity(e).insert((Replaced, Visibility::Hidden));
            } else if !archer && hidden.contains(e) {
                cmd.entity(e)
                    .remove::<Replaced>()
                    .insert(Visibility::Inherited);
            }
        }
        if archer && !found {
            cmd.spawn((
                ArcherBody,
                ChildOf(entity),
                Mesh3d(meshes.add(body(h, p))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    perceptual_roughness: 0.78,
                    cull_mode: None,
                    ..default()
                })),
            ));
        }
    }
}

fn flights(
    mut cmd: Commands,
    local: Single<(&Visit, &Hero), With<LocalPlayer>>,
    arenas: Res<Arenas>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    current: Query<(Entity, &Mesh3d), With<FlightMesh>>,
) {
    let (v, h) = *local;
    let arena = arenas.get(v.scene);
    let mut s = Stonework::default();
    let mut active = false;
    for f in &arena.pictures {
        shaft(
            &mut s,
            f.position(),
            f.direction(),
            if f.5 { 0x77ffff } else { WHITE },
        );
        active = true;
    }
    for arrow in &arena.arrows {
        shaft(&mut s, arrow.pos, arrow.direction, WHITE);
        active = true;
    }
    if let Some(b) = &h.combat.bow
        && b.draw.is_some()
        && let Some(mob) = arena
            .mobs
            .iter()
            .find(|m| Some(m.id()) == b.target && m.hp > 0)
    {
        s.ring(mob.pos + Vec3::Y * 0.065, 0.55, 0.066, 20, 0x77ffff);
        active = true;
    }
    if let Ok((id, mesh)) = current.single() {
        if !active {
            cmd.entity(id).despawn();
        } else if let Some(mut asset) = meshes.get_mut(&mesh.0) {
            *asset = s.finish();
        }
    } else if active {
        cmd.spawn((
            FlightMesh,
            NoFrustumCulling,
            Mesh3d(meshes.add(s.finish())),
            MeshMaterial3d(materials.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                ..default()
            })),
        ));
    }
}
