//! Service providers use the same local coordinates for art, targeting and wayfinding.
mod gesture;
pub mod preview;
mod winter;
use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    movement::Hero,
    quests::{Npc, Quests},
    scene::{City, Region, Scene},
    town::Visit,
};
use bevy::prelude::*;
use std::f32::consts::TAU;
pub(crate) use winter::palette as winter_palette;

pub const DRIVER: Vec2 = vec2(5., 220.);
pub const FERRY: Vec2 = vec2(6.3, 12.7);
const REACH: f32 = 2.2;

impl Npc {
    pub fn position(self) -> Vec2 {
        match self {
            Self::Inn => vec2(-10.2, 47.6),
            Self::Clerk => vec2(-7.3, -5.4),
            Self::Keeper => vec2(2.3, -52.6),
            Self::Coach => vec2(-37.2, -26.),
            Self::Smith => vec2(-44.32, -4.63),
            Self::Granny => vec2(-42., 40.7),
            Self::Ink => vec2(37.3, -39.2),
            Self::Herbalist => vec2(45.4, -3.9),
            Self::Trader => vec2(41.6, -3.55),
            Self::Boatman => vec2(48., 41.3),
            Self::Driver => DRIVER,
        }
    }
}

pub fn nearby(hero: &Hero, visit: &Visit) -> Option<Npc> {
    if hero.combat.life <= 0 || !hero.grounded || hero.feet(1.).y > 0.45 {
        return None;
    }
    let p = hero.feet(1.);
    match visit.scene {
        Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
            let local = visit.position(hero);
            Npc::ALL
                .into_iter()
                .filter_map(|npc| {
                    let delta = npc.position() - local;
                    let distance = delta.length_squared();
                    let facing = hero.combat.face.dot(delta.normalize_or_zero());
                    (distance <= REACH * REACH).then_some((npc, facing, distance))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.2.total_cmp(&a.2)))
                .map(|(npc, _, _)| npc)
        }
        Scene::Field(r) => {
            let (npc, place) = match r {
                Region::Chama => (Npc::Driver, DRIVER),
                Region::Reed => (Npc::Boatman, FERRY),
                _ => return None,
            };
            let local = (p - r.origin()).xz();
            (local.distance(place) <= REACH && r.clear_line(local, place)).then_some(npc)
        }
        _ => None,
    }
}

#[derive(Component)]
pub(crate) struct Resident {
    pub scene: Scene,
    pub npc: Npc,
    rest: f32,
    marker: Entity,
    working: Entity,
    pivot: Vec3,
    freight: Option<Entity>,
}
#[derive(Component)]
struct Marker;

