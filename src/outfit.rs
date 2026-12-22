//! Removable, joint-local armour and light for Kestrel. The exported grip,
//! lacquered handle and two hands stay in their original coordinate system.
use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    inventory::{Bag, Product},
    progression::Progress,
};
use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;

const GUARD: f32 = 0.316;
const TIP: f32 = 1.61;
const INK: u32 = 0x121a33;
const GOLD: u32 = 0xffab33;
const JADE: u32 = 0x098f94;

// tools/bake-kestrel.py has a plunge contact key for every second look.
// Intermediate looks sample halfway between the neighbouring keys.
pub fn tip(look: u16) -> f32 {
    TIP * (1. + 0.0095 * f32::from(look))
}

fn blade_transform(look: u16) -> Transform {
    let t = f32::from(look) / 40.;
    let x = (tip(look) - GUARD) / (TIP - GUARD);
    Transform::from_scale(vec3(x, 1. + 0.26 * t, 1. + 0.45 * t))
        .with_translation(Vec3::X * (GUARD * (1. - x)))
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Slot {
    Hat,
    Arm(f32),
    Wrist,
    Chest,
    Waist,
    Coat,
    Shin,
    Sword,
    Blade,
    Ornament,
    Aura,
}

pub fn bind(cmd: &mut Commands, entity: Entity, name: &str) {
    bind_slot(cmd, entity, name, None);
}

pub(crate) fn bind_preview(cmd: &mut Commands, entity: Entity, name: &str, layer: &RenderLayers) {
    bind_slot(cmd, entity, name, Some(layer));
}

fn bind_slot(cmd: &mut Commands, entity: Entity, name: &str, layer: Option<&RenderLayers>) {
    use Slot::*;
    let slot = match name {
        "Hat" => Hat,
        "ArmL" => Arm(-1.),
        "ArmR" => Arm(1.),
        "WristL" | "WristR" => Wrist,
        "Chest" => Chest,
        "Pelvis" => Waist,
        "Coat" => Coat,
        "ShinL" | "ShinR" => Shin,
        joint if joint == crate::character::School::Swordsman.definition().sword => {
            // RenderLayers do not propagate through ChildOf. Preserve the
            // model's layer on each socket for future equipment changes.
            let mut attach = |parent, slot: Slot| {
                let mut child = cmd.spawn((
                    slot,
                    ChildOf(parent),
                    Transform::default(),
                    Visibility::Inherited,
                ));
                if let Some(layer) = layer {
                    child.insert(layer.clone());
                }
                child.id()
            };
            let blade = attach(entity, Blade);
            attach(blade, Ornament);
            attach(blade, Aura);
            cmd.entity(blade).insert(Name::new(
                crate::character::School::Swordsman.definition().blade,
            ));
            Sword
        }
        _ => return,
    };
    cmd.entity(entity).insert(slot);
}

fn blade_part(name: &str) -> bool {
    matches!(
        name,
        "Sword_edge"
            | "Sword_steel"
            | "Sword_spine"
            | "Sword_sun"
            | "Sword_eclipse"
            | "Sword_spark"
            | "Sword_ray"
            | "Sword_star"
    )
}

#[derive(Component)]
struct Worn {
    step: u16,
    tassel: bool,
    extras: Vec<Entity>,
}

pub fn install(app: &mut App) {
    app.add_systems(Update, (equip, drift).chain());
}

fn equip(
    mut cmd: Commands,
    player: Single<(&Progress, &Bag), With<LocalPlayer>>,
    mut slots: Query<(
        Entity,
        &Slot,
        &mut Transform,
        Option<&ChildOf>,
        Option<&Worn>,
        Option<&RenderLayers>,
    )>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut enamel: Local<Option<Handle<StandardMaterial>>>,
) {
    let (progress, bag) = player.into_inner();
    for (id, &slot, mut transform, parent, old, layer) in &mut slots {
        let step = if slot == Slot::Aura {
            u16::from(progress.glow())
        } else {
            progress.look()
        };
        let tassel = slot == Slot::Sword && bag.unlocked.contains(&Product::Tassel);
        if old.is_some_and(|o| (o.step, o.tassel) == (step, tassel)) {
            continue;
        }
        if slot == Slot::Blade {
            // The source exports the blade and the hilt as siblings. Only
            // reparent rigid blade pieces, and only once per model instance.
            if old.is_none() {
                let sword = parent.unwrap().parent();
                for child in children.get(sword).unwrap().iter() {
                    if names.get(child).is_ok_and(|n| blade_part(n)) {
                        cmd.entity(child).insert(ChildOf(id));
                    }
                }
            }
            *transform = blade_transform(step);
        }
        if let Some(old) = old {
            for &child in &old.extras {
                cmd.entity(child).despawn();
            }
        }
        let mut extras = Vec::new();
        if slot == Slot::Aura && step > 0 {
            let glow = step as u8;
            let mat = materials.add(StandardMaterial {
                base_color: Color::srgba(1., 1., 1., 0.48 + 0.022 * f32::from(glow)),
                unlit: true,
                cull_mode: None,
                alpha_mode: AlphaMode::Add,
                ..default()
            });
            for (i, mesh) in light(glow).into_iter().enumerate() {
                if mesh.count_vertices() == 0 {
                    continue;
                }
                let mut entity = cmd.spawn((
                    ChildOf(id),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(mat.clone()),
                    NotShadowCaster,
                ));
                if i == 1 {
                    entity.insert(Drift(glow));
                }
                extras.push(entity.id());
            }
        } else if slot != Slot::Aura && (step > 0 || tassel) {
            let mesh = gear(slot, step, tassel);
            if mesh.count_vertices() > 0 {
                let mat = enamel.get_or_insert_with(|| {
                    materials.add(StandardMaterial {
                        perceptual_roughness: 0.52,
                        metallic: 0.13,
                        ..default()
                    })
                });
                let mut entity = cmd.spawn((
                    ChildOf(id),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(mat.clone()),
                ));
                if slot == Slot::Ornament {
                    entity.insert(Drift(0));
                }
                extras.push(entity.id());
            }
        }
        if let Some(layer) = layer {
            for &child in &extras {
                cmd.entity(child).insert(layer.clone());
            }
        }
        cmd.entity(id).insert(Worn {
            step,
            tassel,
            extras,
        });
    }
}

// Short closed, eight-sided plates. Local +Y follows the limb toward the body.
fn band(m: &mut Stonework, p: Vec3, r: Vec2, height: f32, taper: f32, color: u32) {
    let ring = |s: f32, y: f32| -> [Vec3; 8] {
        std::array::from_fn(|i| {
            p + polar((i as f32 + 0.5) * TAU / 8.) * vec3(r.x, 0., r.y) * s + Vec3::Y * y
        })
    };
    let b = ring(1., -height * 0.5);
    let t = ring(taper, height * 0.5);
    for i in 0..8 {
        let j = (i + 1) % 8;
        m.quad([b[i], t[i], t[j], b[j]], 1., color);
    }
    for i in [1, 3, 5] {
        m.quad([b[0], b[i], b[i + 1], b[i + 2]], 1., color);
        m.quad([t[0], t[i], t[i + 1], t[i + 2]], -1., color);
    }
}

fn plate(m: &mut Stonework, points: [Vec3; 4], normal: Vec3, color: u32) {
    let front = points.map(|p| p + normal);
    let back = points.map(|p| p - normal);
    let [a, b, c, _] = points;
    let sign = (b - a).cross(c - a).dot(normal);
    m.quad(front, sign, color);
    m.quad(back, -sign, color);
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.quad([back[i], back[j], front[j], front[i]], sign, color);
    }
}

