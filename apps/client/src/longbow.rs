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

#[derive(Debug, PartialEq, Eq)]
struct BodyPoseKey {
    school: School,
    look: u16,
    glow: u8,
    tassel: bool,
    grounded: bool,
    running: bool,
    stride_q: i32,
    bow_draw: Option<(crate::combat::Strike, u8, bool, bool, u8)>,
    bow_pitch_q: i8,
    bow_flash_q: Option<u8>,
    bow_aura_q: u8,
}
#[derive(Component)]
struct ArticulatedBody {
    pose: BodyPoseKey,
}
fn pose(h: &Hero, p: &Progress, tassel: bool) -> BodyPoseKey {
    let running = h.running();
    let combat = h.display_combat();
    let bow = combat.bow;
    let draw = bow.and_then(|b| b.draw);
    let bow_flash_q = bow
        .filter(|b| b.last_shot != 0)
        .map(|b| (combat.tick - b.last_shot as f64).max(0.))
        .filter(|&dt| dt < 9.)
        .map(|dt| dt.floor() as u8);
    let bow_pitch_q = if draw.is_some() {
        bow.map_or(0, |b| {
            (b.direction.y.clamp(-0.82, 0.82).asin() * 64.).round() as i8
        })
    } else {
        0
    };
    let bow_aura_q = if p.school == School::Archer && p.glow() >= 14 {
        (combat.tick.rem_euclid(42.) / 2.).floor() as u8
    } else {
        0
    };
    BodyPoseKey {
        school: p.school,
        look: p.look(),
        glow: p.glow(),
        tassel,
        grounded: h.grounded,
        running,
        stride_q: if running {
            (h.stride_at(1.) * 12.).round() as i32
        } else {
            0
        },
        bow_draw: draw.map(|d| {
            (
                d.kind,
                d.segment,
                d.fired,
                d.full,
                d.age(combat.tick).floor() as u8,
            )
        }),
        bow_pitch_q,
        bow_flash_q,
        bow_aura_q,
    }
}
#[derive(Component)]
struct Replaced;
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
mod livery;
mod parasol;
use livery::Livery;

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
pub(crate) fn body(h: &Hero, p: &Progress, tassel: bool) -> Mesh {
    debug_assert_eq!(p.school, School::Archer);
    let look = Livery::new(p);
    let combat = h.display_combat();
    let tick = combat.tick;
    let bow = combat.bow;
    let flash = bow.is_some_and(|b| {
        let dt = tick - b.last_shot as f64;
        b.last_shot != 0 && (0. ..4.).contains(&dt)
    });
    let mut s = Stonework::default();
    let phase = h.stride_at(1.) * 4.;
    let draw = bow.and_then(|b| b.draw);
    let tension = draw.map_or(0., |d| {
        if d.fired {
            0.
        } else {
            let length = match d.kind.slot() {
                1 => d.full_at(),
                2 => 3,
                _ => 5,
            };
            (d.age(tick) / f32::from(length)).min(1.)
        }
    });
    let bob = if h.running() {
        0.036 * phase.sin().abs()
    } else {
        0.
    };
    let retreat = draw
        .filter(|d| d.kind.slot() == 2 && !d.kind.aerial())
        .map_or(0., |d| {
            let t = (d.age(tick) - 3.).clamp(0., 13.);
            (std::f32::consts::PI * t / 13.).sin() * 0.16
        });
    let lift = Vec3::Y * retreat;
    let hips = Vec3::Y * (0.71 + bob) + lift;
    let chest = hips + Vec3::Y * 0.43;
    for side in [-1., 1.] {
        let leg = hips + Vec3::Z * side * 0.115;
        let step = if h.running() {
            phase.sin() * 0.25 * side
        } else {
            0.09 * side
        };
        let foot = lift
            + vec3(
                step,
                0.1 + if h.running() {
                    (phase.cos() * side).max(0.) * 0.18
                } else {
                    0.
                },
                0.16 * side,
            );
        let foot = if h.grounded {
            foot
        } else {
            foot + vec3(0.15 * side, 0.16 + 0.06 * side, 0.)
        };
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
    s.taper(hips, chest + Vec3::Y * 0.07, 0.175, 0.25, 8, look.cloth());
    s.taper(hips - Vec3::Y * 0.12, hips, 0.28, 0.18, 8, look.cloth());
    s.taper(hips, hips + Vec3::Y * 0.085, 0.2, 0.205, 8, 0xc4382e);
    s.block(hips + vec3(0.2, 0.047, 0.), vec3(0.05, 0.075, 0.09), GOLD);
    s.taper(chest, chest + Vec3::Y * 0.11, 0.265, 0.17, 8, look.collar());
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
    look.dress(&mut s, face, chest, hips, quiver);
    let charged = draw.is_some_and(|d| !d.fired && d.full);
    let pitch = if draw.is_some() {
        bow.map_or(0., |b| b.direction.y.clamp(-0.82, 0.82).asin())
    } else {
        0.
    };
    let axis = Quat::from_rotation_z(pitch);
    let forward = axis * Vec3::X;
    let grip = chest + axis * vec3(0.53, -0.05 + 0.08 * tension, -0.15);
    let nock = grip - forward * (0.235 + 0.43 * tension) - Vec3::Z * 0.015;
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
        look.bracer(&mut s, elbow, hand, side);
        s.block(hand, Vec3::splat(0.114), SKIN);
        if side > 0. {
            s.block(
                hand + vec3(0.041, 0.04, 0.),
                vec3(0.036, 0.045, 0.102),
                GOLD,
            );
        }
    }
    for sign in [-1., 1.] {
        let spread = (if sign < 0. { 0.004 } else { 0.011 }) * f32::from(p.look() / 4);
        let a = grip + axis * vec3(0.095 + spread * 0.36, (0.36 + spread * 0.35) * sign, 0.);
        let b = grip + axis * vec3(-0.115 - 0.12 * tension, (0.73 + spread) * sign, 0.);
        let tip = b + axis * vec3(0.042, 0.105 * sign, 0.);
        let spine = if p.look() >= 19 { look.cloth() } else { WOOD };
        limb(&mut s, grip, a, 0.05, 0.044, spine);
        limb(&mut s, a, b, 0.044, 0.027, spine);
        limb(&mut s, b, tip, 0.038, 0.02, GOLD);
        limb(&mut s, tip, nock, 0.009, 0.009, WHITE);
        look.bow(&mut s, [grip, a, b, tip, nock], sign, tick, charged, flash);
        if tassel && sign < 0. {
            let p = a + Vec3::Z * 0.05;
            let knot = p + vec3(-0.055, -0.12, 0.);
            limb(&mut s, p, knot, 0.016, 0.01, GOLD);
            limb(
                &mut s,
                knot,
                knot + vec3(-0.045 + 0.026 * phase.sin(), -0.145, 0.),
                0.023,
                0.05,
                0xb22524,
            );
        }
    }
    if draw.is_some_and(|d| !d.fired) {
        shaft(
            &mut s,
            nock + forward * 0.85,
            forward,
            if charged { GOLD } else { WHITE },
        );
    }

    effects::flourish(&mut s, h, p, grip, forward);
    s.finish()
}