pub fn install(app: &mut App) {
    app.add_systems(Startup, spawn).add_systems(Update, animate);
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let cloth = mats.add(StandardMaterial {
        perceptual_roughness: 0.89,
        reflectance: 0.17,
        ..default()
    });
    let enamel = mats.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    let mut token = Stonework::default();
    // A jade lozenge suspended from a narrow brass setting.
    for (i, (r, color)) in [(0.181, 0x17464c), (0.15, 0xffd477), (0.108, 0x168a87)]
        .into_iter()
        .enumerate()
    {
        let tip = y(1.24 * r);
        let edge = Vec3::X * r;
        token.quad(
            [-edge, -tip, edge, tip].map(|v| v + Vec3::Z * 0.004 * i as f32),
            1.,
            color,
        );
    }
    let token = meshes.add(token.finish());
    let completed = mats.add(StandardMaterial {
        base_color: Color::srgb(0.24, 1., 0.42),
        emissive: LinearRgba::rgb(0.06, 0.7, 0.19),
        unlit: true,
        ..default()
    });
    commands.insert_resource(Markers {
        idle: enamel.clone(),
        completed,
    });
    let town = City::ALL.into_iter().map(City::scene).flat_map(|city| {
        Npc::ALL
            .into_iter()
            .map(move |npc| (city, npc, npc.position()))
    });
    for (scene, npc, at) in town.chain([
        (Scene::Field(Region::Chama), Npc::Driver, DRIVER),
        (Scene::Field(Region::Reed), Npc::Boatman, FERRY),
    ]) {
        let origin = scene.origin();
        let rest = match npc {
            Npc::Inn | Npc::Ink | Npc::Trader => 0.52,
            Npc::Smith | Npc::Granny | Npc::Coach => -0.69,
            Npc::Keeper | Npc::Herbalist | Npc::Clerk => -0.28,
            Npc::Boatman | Npc::Driver => -0.89,
        };
        let position = origin + vec3(at.x, 0., at.y);
        let rig = match scene.home() {
            City::Qingmo => model(npc),
            city => caravan(npc, city),
        };
        let marker = commands
            .spawn((
                Marker,
                Mesh3d(token.clone()),
                MeshMaterial3d(enamel.clone()),
                Transform::from_translation(y(2.64)),
                bevy::light::NotShadowCaster,
            ))
            .id();
        let working = commands
            .spawn((
                Mesh3d(meshes.add(rig.working.finish())),
                MeshMaterial3d(cloth.clone()),
                Transform::default(),
            ))
            .id();
        let freight = rig.freight.map(|freight| {
            commands
                .spawn((
                    Mesh3d(meshes.add(freight.finish())),
                    MeshMaterial3d(cloth.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                    ChildOf(working),
                ))
                .id()
        });
        commands
            .spawn((
                Resident {
                    scene,
                    npc,
                    rest,
                    marker,
                    working,
                    pivot: rig.pivot,
                    freight,
                },
                Name::new(npc.at(scene.home()).0),
                Mesh3d(meshes.add(rig.body.finish())),
                MeshMaterial3d(cloth.clone()),
                Transform::from_translation(position).with_rotation(Quat::from_rotation_y(rest)),
            ))
            .add_children(&[marker, working]);
    }
}

#[derive(Resource)]
struct Markers {
    idle: Handle<StandardMaterial>,
    completed: Handle<StandardMaterial>,
}

fn animate(
    player: Single<(&Hero, &Visit, &Quests), With<LocalPlayer>>,
    time: Res<Time>,
    colors: Res<Markers>,
    mut people: Query<(&Resident, &mut Transform)>,
    mut parts: Query<&mut Transform, Without<Resident>>,
    mut markers: Query<&mut MeshMaterial3d<StandardMaterial>, With<Marker>>,
    mut freight: Query<&mut Visibility>,
) {
    let (hero, visit, quests) = player.into_inner();
    let selected = nearby(hero, visit);
    for (resident, mut tr) in &mut people {
        if visit.scene != resident.scene {
            continue;
        }
        let phase = tr.translation.x + time.elapsed_secs() * 1.9;
        let delta = (hero.feet(1.) - tr.translation).xz();
        let active = selected == Some(resident.npc);
        let yaw = if active && delta.length_squared() > 0.18 {
            delta.x.atan2(delta.y)
        } else {
            resident.rest + 0.054 * phase.sin()
        };
        tr.rotation = tr
            .rotation
            .slerp(Quat::from_rotation_y(yaw), (8. * time.delta_secs()).min(1.));
        let mut working = parts.get_mut(resident.working).unwrap();
        gesture::swing(
            &mut working,
            resident.pivot,
            resident.npc.motion(phase, active),
            time.delta_secs(),
        );
        if let Some(entity) = resident.freight {
            freight
                .get_mut(entity)
                .unwrap()
                .set_if_neq(if quests.caravan_open() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
        }
        let ready = match visit.scene {
            Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
                quests.ready_at(visit.scene.home(), resident.npc).is_some()
            }
            Scene::Field(Region::Chama) => resident.npc == Npc::Driver && quests.can_rescue(),
            _ => false,
        };
        let mut mat = markers.get_mut(resident.marker).unwrap();
        let tint = if ready {
            &colors.completed
        } else {
            &colors.idle
        };
        if mat.0 != *tint {
            mat.0 = tint.clone();
        }
        let mut marker = parts.get_mut(resident.marker).unwrap();
        marker.rotation =
            tr.rotation.inverse() * Quat::from_rotation_x(-visit.camera_mode().pitch());
        marker.translation.y = 2.69 + phase.sin() * 0.072;
        marker.scale = Vec3::splat(if active {
            1.4
        } else if ready {
            1.22
        } else {
            1.
        });
    }
}

const INK: u32 = 0x252337;
const GOLD: u32 = 0xf2b449;
const PAPER: u32 = 0xffe4af;
const WOOD: u32 = 0x825033;
const SKIN: u32 = 0xe2a16e;

fn y(h: f32) -> Vec3 {
    Vec3::Y * h
}

// All figures face local +Z. Their hand positions are the anchors for tools.
fn model(npc: Npc) -> gesture::Rig {
    caravan(npc, City::Qingmo)
}
pub(crate) fn sky_dye(npc: Npc) -> u32 {
    use Npc::*;
    match npc {
        Inn => 0x954761,
        Clerk => 0x416e88,
        Keeper => 0x455475,
        Coach => 0x394166,
        Smith => 0x7a3621,
        Granny => 0x704d8c,
        Ink => 0x366e74,
        Herbalist => 0x348679,
        Trader => 0x9c4138,
        Boatman => 0x394083,
        Driver => 0x965a46,
    }
}
pub(crate) fn desert_dye(npc: Npc) -> u32 {
    use Npc::*;
    match npc {
        Inn => 0x9b392e,
        Clerk => 0x1b4770,
        Keeper => 0x5a3045,
        Coach => 0x194059,
        Smith => 0x804020,
        Granny => 0x903d56,
        Ink => 0x165c75,
        Herbalist => 0x22696d,
        Trader => 0xae3722,
        _ => 0x32325b,
    }
}
fn caravan(npc: Npc, city: City) -> gesture::Rig {
    let north = city == City::Beiming;
    use Npc::*;
    let mut s = Stonework::default();
    let mut working = Stonework::default();
    let (cloth, trim, hair, bulk) = match npc {
        Inn => (0xab5574, 0xfcbd89, 0x352337, 1.),
        Clerk => (0x3b6796, 0xbce1dd, INK, 0.96),
        Keeper => (0x526b55, 0xd6ac5b, 0xa7ab9e, 1.08),
        Coach => (0x667f8c, 0xf2e7ca, 0x403942, 1.14),
        Smith => (0x663b2d, 0xe89b4d, INK, 1.28),
        Granny => (0x746296, 0xe5c0d0, 0xf1ebda, 0.94),
        Ink => (0x254857, 0x6db1ac, INK, 0.97),
        Herbalist => (0x317e6b, 0xd5eac2, 0x45332e, 0.97),
        Trader => (0xa8672e, 0xfed16b, INK, 1.17),
        Boatman => (0x286388, 0xa9d2c6, 0x342d32, 1.05),
        Driver => (0x784132, 0xe0b163, 0x493329, 1.05),
    };
    let (cloth, trim) = if city == City::Tianque {
        let dye = sky_dye(npc);
        for d in [-1., 1.] {
            s.block(
                vec3(d * 0.19 * bulk, 1.35, -0.14),
                vec3(0.26, 0.12, 0.24),
                0xecc987,
            );
            s.block(
                vec3(d * 0.17 * bulk, 1.10, -0.21),
                vec3(0.12, 0.46, 0.08),
                dye,
            );
        }
        (dye, 0xffdf9a)
    } else if city == City::Chixia {
        let dye = desert_dye(npc);
        // A desert travel mantle with a gold clasp and two long shaded tails.
        for side in [-1., 1.] {
            s.block(
                vec3(side * 0.174 * bulk, 1.37, -0.192),
                vec3(0.32 * bulk, 0.155, 0.22),
                0xe7b168,
            );
            s.block(
                vec3(side * 0.158 * bulk, 1.13, -0.23),
                vec3(0.218 * bulk, 0.423, 0.111),
                dye,
            );
            s.block(
                vec3(side * 0.158 * bulk, 0.946, -0.23),
                vec3(0.224 * bulk, 0.06, 0.119),
                0xf6bf63,
            );
        }
        s.block(vec3(0., 1.306, 0.226), vec3(0.119, 0.143, 0.09), 0xffc155);
        (dye, 0xf6c571)
    } else if north {
        winter::mantle(&mut s, npc, bulk)
    } else {
        (cloth, trim)
    };
    let skirt =
        matches!(npc, Inn | Herbalist | Clerk | Ink) || npc == if north { Boatman } else { Granny };
    let hem = if skirt { 0.16 } else { 0.47 };
    let radius = 0.37 * bulk;
    let left = vec3(
        -0.385 * bulk,
        if matches!(npc, Inn | Granny | Ink) {
            0.95
        } else {
            0.79
        },
        0.245,
    );
    let right = vec3(
        0.405 * bulk,
        if matches!(npc, Trader | Boatman | Keeper | Coach | Smith) {
            1.06
        } else {
            0.83
        },
        0.26,
    );
    for sign in [-1., 1.] {
        let ankle = vec3(sign * 0.153 * bulk, 0.13, sign * 0.046);
        s.block(
            ankle + vec3(0., -0.048, 0.052),
            vec3(0.197, 0.16, 0.334),
            INK,
        );
        s.taper(
            ankle,
            ankle + y(0.49),
            0.082,
            0.135,
            7,
            if npc == Boatman && !north {
                SKIN
            } else {
                0x393446
            },
        );
        s.taper(ankle + y(0.22), ankle + y(0.29), 0.111, 0.13, 7, trim);
        let s = if npc.moves_arm(sign) {
            &mut working
        } else {
            &mut s
        };
        let wrist = if sign < 0. { left } else { right };
        let elbow = vec3(sign * 0.431 * bulk, 0.94, 0.025);
        let shoulder = vec3(sign * 0.26 * bulk, 1.205, 0.);
        let sleeve = if matches!(npc, Coach | Smith | Ink) {
            PAPER
        } else {
            cloth
        };
        s.taper(elbow, shoulder, 0.136, 0.164, 7, sleeve);
        s.crown(elbow, 0.136, [cloth, sleeve, sleeve]);
        s.crown(shoulder, 0.17, [cloth, cloth, sleeve]);
        let cuff = elbow.lerp(wrist, 0.79);
        let bend = elbow.lerp(wrist, 0.56);
        s.taper(bend - y(0.065), elbow + y(0.066), 0.137, 0.134, 7, sleeve);
        s.taper(cuff - y(0.04), bend + y(0.052), 0.09, 0.125, 7, trim);
        s.taper(wrist - y(0.067), wrist + y(0.085), 0.078, 0.087, 7, SKIN);
    }
    for (a, b, r, t, color) in [
        (hem, hem + 0.047, radius, radius, trim),
        (hem + 0.047, 0.8, radius, 0.249 * bulk, cloth),
        (0.78, 0.92, 0.266 * bulk, 0.271 * bulk, INK),
        (0.82, 0.856, 0.277 * bulk, 0.277 * bulk, trim),
        (0.92, 1.21, 0.263 * bulk, 0.339 * bulk, cloth),
        (1.21, 1.34, 0.339 * bulk, 0.15, cloth),
        (1.31, 1.47, 0.128, 0.14, SKIN),
    ] {
        s.taper(y(a), y(b), r, t, 9, color);
    }
    for sign in [-1., 1.] {
        let collar = vec3(sign * 0.157, 1.343, 0.095);
        let tip = vec3(-sign * 0.088, if sign > 0. { 0.944 } else { 1.08 }, 0.293);
        let edge = vec3(0.053 * sign, -0.038, 0.);
        s.quad([collar, tip, tip + edge, collar + edge], sign, trim);
    }
    s.block(
        vec3(0., 0.846, 0.267 * bulk),
        vec3(0.108, 0.104, 0.043),
        GOLD,
    );
    s.taper(y(1.34), y(1.53), 0.145, 0.248, 9, SKIN);
    s.taper(y(1.53), y(1.71), 0.248, 0.235, 9, SKIN);
    s.taper(y(1.676), y(1.81), 0.264, 0.181, 9, hair);
    s.taper(
        vec3(0., 1.398, -0.105),
        vec3(0., 1.709, -0.075),
        0.158,
        0.224,
        8,
        hair,
    );
    for sign in [-1., 1.] {
        s.block(
            vec3(sign * 0.103, 1.56, 0.214),
            vec3(0.08, 0.039, 0.043),
            INK,
        );
        s.block(
            vec3(sign * 0.105, 1.612, 0.214),
            vec3(0.095, 0.022, 0.039),
            hair,
        );
        let side = vec3(sign * 0.185, 1.41, -0.048);
        s.taper(side, side + y(0.317), 0.056, 0.09, 6, hair);
    }
    if !matches!(npc, Boatman | Keeper | Clerk | Smith | Trader) && (!north || npc != Granny) {
        let bun = vec3(0., 1.868, -0.08);
        s.taper(bun - y(0.096), bun + y(0.058), 0.158, 0.131, 8, hair);
        s.crown(bun + y(0.051), 0.146, [hair, hair, hair]);
        s.block(bun, vec3(0.4, 0.044, 0.137), trim);
        s.crown(bun + Vec3::X * 0.216, 0.079, [GOLD, trim, PAPER]);
    }
    if north {
        winter::tools(&mut s, &mut working, npc, left, right, trim);
    } else {
        accessories(&mut s, &mut working, npc, left, right, trim);
    }
    gesture::Rig {
        body: s,
        working,
        pivot: npc.pivot(bulk),
        freight: if north {
            None
        } else {
            gesture::freight(npc, left, right)
        },
    }
}

fn basket(s: &mut Stonework, p: Vec3, r: f32, height: f32) {
    s.taper(p, p + y(height), r * 0.71, r, 9, 0xbf7d3c);
    for t in [0.05, 0.25, 0.52, 0.79, 1.] {
        let rim = r * (0.75 + 0.29 * t);
        s.taper(
            p + y(height * t),
            p + y(height * t + 0.03),
            rim,
            rim,
            9,
            if t == 1. { GOLD } else { WOOD },
        );
    }
    s.taper(
        p + y(height + 0.031),
        p + y(height + 0.033),
        r * 0.88,
        r * 0.88,
        9,
        0x714429,
    );
}

fn accessories(s: &mut Stonework, working: &mut Stonework, npc: Npc, l: Vec3, r: Vec3, trim: u32) {
    use Npc::*;
    match npc {
        Inn => {
            let book = l + vec3(0.107, 0.078, 0.12);
            let cover = vec3(0.342, 0.483, 0.117);
            s.block(book, cover, 0x27596c);
            let pages = cover - vec3(0.024, 0.030, 0.032);
            s.block(book + vec3(0., 0.025, 0.), pages, PAPER);
            s.block(
                book + vec3(-0.092, 0.07, 0.069),
                vec3(0.079, 0.255, 0.026),
                PAPER,
            );
            for i in -1..=1 {
                let q = r + vec3(i as f32 * 0.094, -0.09, 0.06);
                working.taper(q - y(0.21), q, 0.022, 0.026, 6, GOLD);
                working.block(q - y(0.21), vec3(0.079, 0.065, 0.033), GOLD);
                working.taper(q, q + y(0.078), 0.062, 0.063, 7, GOLD);
            }
        }
        Clerk => {
            s.block(y(1.868), vec3(0.476, 0.355, 0.454), INK);
            s.block(y(1.737), vec3(0.493, 0.062, 0.451), 0x42798e);
            s.block(vec3(0., 1.755, 0.239), vec3(0.092, 0.086, 0.044), GOLD);
            for i in 0..3 {
                let a = l + vec3(i as f32 * 0.088, -0.28, 0.);
                let b = a + vec3(-0.22, 0.82 + 0.118 * i as f32, 0.);
                working.taper(a, b, 0.079, 0.083, 7, PAPER);
                working.taper(b, b + y(0.048), 0.062, 0.041, 7, WOOD);
                working.taper(a.lerp(b, 0.44), a.lerp(b, 0.53), 0.088, 0.091, 7, 0x964b32);
            }
        }
        Keeper | Boatman => {
            let wood = if npc == Keeper { 0x855032 } else { 0xa3904c };
            let base = r - vec3(0.11, 1., 0.);
            let tip = r + vec3(0.296, 1.18, -0.12);
            working.taper(base, tip, 0.047, 0.041, 7, wood);
            for t in [0.16, 0.31, 0.69, 0.84, 0.96] {
                working.taper(
                    base.lerp(tip, t),
                    base.lerp(tip, t + 0.019),
                    0.059,
                    0.06,
                    7,
                    GOLD,
                );
            }
            if npc == Keeper {
                s.taper(y(1.04), y(1.37), 0.54, 0.207, 12, 0xb68443);
                for i in 0..16 {
                    let d = polar(i as f32 * TAU / 16.);
                    s.taper(
                        y(0.96) + d * 0.498,
                        y(1.33) + d * 0.23,
                        0.065,
                        0.04,
                        4,
                        0xddac5c,
                    );
                }
                working.block(tip, vec3(0.33, 0.074, 0.075), GOLD);
                working.taper(
                    tip + vec3(0.115, -0.16, 0.),
                    tip + Vec3::X * 0.132,
                    0.018,
                    0.05,
                    6,
                    GOLD,
                );
                s.taper(
                    vec3(0., 1.178, 0.23),
                    vec3(0., 1.46, 0.17),
                    0.022,
                    0.147,
                    7,
                    0xd3d0b7,
                );
            } else {
                s.taper(y(1.75), y(2.02), 0.51, 0.069, 10, 0xdeae62);
                s.taper(y(1.732), y(1.766), 0.514, 0.51, 10, 0x805322);
                s.block(vec3(0., 1.66, -0.235), vec3(0.695, 0.094, 0.086), trim);
            }
        }
        Coach => {
            let tip = r + vec3(0.47, 1.074, -0.17);
            working.taper(r - y(0.33), r + y(0.14), 0.043, 0.05, 7, WOOD);
            working.block(r + y(0.14), vec3(0.31, 0.079, 0.108), 0x4e3930);
            working.taper(r + y(0.168), tip, 0.084, 0.048, 5, 0xd5934e);
            working.taper(tip, tip + vec3(0.049, 0.112, 0.), 0.049, 0.006, 5, 0xdbb57b);
            s.taper(y(1.663), y(1.737), 0.281, 0.268, 9, PAPER);
        }
        Smith | Ink => {
            let leather = if npc == Smith { 0x431f1c } else { 0x142335 };
            let w = if npc == Smith { 0.316 } else { 0.216 };
            let waist = vec3(0., 0.857, if npc == Smith { 0.368 } else { 0.281 });
            let top = vec3(0., 1.258, if npc == Smith { 0.434 } else { 0.334 });
            let hem = vec3(0., 0.278, 0.438);
            let a = Vec3::X * w;
            s.quad(
                [waist - a, waist + a, top + a * 0.57, top - a * 0.57],
                1.,
                leather,
            );
            s.quad(
                [hem - a * 0.91, hem + a * 0.91, waist + a, waist - a],
                1.,
                leather,
            );
            for sign in [-1., 1.] {
                s.block(top + a * sign * 0.475, Vec3::splat(0.059), GOLD);
            }
            if npc == Smith {
                s.taper(y(1.67), y(1.756), 0.27, 0.256, 9, 0x963c27);
                working.taper(r - y(0.43), r + y(0.46), 0.058, 0.062, 7, WOOD);
                working.block(r + y(0.409), vec3(0.535, 0.246, 0.223), 0x35404e);
                working.block(
                    r + vec3(0.24, 0.409, 0.),
                    vec3(0.12, 0.262, 0.242),
                    0x93a9ac,
                );
            } else {
                let q = l + vec3(0.045, 0.083, 0.169);
                working.block(q, vec3(0.428, 0.088, 0.618), WOOD);
                for i in [-1., 0., 1.] {
                    let bar = q + vec3(0.12 * i, 0.083, 0.);
                    working.block(bar, vec3(0.098, 0.085, 0.431), INK);
                    working.block(bar + y(0.044), vec3(0.053, 0.013, 0.088), GOLD);
                }
            }
        }
        Granny => {
            basket(working, vec3(0., 0.819, 0.424), 0.413, 0.129);
            for i in 0..9 {
                let b = vec3(0., 0.995, 0.423) + polar(i as f32 * 2.4) * 0.234;
                working.crown(b, 0.095, [WOOD, GOLD, 0xffdb62]);
            }
        }
        Herbalist => {
            let back = vec3(-0.18, 0.829, -0.38);
            basket(s, back, 0.37, 0.775);
            for i in 0..11 {
                let dir = polar(i as f32 * 2.4);
                let h = 1.09 + 0.079 * (i % 3) as f32;
                let top = back + y(h) + dir * 0.39;
                s.taper(back + y(0.701) + dir * 0.14, top, 0.069, 0.016, 5, 0x70a94b);
                if i % 2 == 0 {
                    s.crown(top, 0.087, [trim, PAPER, 0xfffaf0]);
                }
            }
            working.block(r + y(0.087), vec3(0.633, 0.043, 0.062), GOLD);
            for side in [-1., 1.] {
                let q = r + vec3(side * 0.267, -0.107, 0.);
                working.taper(q, q + y(0.19), 0.012, 0.012, 4, GOLD);
                working.taper(q - y(0.048), q, 0.056, 0.118, 7, GOLD);
            }
        }
        Trader => {
            s.taper(y(1.72), y(1.933), 0.298, 0.178, 9, 0x81452c);
            s.taper(y(1.716), y(1.763), 0.326, 0.336, 9, GOLD);
            working.block(vec3(0., 1.316, -0.136), vec3(1.987, 0.093, 0.092), WOOD);
            for side in [-1., 1.] {
                let q = vec3(side * 0.826, 0.707, -0.136);
                working.taper(q, q + y(0.623), 0.018, 0.021, 4, 0xcda86d);
                working.block(q - y(0.175), vec3(0.495, 0.455, 0.56), 0x824722);
                for offset in [-0.137, 0.137] {
                    working.block(q + vec3(offset, -0.175, 0.), vec3(0.045, 0.46, 0.573), GOLD);
                }
            }
        }
        Driver => {
            s.taper(y(1.66), y(1.724), 0.278, 0.274, 9, 0xba7342);
            s.block(vec3(0., 1.263, -0.211), vec3(0.685, 0.363, 0.346), 0x90472e);
            working.taper(l - y(0.28), l + y(0.114), 0.045, 0.038, 7, WOOD);
            working.taper(l - y(0.389), l - y(0.264), 0.138, 0.082, 8, GOLD);
            s.taper(r - y(0.134), r + y(0.167), 0.095, 0.115, 7, 0x94582e);
            for i in 0..4 {
                s.ring(
                    r + y(0.168 + i as f32 * 0.004),
                    0.37 - i as f32 * 0.056,
                    0.044,
                    13,
                    0xf4b061,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_uses_facing_first_then_distance_and_stays_in_the_current_scene() {
        let mut hero = Hero::in_town(vec2(43.36, -3.78));
        let visit = Visit::start();
        hero.combat.face = Vec2::X;
        assert_eq!(nearby(&hero, &visit), Some(Npc::Herbalist));
        hero.combat.face = Vec2::NEG_X;
        assert_eq!(nearby(&hero, &visit), Some(Npc::Trader));
        hero.combat.face = Vec2::ZERO;
        assert_eq!(nearby(&hero, &visit), Some(Npc::Trader));
        hero.launch(8.);
        assert_eq!(nearby(&hero, &visit), None);
        for (r, place, npc) in [
            (Region::Chama, DRIVER, Npc::Driver),
            (Region::Reed, FERRY, Npc::Boatman),
        ] {
            assert!(r.walkable(place));
            let h = Hero::field(r, place - Vec2::X);
            let field = Visit {
                scene: Scene::Field(r),
                ..default()
            };
            assert_eq!(nearby(&h, &field), Some(npc));
            assert_eq!(nearby(&h, &visit), None);
        }
    }

    #[test]
    fn every_town_service_has_a_walkable_approach_outside_the_gate_triggers() {
        use crate::{
            character::{Character, CharacterId, WeaponId},
            input::{Actions, InputQueue, PlayerCommand},
        };
        let mut app = crate::tests::simulation();
        app.add_systems(Startup, crate::town::simulation_colliders);
        let players = Npc::ALL.map(|npc| {
            let goal = npc.position();
            assert!(!Visit::entrance(goal) && Region::near_gate(goal).is_none());
            let offset = if npc == Npc::Boatman {
                -Vec2::Y
            } else {
                Vec2::Y
            };
            let actor = CharacterId(npc as u64 + 1);
            let entity = app
                .world_mut()
                .spawn((
                    Character::swordsman(actor, "访客", WeaponId(actor.0)),
                    Hero::in_town(goal + offset * 2.65),
                    Visit::start(),
                ))
                .id();
            app.world_mut()
                .resource_mut::<InputQueue>()
                .submit(PlayerCommand {
                    actor,
                    sequence: 1,
                    actions: Actions {
                        direction: -offset,
                        ..default()
                    },
                });
            (entity, npc)
        });
        app.finish();
        app.cleanup();
        for _ in 0..34 {
            app.update();
        }
        for (entity, npc) in players {
            let hero = app.world().get::<Hero>(entity).unwrap();
            let actual = Visit::local(hero);
            assert!(actual.distance(npc.position()) < 0.45, "{npc:?} {actual:?}");
            assert_eq!(nearby(hero, &Visit::start()), Some(npc));
        }
    }
}