fn gem(m: &mut Stonework, p: Vec3, x: Vec3, y: Vec3, color: u32) {
    plate(
        m,
        [p + x, p + y, p - x, p - y],
        x.cross(y).normalize() * 0.009,
        color,
    );
}

// Themes from the ten twenty-level bands. Each band has four silhouettes.
// Dark base, primary shell, edging. Keep the scarf and teal coat uncovered.
const THEMES: [(u32, u32, u32); 10] = [
    (0x1d1d36, 0x0d5263, 0x6befe1),
    (0x382035, 0x864936, 0xf4bd68),
    (0x352535, 0xa35f2f, 0xffce64),
    (INK, 0x364067, 0x74deeb),
    (0x0f1328, 0x25253d, GOLD),
    (INK, 0x13758c, GOLD),
    (0x0d2541, 0x087976, 0x9effcd),
    (INK, 0x385276, 0xffbd51),
    (0x0d354a, 0x0c8a87, 0xffce54),
    (INK, 0x13758c, 0xffde6b),
];

fn gear(slot: Slot, step: u16, tassel: bool) -> Mesh {
    use Slot::*;
    let mut m = Stonework::default();
    let t = f32::from(step) / 40.;
    let phase = step.saturating_sub(1) % 4;
    let (base, shell, rim) = THEMES[usize::from(step.saturating_sub(1) / 4)];
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    match slot {
        Hat => {
            let r = Vec2::splat(0.09 + 0.04 * t);
            band(&mut m, y * 0.237, r, 0.022, 0.9, rim);
            if step >= 9 {
                band(&mut m, y * 0.253, r * 0.85, 0.034, 0.52, shell);
            }
            if step >= 21 {
                for i in 0..=phase {
                    let h = 0.074 + 0.033 * f32::from(i);
                    // Follow the original 0.505 -> 0.081 m canopy slope.
                    // Keep gold on the two edges and dark enamel in between.
                    let r = 0.404 - 1.99 * (h - 0.074);
                    let tint = [rim, 0x114152, base, rim][usize::from(i)];
                    band(&mut m, y * h, Vec2::splat(r), 0.012, 0.95, tint);
                }
            }
        }
        Arm(side) => {
            let p = z * side * (0.014 + t * 0.035);
            let r = Vec2::new(0.164 + 0.052 * t, 0.167 + 0.05 * t);
            if step >= 5 {
                band(&mut m, p + y * 0.027, r, 0.142, 0.69, shell);
            }
            // Different piping on the upper surface is visible even through
            // the first four light-armour changes from the overhead camera.
            for i in 0..=phase {
                let at = p - x * (0.087 - 0.058 * f32::from(i));
                let top = y * (0.102 - 0.002 * f32::from(i % 3));
                let reach = z * side * (0.071 + t * 0.04);
                gem(
                    &mut m,
                    at + top,
                    x * 0.026,
                    reach,
                    if i == 0 { rim } else { shell },
                );
            }
            let count = 1 + step / 13;
            for i in 0..count {
                let offset = p - y * (0.119 + 0.038 * f32::from(i));
                let size = r * (1. - f32::from(i) * 0.055);
                band(&mut m, offset + y * 0.043, size, 0.083, 0.94, base);
                band(&mut m, offset, size * 1.014, 0.022, 0.98, rim);
            }
            let badge = p + z * side * r.y * 0.94 - y * 0.058;
            gem(
                &mut m,
                badge,
                x * (0.048 + t * 0.04),
                y * (0.058 + t * 0.04),
                rim,
            );
            gem(&mut m, badge + z * side * 0.012, x * 0.034, y * 0.044, JADE);
            if step >= 21 {
                // Swept crest, under the scarf and clear of the elbows.
                for i in 0..=phase {
                    let q = p + z * side * (0.136 + t * 0.043) - y * 0.045 * f32::from(i);
                    let end = q - x * (0.12 + 0.11 * t) + y * 0.107;
                    plate(
                        &mut m,
                        [q + x * 0.04, end, end - y * 0.041 + x * 0.1, q - y * 0.054],
                        z * 0.025,
                        if i == 0 { rim } else { shell },
                    );
                }
            }
        }
        Wrist | Shin if step >= if slot == Shin { 9 } else { 5 } => {
            let shin = slot == Shin;
            let r = Vec2::splat((if shin { 0.119 } else { 0.099 }) + t * 0.021);
            let h = 0.066 + t * 0.079;
            let p = -y * 0.201;
            band(&mut m, p, r * 0.91, h * 2., 1.15, base);
            band(&mut m, p + y * 0.021, r, h * 1.48, 1.07, shell);
            for s in [-1., 1.] {
                band(&mut m, p + y * h * s, r * (1. + 0.08 * s), 0.022, 1., rim);
            }
            gem(&mut m, p + x * r.x, y * h * 0.85, z * 0.042, rim);
        }
        Chest if step >= 5 => {
            let rows = 1 + step / 12;
            for i in 0..rows {
                let h = 0.398 - 0.064 * f32::from(i);
                let size = vec2(0.22, 0.257) * (1. + t * 0.1 - f32::from(i) * 0.044);
                band(
                    &mut m,
                    y * h,
                    size,
                    0.079,
                    0.96,
                    if i % 2 == 0 { base } else { shell },
                );
                band(&mut m, y * (h - 0.036), size * 1.01, 0.012, 1., rim);
            }
        }
        Waist if step >= 13 => {
            band(&mut m, -y * 0.045, vec2(0.263, 0.312), 0.153, 0.76, base);
            band(&mut m, -y * 0.119, vec2(0.268, 0.316), 0.019, 1., rim);
            for i in 0..8 {
                let d = polar(i as f32 * TAU / 8.);
                let c = vec3(d.x * 0.229, -0.069, d.z * 0.268);
                gem(
                    &mut m,
                    c,
                    d.cross(y) * 0.047,
                    (y - d * 0.46) * (0.057 + t * 0.046),
                    shell,
                );
            }
        }
        Coat if step >= 25 => {
            for depth in [0.035, -0.392] {
                let p = z * depth;
                let end = p - x * (0.41 + 0.22 * t) - y * 0.405;
                plate(
                    &mut m,
                    [p, p - x * 0.151, end, end + x * 0.29 + y * 0.109],
                    z * 0.038,
                    shell,
                );
                plate(
                    &mut m,
                    [p - x * 0.15, p - x * 0.117, end + x * 0.041, end],
                    z * 0.043,
                    rim,
                );
            }
        }
        Sword => {
            if tassel {
                gem(&mut m, -x * 0.366, x * 0.059, z * 0.061, GOLD);
                for s in [-1., 1.] {
                    gem(
                        &mut m,
                        -x * 0.469 + z * s * 0.035,
                        x * 0.106 - z * s * 0.032,
                        z * 0.037,
                        0x3c61c4,
                    );
                }
            }
            if step >= 9 {
                for s in [-1., 1.] {
                    let foot = x * 0.32 + z * s * 0.113;
                    let end = x * (0.422 + 0.18 * t) + z * s * (0.24 + 0.156 * t);
                    plate(
                        &mut m,
                        [foot, end, end - z * s * 0.108, foot + x * 0.063],
                        y * 0.066,
                        rim,
                    );
                    plate(
                        &mut m,
                        [
                            foot,
                            end - x * 0.026 - z * s * 0.042,
                            end - x * 0.032 - z * s * 0.086,
                            foot + x * 0.045,
                        ],
                        y * 0.072,
                        shell,
                    );
                }
            }
        }
        Ornament if step >= 29 => {
            // Small opposing sword leaves move with the weapon, inside the
            // quillons' silhouette. They retain the set's non-emissive paint.
            for s in [-1., 1.] {
                let q = x * 0.688 + z * 0.194 * s;
                gem(&mut m, q, x * 0.148 - z * 0.018 * s, z * 0.024, rim);
                if step >= 33 {
                    gem(
                        &mut m,
                        q + x * 0.268,
                        x * 0.112 - z * 0.024 * s,
                        z * 0.019,
                        JADE,
                    );
                }
                if step >= 37 {
                    gem(
                        &mut m,
                        q + x * 0.454 - z * 0.019 * s,
                        x * 0.064,
                        z * 0.022,
                        rim,
                    );
                }
            }
        }
        Blade => {
            for s in [-1., 1.] {
                for i in 0..=phase {
                    let p = x * (0.752 + f32::from(i) * 0.133) + z * s * 0.052;
                    let d = x * 0.065 - z * s * 0.026;
                    plate(
                        &mut m,
                        [p - d, p - z * 0.015, p + d, p + z * 0.015],
                        y * 0.052,
                        rim,
                    );
                }
                if step >= 17 {
                    let a = x * 0.492 + z * s * 0.109;
                    let b = x * 1.29 + z * s * 0.068;
                    plate(
                        &mut m,
                        [a, b, b - x * 0.131 - z * s * 0.01, a - z * s * 0.018],
                        y * 0.05,
                        shell,
                    );
                }
            }
        }
        _ => {}
    }
    m.finish()
}

