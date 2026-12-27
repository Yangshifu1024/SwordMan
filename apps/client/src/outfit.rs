//! Removable, joint-local armour and light for Kestrel. The exported grip,
//! lacquered handle and two hands stay in their original coordinate system.
pub(crate) mod archer;
pub(crate) mod archer_light;
mod gear;
mod light;
#[cfg(test)]
mod tests;
pub(crate) mod umbrella;
pub(crate) mod umbrella_light;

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
        joint
            if joint
                == crate::character::School::Swordsman
                    .definition()
                    .mount
                    .weapon =>
        {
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
                crate::character::School::Swordsman.definition().mount.tip,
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
    trophies: HashMap<(Slot, crate::endgame::Honor), Option<Handle<Mesh>>>,
    trophy_surface: Option<Handle<StandardMaterial>>,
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
        let Self { pieces, enamel, .. } = self;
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
    // A socket is a child of exactly one model for its entire lifetime.
    peer: Option<Entity>,
    honor: Option<crate::endgame::Honor>,
    step: u16,
    tassel: bool,
    extras: Vec<Entity>,
}

/// 先切换场景与角色面板的模型，等旧挂点移除后再更新装备。
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct SyncRigs;

pub fn install(app: &mut App) {
    app.add_systems(
        Update,
        (
            (equip, drift).chain(),
            (equip_umbrella, drift_umbrella).chain(),
            (equip_archer, drift_archer).chain(),
        )
            .after(SyncRigs),
    );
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
    (session, net): (
        Option<Res<crate::save::Session>>,
        Option<Res<crate::multiplayer::Network>>,
    ),
    (children, names, parents, peers): (
        Query<&Children>,
        Query<&Name>,
        Query<&ChildOf>,
        Query<&crate::multiplayer::Other>,
    ),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut wardrobe: Local<Wardrobe>,
) {
    let (local, bag) = player.into_inner();
    let honor = session
        .as_ref()
        .and_then(|s| s.ledger().ornament)
        .or_else(|| net.as_ref()?.ledger.ornament);
    for (id, &slot, mut transform, parent, old, layer) in &mut slots {
        let owner = match old {
            Some(worn) => worn.peer,
            None if !peers.is_empty() => parents
                .iter_ancestors(id)
                .find(|&root| peers.contains(root)),
            None => None,
        };
        let peer = owner.and_then(|id| peers.get(id).ok());
        let (progress, tassel, honor) = match peer {
            Some(other) => (&other.progress, other.tassel, other.ornament),
            None => (local, bag.unlocked.contains(&Product::Tassel), honor),
        };
        if progress.school != crate::character::School::Swordsman {
            if let Some(old) = old {
                for &child in &old.extras {
                    cmd.entity(child).despawn();
                }
                cmd.entity(id).remove::<Worn>();
            }
            continue;
        }
        let step = if slot == Slot::Aura {
            u16::from(progress.glow())
        } else {
            progress.look()
        };
        let tassel = slot == Slot::Sword && honor != Some(crate::endgame::Honor::Ink) && tassel;
        if old.is_some_and(|o| (o.step, o.tassel, o.honor) == (step, tassel, honor)) {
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
        // Trophy geometry depends only on the socket and honor. Keep
        // transforms and layers per instance, but share GPU asset handles.
        if let Some(h) = honor
            && let Some(mesh) = wardrobe
                .trophies
                .entry((slot, h))
                .or_insert_with(|| trophy(slot, h).map(|m| meshes.add(m)))
                .clone()
        {
            let material = wardrobe
                .trophy_surface
                .get_or_insert_with(|| {
                    materials.add(StandardMaterial {
                        perceptual_roughness: 0.42,
                        ..default()
                    })
                })
                .clone();
            let mut part = cmd.spawn((ChildOf(id), Mesh3d(mesh), MeshMaterial3d(material)));
            if let Some(layer) = layer {
                part.insert(layer.clone());
            }
            extras.push(part.id());
        }
        cmd.entity(id).insert(Worn {
            peer: owner,
            honor,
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

fn drift(
    time: Res<Time>,
    mut lights: Query<(&Drift, &mut Transform, Option<&InheritedVisibility>)>,
) {
    for (&Drift(glow), mut tr, vis) in &mut lights {
        if vis.is_some_and(|v| !v.get()) {
            continue;
        }
        let a = time.elapsed_secs() * (2.1 + f32::from(glow) * 0.17);
        tr.translation.x = a.sin() * 0.047;
        tr.scale.z = 1. + a.cos() * 0.089;
        if matches!(glow, 10 | 16 | 18 | 20) {
            tr.rotation = Quat::from_rotation_x(a * 0.52);
        }
    }
}

// Challenge ornaments use existing animated sockets, including the paper doll.
// The sword's grip, collision and blade transform stay independent.
fn trophy(slot: Slot, h: crate::endgame::Honor) -> Option<Mesh> {
    use crate::endgame::Honor::*;
    let mut m = Stonework::default();
    let (x, y, z) = (Vec3::X, Vec3::Y, Vec3::Z);
    match (slot, h) {
        (Slot::Sword, Ink) => {
            gem(&mut m, -x * 0.37, x * 0.08, z * 0.07, GOLD);
            for side in [-1., 1.] {
                gem(
                    &mut m,
                    -x * 0.56 + z * side * 0.06,
                    x * 0.23 - z * 0.06 * side,
                    z * 0.055,
                    0x0cb6ae,
                );
                gem(
                    &mut m,
                    -x * 0.59 + z * side * 0.072,
                    x * 0.17 - z * 0.05 * side,
                    y * 0.032,
                    INK,
                );
            }
        }
        (Slot::Waist, Flood) => {
            for side in [-1., 1.] {
                let p = vec3(-0.08, -0.17, 0.326 * side);
                gem(&mut m, p, x * 0.116, y * 0.186, 0xdb6331);
                gem(&mut m, p + z * side * 0.018, x * 0.061, y * 0.093, GOLD);
                gem(&mut m, p - y * 0.22, x * 0.045, y * 0.115, 0xb63824);
            }
        }
        (Slot::Chest, Snow | Summit) => {
            for side in [-1., 1.] {
                let p = vec3(-0.17, 0.4, side * 0.2);
                for i in 0..4 {
                    let d = vec3(
                        -0.13,
                        0.16 - i as f32 * 0.068,
                        side * if h == Snow { 0.11 } else { 0.24 },
                    );
                    gem(
                        &mut m,
                        p + d,
                        d,
                        y * 0.06,
                        if h == Summit {
                            GOLD
                        } else if i % 2 == 0 {
                            0xefffff
                        } else {
                            0x7bcaf4
                        },
                    );
                }
            }
        }
        (Slot::Chest, Sword) => {
            for i in 0..16 {
                let p = vec3(-0.27, 0.7 - i as f32 * 0.08, -0.42 + i as f32 * 0.056);
                m.block(
                    p,
                    vec3(0.1, 0.095, 0.172),
                    if i % 5 == 0 { GOLD } else { 0x539be8 },
                );
                gem(&mut m, p - x * 0.056, y * 0.044, z * 0.05, 0xe1f6ff);
            }
        }
        _ => return None,
    }
    Some(m.finish())
}

#[allow(clippy::enum_variant_names)]
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum UmbrellaSlot {
    UHead,
    UChest,
    USleeve(i8),
    UWaist,
    UCoat,
    UShaft,
    UCanopy,
    UTassel,
    UAura,
}

pub fn bind_umbrella(cmd: &mut Commands, entity: Entity, name: &str) {
    bind_umbrella_slot(cmd, entity, name, None);
}

pub(crate) fn bind_umbrella_preview(
    cmd: &mut Commands,
    entity: Entity,
    name: &str,
    layer: &RenderLayers,
) {
    bind_umbrella_slot(cmd, entity, name, Some(layer));
}

fn bind_umbrella_slot(
    cmd: &mut Commands,
    entity: Entity,
    name: &str,
    layer: Option<&RenderLayers>,
) {
    use UmbrellaSlot::*;
    let slot = match name {
        "Head" => UHead,
        "Chest" => UChest,
        "WristL" => USleeve(-1),
        "WristR" => USleeve(1),
        "Pelvis" => UWaist,
        "CoatBack" => UCoat,
        "CanopyOpen" => UCanopy,
        "UmbrellaTassel" => UTassel,
        "Umbrella" => {
            let mut aura = cmd.spawn((
                UAura,
                ChildOf(entity),
                Transform::default(),
                Visibility::Inherited,
            ));
            if let Some(layer) = layer {
                aura.insert(layer.clone());
            }
            UShaft
        }
        _ => return,
    };
    cmd.entity(entity).insert(slot);
}

#[derive(Default)]
struct UmbrellaWardrobe {
    pieces: HashMap<(UmbrellaSlot, u16, bool), Vec<Piece>>,
    enamel: Option<Handle<StandardMaterial>>,
    trophies: HashMap<(UmbrellaSlot, crate::endgame::Honor), Option<Handle<Mesh>>>,
    trophy_surface: Option<Handle<StandardMaterial>>,
}

impl UmbrellaWardrobe {
    fn parts(
        &mut self,
        slot: UmbrellaSlot,
        step: u16,
        tassel: bool,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> &[Piece] {
        let Self { pieces, enamel, .. } = self;
        pieces.entry((slot, step, tassel)).or_insert_with(|| {
            let mut out = Vec::new();
            if slot == UmbrellaSlot::UAura && step > 0 {
                let glow = step as u8;
                let mat = materials.add(StandardMaterial {
                    base_color: Color::srgba(1., 1., 1., 0.46 + 0.022 * f32::from(glow)),
                    unlit: true,
                    cull_mode: None,
                    alpha_mode: AlphaMode::Add,
                    ..default()
                });
                for (i, mesh) in umbrella_light::light(glow).into_iter().enumerate() {
                    if mesh.count_vertices() != 0 {
                        out.push(Piece {
                            mesh: meshes.add(mesh),
                            material: mat.clone(),
                            drift: (i == 1).then_some(glow),
                        });
                    }
                }
            } else if slot != UmbrellaSlot::UAura && (step > 0 || tassel) {
                let mesh = umbrella::gear(slot, step, tassel);
                if mesh.count_vertices() > 0 {
                    let mat = enamel.get_or_insert_with(|| {
                        materials.add(StandardMaterial {
                            perceptual_roughness: 0.48,
                            metallic: 0.16,
                            cull_mode: None,
                            ..default()
                        })
                    });
                    out.push(Piece {
                        mesh: meshes.add(mesh),
                        material: mat.clone(),
                        drift: None,
                    });
                }
            }
            out
        })
    }
}

#[derive(Component)]
struct UmbrellaWorn {
    peer: Option<Entity>,
    honor: Option<crate::endgame::Honor>,
    step: u16,
    tassel: bool,
    extras: Vec<Entity>,
}

#[derive(Component)]
struct UmbrellaDrift(u8);

type UmbrellaEquipmentSlot<'a> = (
    Entity,
    &'a UmbrellaSlot,
    Option<&'a UmbrellaWorn>,
    Option<&'a RenderLayers>,
);

fn equip_umbrella(
    mut cmd: Commands,
    player: Single<(&Progress, &Bag), With<LocalPlayer>>,
    mut slots: Query<UmbrellaEquipmentSlot>,
    (session, net): (
        Option<Res<crate::save::Session>>,
        Option<Res<crate::multiplayer::Network>>,
    ),
    (parents, peers): (Query<&ChildOf>, Query<&crate::multiplayer::Other>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut wardrobe: Local<UmbrellaWardrobe>,
) {
    let (local, bag) = player.into_inner();
    let honor = session
        .as_ref()
        .and_then(|s| s.ledger().ornament)
        .or_else(|| net.as_ref()?.ledger.ornament);
    for (id, &slot, old, layer) in &mut slots {
        let owner = match old {
            Some(worn) => worn.peer,
            None if !peers.is_empty() => parents
                .iter_ancestors(id)
                .find(|&root| peers.contains(root)),
            None => None,
        };
        let peer = owner.and_then(|p| peers.get(p).ok());
        let (progress, tassel, honor) = match peer {
            Some(other) => (&other.progress, other.tassel, other.ornament),
            None => (local, bag.unlocked.contains(&Product::Tassel), honor),
        };
        let step = if slot == UmbrellaSlot::UAura {
            u16::from(progress.glow())
        } else {
            progress.look()
        };
        let tassel =
            slot == UmbrellaSlot::UTassel && honor != Some(crate::endgame::Honor::Ink) && tassel;
        if old.is_some_and(|o| (o.step, o.tassel, o.honor) == (step, tassel, honor)) {
            continue;
        }
        if let Some(old) = old {
            for &child in &old.extras {
                cmd.entity(child).despawn();
            }
        }
        let parts = wardrobe.parts(slot, step, tassel, &mut meshes, &mut materials);
        let mut extras = Vec::with_capacity(parts.len() + 1);
        for part in parts {
            let mut entity = cmd.spawn((
                ChildOf(id),
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
            ));
            if slot == UmbrellaSlot::UAura {
                entity.insert(NotShadowCaster);
            }
            if let Some(glow) = part.drift {
                entity.insert(UmbrellaDrift(glow));
            }
            if let Some(layer) = layer {
                entity.insert(layer.clone());
            }
            extras.push(entity.id());
        }
        if let Some(h) = honor
            && let Some(mesh) = wardrobe
                .trophies
                .entry((slot, h))
                .or_insert_with(|| umbrella::trophy(slot, h).map(|m| meshes.add(m)))
                .clone()
        {
            let material = wardrobe
                .trophy_surface
                .get_or_insert_with(|| {
                    materials.add(StandardMaterial {
                        perceptual_roughness: 0.42,
                        cull_mode: None,
                        ..default()
                    })
                })
                .clone();
            let mut part = cmd.spawn((ChildOf(id), Mesh3d(mesh), MeshMaterial3d(material)));
            if let Some(layer) = layer {
                part.insert(layer.clone());
            }
            extras.push(part.id());
        }
        cmd.entity(id).insert(UmbrellaWorn {
            peer: owner,
            honor,
            step,
            tassel,
            extras,
        });
    }
}

fn drift_umbrella(
    time: Res<Time>,
    mut lights: Query<(&UmbrellaDrift, &mut Transform, Option<&InheritedVisibility>)>,
) {
    for (&UmbrellaDrift(glow), mut tr, vis) in &mut lights {
        if vis.is_some_and(|v| !v.get()) {
            continue;
        }
        let a = time.elapsed_secs() * (1.8 + f32::from(glow) * 0.14);
        tr.translation.y = a.sin() * 0.032;
        tr.rotation = Quat::from_rotation_y(a * 0.9);
    }
}

#[allow(clippy::enum_variant_names)]
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum ArcherSlot {
    AHead,
    AChest,
    ABracer(i8),
    AQuiver,
    ACoat(i8),
    ABowRiser,
    ABowLimb(i8),
    ATassel,
    AAura,
}

pub fn bind_archer(cmd: &mut Commands, entity: Entity, name: &str) {
    bind_archer_slot(cmd, entity, name, None);
}

pub(crate) fn bind_archer_preview(
    cmd: &mut Commands,
    entity: Entity,
    name: &str,
    layer: &RenderLayers,
) {
    bind_archer_slot(cmd, entity, name, Some(layer));
}

fn bind_archer_slot(cmd: &mut Commands, entity: Entity, name: &str, layer: Option<&RenderLayers>) {
    use ArcherSlot::*;
    let slot = match name {
        "Head" => AHead,
        "Chest" => AChest,
        "WristL" => ABracer(-1),
        "WristR" => ABracer(1),
        "Quiver" => AQuiver,
        "CoatR" => ACoat(1),
        "CoatL" => ACoat(-1),
        "BowLimbU" => ABowLimb(1),
        "BowLimbL" => ABowLimb(-1),
        "BowTassel" => ATassel,
        "BowGrip" => {
            let mut aura = cmd.spawn((
                AAura,
                Name::new(crate::character::School::Archer.definition().mount.tip),
                ChildOf(entity),
                Transform::default(),
                Visibility::Inherited,
            ));
            if let Some(layer) = layer {
                aura.insert(layer.clone());
            }
            ABowRiser
        }
        _ => return,
    };
    cmd.entity(entity).insert(slot);
}

#[derive(Default)]
struct ArcherWardrobe {
    pieces: HashMap<(ArcherSlot, u16, bool), Vec<Piece>>,
    enamel: Option<Handle<StandardMaterial>>,
    trophies: HashMap<(ArcherSlot, crate::endgame::Honor), Option<Handle<Mesh>>>,
    trophy_surface: Option<Handle<StandardMaterial>>,
}

impl ArcherWardrobe {
    fn parts(
        &mut self,
        slot: ArcherSlot,
        step: u16,
        tassel: bool,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> &[Piece] {
        let Self { pieces, enamel, .. } = self;
        pieces.entry((slot, step, tassel)).or_insert_with(|| {
            let mut out = Vec::new();
            if slot == ArcherSlot::AAura && step > 0 {
                let glow = step as u8;
                let mat = materials.add(StandardMaterial {
                    base_color: Color::srgba(1., 1., 1., 0.44 + 0.022 * f32::from(glow)),
                    unlit: true,
                    cull_mode: None,
                    alpha_mode: AlphaMode::Add,
                    ..default()
                });
                for (i, mesh) in archer_light::light(glow).into_iter().enumerate() {
                    if mesh.count_vertices() != 0 {
                        out.push(Piece {
                            mesh: meshes.add(mesh),
                            material: mat.clone(),
                            drift: (i == 1).then_some(glow),
                        });
                    }
                }
            } else if slot != ArcherSlot::AAura && (step > 0 || tassel) {
                let mesh = archer::gear(slot, step, tassel);
                if mesh.count_vertices() > 0 {
                    let mat = enamel.get_or_insert_with(|| {
                        materials.add(StandardMaterial {
                            perceptual_roughness: 0.46,
                            metallic: 0.18,
                            cull_mode: None,
                            ..default()
                        })
                    });
                    out.push(Piece {
                        mesh: meshes.add(mesh),
                        material: mat.clone(),
                        drift: None,
                    });
                }
            }
            out
        })
    }
}

#[derive(Component)]
struct ArcherWorn {
    peer: Option<Entity>,
    honor: Option<crate::endgame::Honor>,
    step: u16,
    tassel: bool,
    extras: Vec<Entity>,
}

#[derive(Component)]
struct ArcherDrift(u8);

type ArcherEquipmentSlot<'a> = (
    Entity,
    &'a ArcherSlot,
    Option<&'a ArcherWorn>,
    Option<&'a RenderLayers>,
);

fn equip_archer(
    mut cmd: Commands,
    player: Single<(&Progress, &Bag), With<LocalPlayer>>,
    mut slots: Query<ArcherEquipmentSlot>,
    (session, net): (
        Option<Res<crate::save::Session>>,
        Option<Res<crate::multiplayer::Network>>,
    ),
    (parents, peers): (Query<&ChildOf>, Query<&crate::multiplayer::Other>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut wardrobe: Local<ArcherWardrobe>,
) {
    let (local, bag) = player.into_inner();
    let honor = session
        .as_ref()
        .and_then(|s| s.ledger().ornament)
        .or_else(|| net.as_ref()?.ledger.ornament);
    for (id, &slot, old, layer) in &mut slots {
        let owner = match old {
            Some(worn) => worn.peer,
            None if !peers.is_empty() => parents
                .iter_ancestors(id)
                .find(|&root| peers.contains(root)),
            None => None,
        };
        let peer = owner.and_then(|p| peers.get(p).ok());
        let (progress, tassel, honor) = match peer {
            Some(other) => (&other.progress, other.tassel, other.ornament),
            None => (local, bag.unlocked.contains(&Product::Tassel), honor),
        };
        let step = if slot == ArcherSlot::AAura {
            u16::from(progress.glow())
        } else {
            progress.look()
        };
        let tassel =
            slot == ArcherSlot::ATassel && honor != Some(crate::endgame::Honor::Ink) && tassel;
        if old.is_some_and(|o| (o.step, o.tassel, o.honor) == (step, tassel, honor)) {
            continue;
        }
        if let Some(old) = old {
            for &child in &old.extras {
                cmd.entity(child).despawn();
            }
        }
        let parts = wardrobe.parts(slot, step, tassel, &mut meshes, &mut materials);
        let mut extras = Vec::with_capacity(parts.len() + 1);
        for part in parts {
            let mut entity = cmd.spawn((
                ChildOf(id),
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
            ));
            if slot == ArcherSlot::AAura {
                entity.insert(NotShadowCaster);
            }
            if let Some(glow) = part.drift {
                entity.insert(ArcherDrift(glow));
            }
            if let Some(layer) = layer {
                entity.insert(layer.clone());
            }
            extras.push(entity.id());
        }
        if let Some(h) = honor
            && let Some(mesh) = wardrobe
                .trophies
                .entry((slot, h))
                .or_insert_with(|| archer::trophy(slot, h).map(|m| meshes.add(m)))
                .clone()
        {
            let material = wardrobe
                .trophy_surface
                .get_or_insert_with(|| {
                    materials.add(StandardMaterial {
                        perceptual_roughness: 0.42,
                        cull_mode: None,
                        ..default()
                    })
                })
                .clone();
            let mut part = cmd.spawn((ChildOf(id), Mesh3d(mesh), MeshMaterial3d(material)));
            if let Some(layer) = layer {
                part.insert(layer.clone());
            }
            extras.push(part.id());
        }
        cmd.entity(id).insert(ArcherWorn {
            peer: owner,
            honor,
            step,
            tassel,
            extras,
        });
    }
}

fn drift_archer(
    time: Res<Time>,
    mut lights: Query<(&ArcherDrift, &mut Transform, Option<&InheritedVisibility>)>,
) {
    for (&ArcherDrift(glow), mut tr, vis) in &mut lights {
        if vis.is_some_and(|v| !v.get()) {
            continue;
        }
        let a = time.elapsed_secs() * (2.0 + f32::from(glow) * 0.14);
        tr.translation.x = a.sin() * 0.025;
        tr.rotation = Quat::from_rotation_x(a * 0.85);
    }
}