fn dress(
    mut cmd: Commands,
    local: Single<(&Hero, &Progress, &crate::inventory::Bag), With<LocalPlayer>>,
    roots: Query<(Entity, &Children, Option<&Other>), With<Kestrel>>,
    mut parts: Query<(&Mesh3d, &mut ArticulatedBody)>,
    hidden: Query<(), With<Replaced>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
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
        let articulated = p.school == School::Archer;
        let mut found = false;
        for e in children.iter() {
            if let Ok((mesh, mut current)) = parts.get_mut(e) {
                found = true;
                if !articulated {
                    cmd.entity(e).despawn();
                } else {
                    let key = pose(h, p, tassel);
                    if current.pose != key
                        && let Some(mut asset) = meshes.get_mut(&mesh.0)
                    {
                        current.pose = key;
                        *asset = body(h, p, tassel);
                    }
                }
            } else if articulated && !hidden.contains(e) {
                cmd.entity(e).insert((Replaced, Visibility::Hidden));
            } else if !articulated && hidden.contains(e) {
                cmd.entity(e)
                    .remove::<Replaced>()
                    .insert(Visibility::Inherited);
            }
        }
        if articulated && !found {
            cmd.spawn((
                ArticulatedBody {
                    pose: pose(h, p, tassel),
                },
                ChildOf(entity),
                Mesh3d(meshes.add(body(h, p, tassel))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    perceptual_roughness: 0.78,
                    cull_mode: None,
                    ..default()
                })),
            ));
        }
    }
}