// A narrow strip just inside each bevel leaves the white cutting edge readable.
// The second, drifting layer uses blade-space coordinates, never a ground halo.
const LIGHT: [u32; 20] = [
    0xf2ffff, 0xdcf4ff, 0x78ceff, 0x348eff, 0x1bfdcf, 0x25f9a0, 0x81d9ff, 0x3296ff, 0xb05bff,
    0x972aff, 0xd531ff, 0xff183e, 0xff3621, 0xff7a19, 0xffcc2d, 0xffeb5e, 0x355cff, 0x6074ff,
    0xffe7a6, 0xfffbce,
];

fn light(glow: u8) -> [Mesh; 2] {
    let mut edge = Stonework::default();
    let mut sparks = Stonework::default();
    let color = LIGHT[usize::from(glow - 1)];
    let width = 0.007 + f32::from(glow) * 0.0011;
    for side in [-1., 1.] {
        let z = Vec3::Z * side;
        let x = Vec3::X;
        for face in [-1., 1.] {
            let y = Vec3::Y * face;
            let a = x * 0.461 + y * 0.051 + z * 0.109;
            let b = x * 1.34 + y * 0.048 + z * 0.079;
            let w = z * width;
            edge.quad([a, b, b - w, a - w], 1., color);
            let end = x * 1.554 + y * 0.026 + z * 0.02;
            edge.quad([b, end, end - w * 0.32, b - w], 1., color);
            let count = match glow {
                1 | 2 => 0,
                3..=6 | 12 => 3,
                16 | 20 => 4,
                _ => 6,
            };
            for i in 0..count {
                let p = x * (0.508 + 0.856 * i as f32 / count as f32)
                    + y * 0.078
                    + z * (0.16 - i as f32 * 0.006);
                let mark = if i % 2 == 0 || glow < 14 {
                    color
                } else {
                    0xfffce2
                };
                match glow {
                    7 | 17 | 18 => {
                        let size = if glow == 7 { 0.017 } else { 0.031 };
                        gem(&mut sparks, p, x * size, z * size * 0.45, mark);
                        if glow > 7 {
                            gem(&mut sparks, p, z * size, x * size * 0.45, 0xbfdcff);
                        }
                    }
                    8 | 10 => {
                        let a = p + z * (0.036 * ((i % 2) as f32 - 0.5));
                        let b = p + x * 0.15 - z * (0.036 * ((i % 2) as f32 - 0.5));
                        sparks.quad([a, b, b - z * 0.014, a - z * 0.014], 1., color);
                    }
                    11 | 13 | 14 | 19 => {
                        let h = if i % 2 == 0 { 0.068 } else { 0.037 };
                        gem(&mut sparks, p, x * 0.079 + z * h, x * 0.038, mark);
                    }
                    16 | 20 => {
                        let q = p + z * 0.039;
                        gem(&mut sparks, q, x * 0.045, z * 0.042, mark);
                        gem(&mut sparks, q + y * 0.018, x * 0.078, z * 0.009, 0xffffd8);
                    }
                    _ => gem(&mut sparks, p - z * 0.045, x * 0.105, z * 0.014, mark),
                }
            }
        }
    }
    [edge.finish(), sparks.finish()]
}

