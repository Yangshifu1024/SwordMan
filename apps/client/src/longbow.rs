//! Flight arrows, flying parasol meshes, targeting cues, and archer stage labels.
use crate::{
    character::{LocalPlayer, School},
    court::geometry::Stonework,
    movement::Hero,
    multiplayer::Other,
    progression::Progress,
    scene::Arenas,
    town::Visit,
    view::{Kestrel, RemoteView, WorldCamera},
};
use bevy::{
    camera::{primitives::Frustum, visibility::NoFrustumCulling},
    prelude::*,
};

const INK: u32 = 0x151833;
const WHITE: u32 = 0xe5fbff;
const GOLD: u32 = 0xffc35c;

pub fn install(app: &mut App) {
    app.add_systems(Update, (dress, flights.after(crate::view::pose)));
}

#[derive(Component)]
struct FlightMesh {
    hash: u64,
}
#[derive(Component)]
struct ParasolFlightMesh {
    hash: u64,
}
#[derive(Component)]
struct ParasolGlowMesh {
    hash: u64,
}
#[derive(Default)]
struct FlightScratch {
    unlit: Stonework,
    parasol_body: Stonework,
    parasol_glow: Stonework,
}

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

mod effects;
mod embroidery;
pub(crate) use embroidery::body;

#[derive(Component)]
struct ArticulatedBody {
    pose: (u16, u8, bool, u32, u64),
}