type FlightQueries<'w, 's> = (
    Query<'w, 's, (Entity, &'static Mesh3d, &'static mut FlightMesh)>,
    Query<'w, 's, (Entity, &'static Mesh3d, &'static mut ParasolFlightMesh)>,
    Query<'w, 's, (Entity, &'static Mesh3d, &'static mut ParasolGlowMesh)>,
);

#[allow(clippy::too_many_arguments)]
fn flights(
    mut cmd: Commands,
    local: Single<
        (
            &Visit,
            &Hero,
            &crate::character::Character,
            &Progress,
            &crate::inventory::Bag,
        ),
        With<LocalPlayer>,
    >,
    others: Query<&Other>,
    (settings, arenas, fixed): (
        Res<crate::settings::Settings>,
        Res<Arenas>,
        Res<Time<Fixed>>,
    ),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    (mut current, mut parasol_body, mut parasol_glow): FlightQueries,
    mut scratch: Local<FlightScratch>,
) {
    let (v, h, actor, progress, bag) = *local;
    let arena = arenas.get(v.scene);
    let alpha = if h.combat.stop > 0 {
        1.
    } else {
        fixed.overstep_fraction()
    };
    let local_feet = h.display_feet(alpha);
    let detail = !matches!(
        settings.quality.shadows,
        crate::settings::Shadows::Off | crate::settings::Shadows::Low
    );
    let gear = |owner| {
        if actor.id == owner {
            Some(progress)
        } else {
            others
                .iter()
                .find(|peer| peer.id == owner)
                .map(|peer| &peer.progress)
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
    let mut parasol_active = parasol::flight(
        p_body,
        p_glow,
        h,
        local_feet,
        progress,
        bag.unlocked.contains(&crate::inventory::Product::Tassel),
        detail,
    );
    for o in &others {
        parasol_active |= parasol::flight(
            p_body,
            p_glow,
            &o.hero,
            o.hero.display_feet(1.),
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
        effects::flight(s, f.position(), f.direction(), f.5, gear(f.0), detail);
        active = true;
    }
    for salvo in &arena.salvos {
        if let Some(anchor) = arena.pictures.get(usize::from(salvo.0)) {
            let g = gear(anchor.0);
            for (pos, dir) in salvo.expand(anchor) {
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
                *asset = s.to_mesh();
            }
        }
    } else if active {
        cmd.spawn((
            FlightMesh {
                hash: s.fingerprint(),
            },
            NoFrustumCulling,
            Mesh3d(meshes.add(s.to_mesh())),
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
                *asset = p_body.to_mesh();
            }
        }
    } else if parasol_active {
        cmd.spawn((
            ParasolFlightMesh {
                hash: p_body.fingerprint(),
            },
            NoFrustumCulling,
            Mesh3d(meshes.add(p_body.to_mesh())),
            MeshMaterial3d(materials.add(StandardMaterial {
                perceptual_roughness: 0.56,
                metallic: 0.14,
                cull_mode: None,
                ..default()
            })),
        ));
    }
    let glow_active = parasol_active && p_glow.fingerprint() != Stonework::default().fingerprint();
    if let Ok((id, mesh, mut state)) = parasol_glow.single_mut() {
        if !glow_active {
            cmd.entity(id).despawn();
        } else {
            let hash = p_glow.fingerprint();
            if state.hash != hash
                && let Some(mut asset) = meshes.get_mut(&mesh.0)
            {
                state.hash = hash;
                *asset = p_glow.to_mesh();
            }
        }
    } else if glow_active {
        cmd.spawn((
            ParasolGlowMesh {
                hash: p_glow.fingerprint(),
            },
            NoFrustumCulling,
            bevy::light::NotShadowCaster,
            Mesh3d(meshes.add(p_glow.to_mesh())),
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