#[derive(Component)]
struct Drift(u8);

fn drift(time: Res<Time>, mut lights: Query<(&Drift, &mut Transform)>) {
    for (&Drift(glow), mut tr) in &mut lights {
        let a = time.elapsed_secs() * (2.1 + f32::from(glow) * 0.17);
        tr.translation.x = a.sin() * 0.047;
        tr.scale.z = 1. + a.cos() * 0.089;
        if matches!(glow, 10 | 16 | 18 | 20) {
            tr.rotation = Quat::from_rotation_x(a * 0.52);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_matches_live_gear_but_keeps_its_own_render_layer() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Update, equip);
        let player = app
            .world_mut()
            .spawn((LocalPlayer, Progress::default(), Bag::default()))
            .id();
        let layer = RenderLayers::layer(3);
        let models = [false, true].map(|preview| {
            let mut cmd = app.world_mut().commands();
            ["Chest", "Sword"].map(|name| {
                let id = cmd.spawn(Transform::default()).id();
                if preview {
                    cmd.entity(id).insert(layer.clone());
                    bind_preview(&mut cmd, id, name, &layer);
                } else {
                    bind(&mut cmd, id, name);
                }
                id
            })
        });
        app.world_mut().flush();
        for (level, enhancement, tassel, expected) in [
            (1, 0, false, 0),
            (1, 15, true, 3),
            (200, 100, true, 6),
            (200, 0, false, 4),
            (1, 0, false, 0),
        ] {
            let world = app.world_mut();
            *world.get_mut::<Progress>(player).unwrap() = Progress {
                level,
                enhancement,
                ..default()
            };
            world.get_mut::<Bag>(player).unwrap().unlocked =
                tassel.then_some(Product::Tassel).into_iter().collect();
            app.update();

            let w = app.world();
            let child = |parent, slot| {
                w.get::<Children>(parent)
                    .unwrap()
                    .iter()
                    .find(|&id| w.get::<Slot>(id) == Some(&slot))
                    .unwrap()
            };
            let [live, preview] = models.map(|[chest, sword]| {
                let blade = child(sword, Slot::Blade);
                [
                    chest,
                    sword,
                    blade,
                    child(blade, Slot::Ornament),
                    child(blade, Slot::Aura),
                ]
            });
            let meshes = w.resource::<Assets<Mesh>>();
            let materials = w.resource::<Assets<StandardMaterial>>();
            let mut count = 0;
            for (a, b) in live.into_iter().zip(preview) {
                assert_eq!(w.get::<RenderLayers>(a), None);
                assert_eq!(w.get::<RenderLayers>(b), Some(&layer));
                assert_eq!(w.get::<Transform>(a), w.get::<Transform>(b));
                let [left, right] = [a, b].map(|id| &w.get::<Worn>(id).unwrap().extras);
                assert_eq!(left.len(), right.len());
                count += left.len();
                for (&x, &y) in left.iter().zip(right) {
                    assert_eq!(w.get::<RenderLayers>(x), None);
                    assert_eq!(w.get::<RenderLayers>(y), Some(&layer));
                    let mesh = |id| meshes.get(&w.get::<Mesh3d>(id).unwrap().0).unwrap();
                    let material = |id| {
                        materials
                            .get(&w.get::<MeshMaterial3d<StandardMaterial>>(id).unwrap().0)
                            .unwrap()
                    };
                    assert_eq!(mesh(x), mesh(y));
                    assert_eq!(material(x).base_color, material(y).base_color);
                    assert_eq!(material(x).alpha_mode, material(y).alpha_mode);
                    assert_eq!(
                        w.get::<Drift>(x).map(|d| d.0),
                        w.get::<Drift>(y).map(|d| d.0)
                    );
                }
            }
            assert_eq!(count, expected);
        }
    }

    #[test]
    fn every_blade_grows_only_beyond_the_guard() {
        for step in 0..=40 {
            let tr = blade_transform(step);
            assert!((tr.transform_point(Vec3::X * GUARD).x - GUARD).abs() < 1e-6);
            assert!((tr.transform_point(Vec3::X * TIP).x - tip(step)).abs() < 1e-6);
            if step > 0 {
                assert!(tip(step) > tip(step - 1));
                assert!(gear(Slot::Arm(1.), step, false).count_vertices() > 0);
                assert!(gear(Slot::Blade, step, false).count_vertices() > 0);
            }
        }
        assert_eq!(blade_transform(0), Transform::default());
        assert!((tip(40) - 2.2218).abs() < 1e-6);
    }

    #[test]
    fn blade_material_changes_never_scale_the_handle_or_replace_the_sword() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Update, equip);
        let player = app
            .world_mut()
            .spawn((LocalPlayer, Progress::default(), Bag::default()))
            .id();
        let sword = app
            .world_mut()
            .spawn((Slot::Sword, Transform::default()))
            .id();
        let grip = app
            .world_mut()
            .spawn((Name::new("Sword_grip"), ChildOf(sword)))
            .id();
        let edge = app
            .world_mut()
            .spawn((Name::new("Sword_edge"), ChildOf(sword)))
            .id();
        let blade = app
            .world_mut()
            .spawn((Slot::Blade, ChildOf(sword), Transform::default()))
            .id();
        let aura = app
            .world_mut()
            .spawn((Slot::Aura, ChildOf(blade), Transform::default()))
            .id();
        app.update();
        for i in 0..=20 {
            let mut p = app.world_mut().get_mut::<Progress>(player).unwrap();
            p.level = 100;
            p.enhancement = i * 5;
            app.update();
            let w = app.world();
            assert_eq!(w.get::<ChildOf>(grip).unwrap().parent(), sword);
            assert_eq!(w.get::<ChildOf>(edge).unwrap().parent(), blade);
            assert_eq!(*w.get::<Transform>(blade).unwrap(), blade_transform(20));
            assert_eq!(
                w.get::<Worn>(aura).unwrap().extras.len(),
                usize::from(i > 0) + usize::from(i > 2)
            );
        }
        let mut p = app.world_mut().get_mut::<Progress>(player).unwrap();
        p.enhancement = 0;
        p.level = 1;
        app.update();
        for id in [sword, blade, aura] {
            assert!(app.world().get::<Worn>(id).unwrap().extras.is_empty());
        }
    }
}