fn pose(h: &Hero, p: &Progress, tassel: bool) -> (u16, u8, bool, u32, u64) {
    let moving = h
        .combat
        .silk
        .as_ref()
        .is_some_and(|s| s.action.is_some() || s.flower.is_some())
        || h.running();
    (
        p.look(),
        p.glow(),
        tassel,
        h.stride_at(1.).to_bits(),
        if moving {
            h.combat.tick | (1 << 63)
        } else {
            h.combat.tick / 4
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn dress(
    mut cmd: Commands,
    local: Single<(&Hero, &Progress, &crate::inventory::Bag), With<LocalPlayer>>,
    roots: Query<(Entity, &Children, Option<&Other>), With<Kestrel>>,
    mut parts: Query<(&Mesh3d, &mut ArticulatedBody, Option<&ViewVisibility>)>,
    mut scenes: Query<&mut Visibility, With<crate::view::AvatarScene>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scratch: Local<Stonework>,
    mut shared_mat: Local<Option<Handle<StandardMaterial>>>,
) {
    for (entity, children, other) in &roots {
        let (h, p, tassel) = other.map_or_else(
            || {
                (
                    local.0,
                    local.1,
                    local
                        .2
                        .unlocked
                        .contains(&crate::inventory::Product::Tassel),
                )
            },
            |o| (&o.hero, &o.progress, o.tassel),
        );
        let articulated = p.school == School::Embroiderer;
        let mut found = false;
        for e in children.iter() {
            if let Ok((mesh, mut current, vis)) = parts.get_mut(e) {
                found = true;
                if !articulated {
                    cmd.entity(e).despawn();
                } else if other.is_some() && vis.is_some_and(|v| !v.get()) {
                    continue;
                } else {
                    let key = pose(h, p, tassel);
                    if current.pose != key
                        && let Some(mut asset) = meshes.get_mut(&mesh.0)
                    {
                        current.pose = key;
                        embroidery::write_body(&mut scratch, h, p, tassel);
                        scratch.upload(&mut asset);
                        asset.final_aabb = scratch.aabb().map(Into::into);
                    }
                }
            } else if let Ok(mut visibility) = scenes.get_mut(e) {
                visibility.set_if_neq(if articulated {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
        }
        if articulated && !found {
            embroidery::write_body(&mut scratch, h, p, tassel);
            let mut mesh = scratch.to_mesh();
            mesh.final_aabb = scratch.aabb().map(Into::into);
            let mat = shared_mat
                .get_or_insert_with(|| {
                    materials.add(StandardMaterial {
                        perceptual_roughness: 0.78,
                        cull_mode: None,
                        ..default()
                    })
                })
                .clone();
            cmd.spawn((
                ArticulatedBody {
                    pose: pose(h, p, tassel),
                },
                ChildOf(entity),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mat),
            ));
        }
    }
}

type ModelRoot<'w, 's> = Query<'w, 's, &'static Transform, (With<Kestrel>, Without<Other>)>;

mod parasol;

const ARMOR: [&str; 41] = [
    "青布短褂",
    "白羽发扣",
    "加宽皮护臂",
    "翻边箭囊",
    "燕尾短褂",
    "折巾",
    "单肩皮甲",
    "斜背筒盖",
    "开衩皮裙",
    "芦叶冠",
    "叠羽腕甲",
    "扇形白翎",
    "浅青披肩",
    "赤带",
    "铜鳞肩",
    "漆皮方囊",
    "赭红双摆",
    "雁翎簪",
    "窄胸甲",
    "铜环筒口",
    "玄青骑装",
    "白绒额带",
    "左臂雪甲",
    "束羽雪罩",
    "短毛领",
    "冰玉冠",
    "蓝鳞臂铠",
    "双筒箭囊",
    "分叉短氅",
    "云纹束冠",
    "浮云肩片",
    "云口箭匣",
    "白底飞襟",
    "星冠",
    "星盘护臂",
    "阶梯羽列",
    "靛紫飞衣",
    "弦月冠",
    "月白肩甲",
    "月轮箭匣",
    "金边双燕氅",
];
const AURA: [&str; 21] = [
    "素木",
    "初照",
    "勾弭",
    "青痕",
    "双溪",
    "湖心",
    "映水",
    "凝弦",
    "翎光",
    "银梢",
    "霜脊",
    "流闪",
    "月线",
    "紫月",
    "游光",
    "双虹",
    "碎星",
    "鎏金",
    "星河",
    "归一",
    "望舒月弧",
];
pub(crate) fn stage_names(p: &Progress) -> (&'static str, &'static str) {
    (ARMOR[usize::from(p.look())], AURA[usize::from(p.glow())])
}

type FlightMeshPair<'w, 's> = (
    Query<'w, 's, (Entity, &'static Mesh3d, &'static mut FlightMesh)>,
    Query<'w, 's, (Entity, &'static Mesh3d, &'static mut ParasolFlightMesh), Without<FlightMesh>>,
    Query<
        'w,
        's,
        (Entity, &'static Mesh3d, &'static mut ParasolGlowMesh),
        (Without<FlightMesh>, Without<ParasolFlightMesh>),
    >,
);

#[allow(clippy::too_many_arguments)]
fn flights(
    mut cmd: Commands,
    local: Single<
        (
            &crate::character::Character,
            &Hero,
            &Progress,
            &crate::inventory::Bag,
            &Visit,
        ),
        With<LocalPlayer>,
    >,
    fixed: Res<Time<Fixed>>,
    settings: Res<crate::settings::Settings>,
    camera: Query<&Frustum, With<WorldCamera>>,
    arenas: Res<Arenas>,
    (others, origin): (Query<(Entity, &Other)>, ModelRoot),
    network: Option<Res<crate::multiplayer::Network>>,
    (mut current, mut parasol_body, mut parasol_glow): FlightMeshPair,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scratch: Local<FlightScratch>,
    mut owner_lookup: Local<std::collections::HashMap<crate::character::CharacterId, Entity>>,
) {
    let (actor, h, progress, bag, visit) = *local;
    let arena = arenas.get(visit.scene);
    let alpha = if h.combat.stop > 0 {
        1.
    } else {
        fixed.overstep_fraction()
    };
    let local_feet = h.display_feet(alpha);
    let view = RemoteView::new(local_feet, visit, &camera);
    let detail = !matches!(
        settings.quality.shadows,
        crate::settings::Shadows::Off | crate::settings::Shadows::Low
    );
    let has_shots = !arena.pictures.is_empty()
        || !arena.salvos.is_empty()
        || !arena.arrows.is_empty()
        || !arena.flashes.is_empty();
    if has_shots {
        owner_lookup.clear();
        for (e, peer) in &others {
            owner_lookup.insert(peer.id, e);
        }
    }
    let gear = |owner| {
        if actor.id == owner {
            Some(progress)
        } else {
            owner_lookup
                .get(&owner)
                .and_then(|&e| others.get(e).ok())
                .map(|(_, peer)| &peer.progress)
        }
    };
    let FlightScratch {
        unlit: s,
        parasol_body: p_body,
        parasol_glow: p_glow,
    } = &mut *scratch;
    s.clear();
    p_body.clear();
    p_glow.clear();
    let mut active = false;
    if progress.school == School::Embroiderer
        && let Ok(root) = origin.single()
    {
        active |= embroidery::effects(
            s,
            h,
            root,
            &arena.mobs,
            visit.camera_mode().pitch(),
            detail,
            |m| {
                network
                    .as_ref()
                    .map_or_else(|| m.previous.lerp(m.pos, alpha), |n| n.motion.pose(m).0)
            },
        );
    }

    let mut parasol_active = parasol::flight(
        p_body,
        p_glow,
        h,
        local_feet,
        progress,
        bag.unlocked.contains(&crate::inventory::Product::Tassel),
        detail,
    );
    for (_, o) in &others {
        let peer_feet = o.hero.display_feet(1.);
        if view.culled(peer_feet, 30.)
            && o.hero
                .display_rain()
                .and_then(|r| r.flight.map(|f| f.pos))
                .is_none_or(|pos| view.culled(pos, 30.))
        {
            continue;
        }
        parasol_active |= parasol::flight(
            p_body,
            p_glow,
            &o.hero,
            peer_feet,
            &o.progress,
            o.tassel,
            detail,
        );
    }
    // A short local tracer covers the uplink only. Authority takes over as
    // soon as it has a matching flight. It never changes an enemy component.
    if let Some(b) = h.combat.bow.as_deref()
        && let Some(ghost) = &b.ghost
        && let Some(d) = b.draw
        && d.fired
        && h.combat.life > 0
        && h.placement == ghost.anchor.1
        && h.combat.tick.saturating_sub(ghost.anchor.2) < 8
        && !arena.pictures.iter().any(|a| {
            a.0 == ghost.anchor.0 && a.1 == ghost.anchor.1 && a.2.abs_diff(ghost.anchor.2) < 6
        })
    {
        let elapsed = h.combat.tick.saturating_sub(ghost.anchor.2) as f32;
        let speed = match d.kind.slot() {
            1 => 36.,
            2 => 26.,
            _ if d.segment == 2 && d.tier >= 2 => 28.,
            _ => 24.,
        };
        let extra = elapsed * speed / 60.;
        let base_dist = f32::from(ghost.dist_cm) * 0.01;
        let launch = ghost.anchor.position() - ghost.anchor.direction() * base_dist;
        let primary_limit = (b.mark - launch).dot(ghost.anchor.direction()).max(0.5);
        for (idx, (_, dir)) in ghost.bolts().enumerate() {
            let distance = base_dist + extra;
            let limit = if idx == 0 { primary_limit } else { d.range };
            if distance < limit {
                shaft(
                    s,
                    launch + dir * distance,
                    dir,
                    if ghost.anchor.5 { GOLD } else { WHITE },
                );
                active = true;
            }
        }
    }
    for f in &arena.pictures {
        if f.0 != actor.id && view.culled(f.position(), 32.) {
            continue;
        }
        effects::flight(s, f.position(), f.direction(), f.5, gear(f.0), detail);
        active = true;
    }
    for salvo in &arena.salvos {
        if let Some(anchor) = arena.pictures.get(usize::from(salvo.0)) {
            let g = gear(anchor.0);
            // 齐射只共享起点和距离，副箭可能与主箭反向飞行。
            for (pos, dir) in salvo.expand(anchor) {
                if anchor.0 != actor.id && view.culled(pos, 32.) {
                    continue;
                }
                effects::flight(s, pos, dir, anchor.5, g, detail);
                active = true;
            }
        }
    }
    for arrow in &arena.arrows {
        let g = gear(arrow.owner);
        for bolt in arrow.bolts.iter().filter(|b| b.alive) {
            effects::flight(s, bolt.pos, bolt.direction, arrow.draw.full, g, detail);
            active = true;
        }
    }
    if arena.pictures.is_empty() {
        for (pic, _) in &arena.flashes {
            let g = gear(pic.anchor.0);
            for (pos, dir) in pic.bolts() {
                effects::flight(s, pos, dir, pic.anchor.5, g, detail);
                active = true;
            }
        }
    }
    if let Some(b) = &h.combat.bow
        && let Some(pose_bow) = h.display_bow()
        && let Some(d) = pose_bow.draw
    {
        let charge_k = !d.fired && d.kind.slot() == 1;
        let ring_color = if charge_k && d.full {
            0xffd666
        } else {
            0x79ebee
        };
        for m in &arena.mobs {
            if m.hp <= 0 {
                continue;
            }
            if Some(m.id()) == b.target {
                s.ring(
                    m.pos + Vec3::Y * 0.065,
                    0.55,
                    0.066,
                    20,
                    if charge_k && d.full {
                        0xffd666
                    } else {
                        0x77ffff
                    },
                );
                active = true;
            } else if b.preview.contains(&m.id()) {
                s.ring(m.pos + Vec3::Y * 0.081, 0.43, 0.035, 12, ring_color);
                active = true;
            }
        }
        if charge_k {
            let origin = local_feet
                + Vec3::Y * 1.08
                + pose_bow
                    .direction
                    .xz()
                    .normalize_or(Vec2::X)
                    .extend(0.)
                    .xzy()
                    * 0.28;
            if origin.distance_squared(b.mark) > 0.0001 {
                limb(s, origin, b.mark, 0.011, 0.018, ring_color);
            }
            s.block(b.mark, Vec3::splat(0.09), ring_color);
            let center = origin + Vec3::Y * 1.05;
            let full = f32::from(d.full_at());
            let n = (d.age(h.display_tick()).min(full) * 12. / full).floor() as usize;
            for i in 0..12 {
                s.block(
                    center + Vec3::X * ((i as f32 - 5.5) * 0.085),
                    vec3(0.075, 0.058, 0.045),
                    if i < n { ring_color } else { INK },
                );
            }
            active = true;
        }
    }
    if let Ok((id, mesh, mut state)) = current.single_mut() {
        if !active {
            cmd.entity(id).despawn();
        } else {
            let hash = s.fingerprint();
            if state.hash != hash
                && let Some(mut asset) = meshes.get_mut(&mesh.0)
            {
                state.hash = hash;
                s.upload(&mut asset);
                asset.final_aabb = s.aabb().map(Into::into);
            }
        }
    } else if active {
        let mut mesh = s.to_mesh();
        mesh.final_aabb = s.aabb().map(Into::into);
        cmd.spawn((
            FlightMesh {
                hash: s.fingerprint(),
            },
            NoFrustumCulling,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                ..default()
            })),
        ));
    }
    if let Ok((id, mesh, mut state)) = parasol_body.single_mut() {
        if !parasol_active {
            cmd.entity(id).despawn();
        } else {
            let hash = p_body.fingerprint();
            if state.hash != hash
                && let Some(mut asset) = meshes.get_mut(&mesh.0)
            {
                state.hash = hash;
                p_body.upload(&mut asset);
                asset.final_aabb = p_body.aabb().map(Into::into);
            }
        }
    } else if parasol_active {
        let mut mesh = p_body.to_mesh();
        mesh.final_aabb = p_body.aabb().map(Into::into);
        cmd.spawn((
            ParasolFlightMesh {
                hash: p_body.fingerprint(),
            },
            NoFrustumCulling,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                perceptual_roughness: 0.56,
                metallic: 0.14,
                cull_mode: None,
                ..default()
            })),
        ));
    }
    let glow_active = parasol_active && !p_glow.is_empty();
    let glow_hash = glow_active.then(|| p_glow.fingerprint());
    if let Ok((id, mesh, mut state)) = parasol_glow.single_mut() {
        if let Some(hash) = glow_hash {
            if state.hash != hash
                && let Some(mut asset) = meshes.get_mut(&mesh.0)
            {
                state.hash = hash;
                p_glow.upload(&mut asset);
                asset.final_aabb = p_glow.aabb().map(Into::into);
            }
        } else {
            cmd.entity(id).despawn();
        }
    } else if let Some(hash) = glow_hash {
        let mut mesh = p_glow.to_mesh();
        mesh.final_aabb = p_glow.aabb().map(Into::into);
        cmd.spawn((
            ParasolGlowMesh { hash },
            NoFrustumCulling,
            bevy::light::NotShadowCaster,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                unlit: true,
                alpha_mode: AlphaMode::Add,
                cull_mode: None,
                ..default()
            })),
        ));
    }
}

#[cfg(test)]
mod tests;
