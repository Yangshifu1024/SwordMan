//! Removable, joint-local armour and light for Kestrel. The exported grip,
//! lacquered handle and two hands stay in their original coordinate system.
mod gear;
mod light;
#[cfg(test)]
mod tests;

use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    inventory::{Bag, Product},
    progression::Progress,
};
use bevy::{camera::visibility::RenderLayers, light::NotShadowCaster, prelude::*};
use gear::gear;
use light::light;
use std::{collections::HashMap, f32::consts::TAU};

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

#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Slot {
    Hat,
    Arm(i8),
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
        "ArmL" => Arm(-1),
        "ArmR" => Arm(1),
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

// Generate only steps actually worn. Geometry and materials are immutable and
// shared even when the character sheet is rebuilt. Transforms, render layers
// and animated entities belong to the individual rig.
#[derive(Default)]
struct Wardrobe {
    pieces: HashMap<(Slot, u16, bool), Vec<Piece>>,
    enamel: Option<Handle<StandardMaterial>>,
}

struct Piece {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    drift: Option<u8>,
}

impl Wardrobe {
    fn parts(
        &mut self,
        slot: Slot,
        step: u16,
        tassel: bool,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> &[Piece] {
        let Self { pieces, enamel } = self;
        pieces.entry((slot, step, tassel)).or_insert_with(|| {
            let mut pieces = Vec::new();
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
                    if mesh.count_vertices() != 0 {
                        pieces.push(Piece {
                            mesh: meshes.add(mesh),
                            material: mat.clone(),
                            drift: (i == 1).then_some(glow),
                        });
                    }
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
                    pieces.push(Piece {
                        mesh: meshes.add(mesh),
                        material: mat.clone(),
                        drift: (slot == Slot::Ornament).then_some(0),
                    });
                }
            }
            pieces
        })
    }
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

type EquipmentSlot<'a> = (
    Entity,
    &'a Slot,
    &'a mut Transform,
    Option<&'a ChildOf>,
    Option<&'a Worn>,
    Option<&'a RenderLayers>,
);

fn equip(
    mut cmd: Commands,
    player: Single<(&Progress, &Bag), With<LocalPlayer>>,
    mut slots: Query<EquipmentSlot>,
    (children, names): (Query<&Children>, Query<&Name>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut wardrobe: Local<Wardrobe>,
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
        let parts = wardrobe.parts(slot, step, tassel, &mut meshes, &mut materials);
        let mut extras = Vec::with_capacity(parts.len());
        for part in parts {
            let mut entity = cmd.spawn((
                ChildOf(id),
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
            ));
            if slot == Slot::Aura {
                entity.insert(NotShadowCaster);
            }
            if let Some(glow) = part.drift {
                entity.insert(Drift(glow));
            }
            if let Some(layer) = layer {
                entity.insert(layer.clone());
            }
            extras.push(entity.id());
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
