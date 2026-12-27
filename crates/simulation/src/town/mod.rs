//! Qingmo uses local metres east (+X) and south (+Z). Keeping the two play
//! spaces apart lets Avian keep both sets of static colliders across visits.
#[cfg(not(headless))]
pub(crate) mod atlas;
pub(crate) mod beiming;
pub(crate) mod buildings;
pub(crate) mod chixia;
mod landscape;
#[cfg(not(headless))]
mod layers;
mod models;
#[cfg(not(headless))]
pub(crate) mod occlusion;
pub(crate) mod tianque;
use models::Model;
#[cfg(not(headless))]
use occlusion::Cover;
pub(crate) mod props;
mod streets;

use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    input::{Actions, Travel},
    movement::Hero,
    scene::{Arenas, City, Region, Scene},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const ORIGIN: Vec3 = Vec3::new(256., 0., 0.);
pub const SPAWN: Vec2 = Vec2::new(0., 49.);
pub const COURT: Vec2 = Vec2::new(-46., -26.);
pub const PITCH: f32 = 47_f32.to_radians();
pub const OVERHEAD: f32 = 64_f32.to_radians();

#[derive(Component, Default, serde::Serialize, serde::Deserialize)]
pub struct Visit {
    pub scene: Scene,
    pub court_origin: City,
    #[serde(skip)]
    pub return_point: Option<Vec2>,
    pub map: bool,
    pub reading: bool,
}
impl Visit {
    pub fn start() -> Self {
        Self {
            scene: Scene::Town,
            ..default()
        }
    }
    pub fn home(&self) -> City {
        if matches!(self.scene, Scene::Court(_) | Scene::Trial(..)) {
            self.court_origin
        } else {
            self.scene.home()
        }
    }
    pub fn in_town(&self) -> bool {
        self.scene.is_city()
    }
    pub fn in_city(city: City) -> Self {
        Self {
            scene: city.scene(),
            ..default()
        }
    }
    pub fn position(&self, h: &Hero) -> Vec2 {
        (h.feet(1.) - self.scene.origin()).xz()
    }
    pub fn local(hero: &Hero) -> Vec2 {
        (hero.feet(1.) - ORIGIN).xz()
    }
    pub fn entrance(p: Vec2) -> bool {
        (p - COURT).abs().cmple(vec2(6., 4.)).all()
    }
    // Travel is resolved before combat input, including after a defeat.
    pub fn travel(
        &mut self,
        input: &Actions,
        q: &crate::quests::Quests,
        p: &crate::progression::Progress,
        hero: &mut Hero,
        arenas: &mut Arenas,
    ) {
        use Travel::*;
        if let Scene::Trial(_, kind) = self.scene {
            crate::endgame::travel(self, kind, input.travel, hero, p, arenas);
            return;
        }
        if let Scene::Field(r) = self.scene {
            let local = (hero.feet(1.) - r.origin()).xz();
            if input.travel == Some(Interact) {
                if hero.combat.life <= 0 {
                    *self = Self::in_city(r.city().home());
                    hero.reset_to(Hero::in_city(r.city(), SPAWN));
                    hero.combat.life = p.stats().max_life;
                } else if local.y < 8. && local.x.abs() < 6. {
                    *self = Self::in_city(r.city().home());
                    hero.relocate(Hero::in_city(r.city(), r.gate()));
                } else if let Some(center) = r.boss_home()
                    && (4.0..=8.).contains(&local.distance(center))
                {
                    arenas.get_mut(self.scene).reset_boss();
                } else if hero.grounded
                    && let Some((_, note)) = q.discovery(r, local)
                {
                    // A field observation never pauses pursuit or commits a reward.
                    hero.recall.notice = Some(note);
                }
            }
            return;
        }
        if self.in_town()
            && input.travel == Some(Interact)
            && let Some(r) = self.scene.gate_at(self.position(hero))
        {
            if r == Region::Gorge && !q.north_open() {
                hero.recall.notice = Some("北闸封闭，请查明松烟与红绳两条线索");
                return;
            }
            self.scene = Scene::Field(r);
            self.reading = false;
            arenas.get_mut(self.scene);
            hero.relocate(Hero::field(r, r.entry()));
            hero.recall.notice = Some(r.name());
            return;
        }
        match (self.in_town(), input.travel) {
            (true, Some(Interact | Practice)) if Self::entrance(self.position(hero)) => {
                self.court_origin = self.scene.home();
                self.scene = arenas.enter(input.travel == Some(Interact));
                self.reading = false;
                hero.relocate(Hero::default());
            }
            (true, Some(Interact)) => self.reading = !self.reading,
            (true, _)
                if input.direction != Vec2::ZERO
                    || input.jump
                    || input.slots.iter().any(|s| s.held) =>
            {
                self.reading = false;
            }
            (false, Some(ReturnToTown)) => {
                *self = Self::in_city(self.court_origin);
                // Leaving after defeat must still allow movement in the town.
                if hero.combat.life == 0 {
                    hero.reset_to(Hero::in_city(self.scene, COURT));
                    hero.combat.life = p.stats().max_life;
                } else {
                    hero.relocate(Hero::in_city(self.scene, COURT));
                }
            }
            (false, Some(Restart)) => {
                hero.reset_to(Hero::default());
                hero.combat.life = p.stats().max_life;
                self.scene = arenas.restart(self.scene);
            }
            _ => {}
        }
    }
}

pub struct Site {
    pub p: Vec2,
    pub name: &'static str,
    pub en: &'static str,
    pub note: &'static str,
}
const fn site(x: f32, z: f32, name: &'static str, en: &'static str, note: &'static str) -> Site {
    Site {
        p: Vec2::new(x, z),
        name,
        en,
        note,
    }
}
pub const SITES: [Site; 16] = [
    site(
        -8.,
        48.,
        "听雨客栈",
        "Rain Inn",
        "掌柜   ·   往日这个时候，望水楼的钟早该响了。去镇心瞧瞧吧。",
    ),
    site(
        0.,
        0.,
        "砚心坪",
        "Inkstone Plaza",
        "石砚铭文   ·   水出北山，鱼首向南。奇怪，今日铜鱼竟指向北方。",
    ),
    site(
        0.,
        -51.,
        "望水楼",
        "Bell Tower",
        "北门   ·   沉砚峡水势异常，暂时封关。楼上只剩一截空荡荡的钟绳。",
    ),
    site(
        -46.,
        -28.,
        "青岚庭",
        "Mist Court",
        "演武帖   ·   南门前可挑战四名守卫，也可独自练剑。",
    ),
    site(
        -47.,
        -5.,
        "鸣铁铺",
        "Forge",
        "铁匠   ·   昨夜有人来问钟槌的铜箍。那上头的双鱼纹，是我亲手錾的。",
    ),
    site(
        -49.,
        40.,
        "槐荫里",
        "Locust Lane",
        "井边的街坊   ·   平日水只到第三块石头，今天都快漫出来了。",
    ),
    site(
        50.,
        -34.,
        "松烟墨坊",
        "Ink Mill",
        "制墨师   ·   西岭送来的松烟只剩最后一筐，过了晌午就得停碓。",
    ),
    site(
        57.,
        0.,
        "百草集",
        "Herb Market",
        "药商   ·   方才有个孩子喊船倒着走。沿着河岸往南，就是归帆埠。",
    ),
    site(
        57.,
        40.,
        "归帆埠",
        "Wharf",
        "船工   ·   这空船自己从下游漂回来了。舱里只剩一根刻着双鱼纹的钟槌。",
    ),
    site(
        28.,
        -21.,
        "听碓桥",
        "Mill Bridge",
        "北桥   ·   过桥向北是墨坊，向西可到望水楼和青岚庭。",
    ),
    site(
        28.,
        0.,
        "双鱼桥",
        "Twin Fish Bridge",
        "中桥   ·   西望砚心坪，东接百草集。",
    ),
    site(
        28.,
        24.,
        "柳桥",
        "Willow Bridge",
        "南桥   ·   向西回到听雨客栈，东岸顺水而下可到归帆埠。",
    ),
    site(
        -74.,
        0.,
        "西门",
        "West Gate",
        "西去松烟岭   ·   建议 Lv.12～30。",
    ),
    site(
        82.,
        0.,
        "东门",
        "East Gate",
        "东去白芦渡   ·   建议 Lv.15～35。",
    ),
    site(
        0.,
        61.,
        "南门",
        "South Gate",
        "南去茶马古道   ·   建议 Lv.1～15。",
    ),
    site(
        -22.,
        -21.,
        "北街",
        "North Street",
        "北街   ·   往西沿街走，见到松树下挂着金纹的门楼，就是青岚庭。",
    ),
];
pub fn sites(scene: Scene) -> &'static [Site; 16] {
    if scene == Scene::Tianque {
        &tianque::SITES
    } else if scene == Scene::Beiming {
        &beiming::SITES
    } else if scene == Scene::Chixia {
        &chixia::SITES
    } else {
        &SITES
    }
}
pub fn nearest_in(scene: Scene, p: Vec2) -> &'static Site {
    sites(scene)
        .iter()
        .min_by(|a, b| p.distance_squared(a.p).total_cmp(&p.distance_squared(b.p)))
        .unwrap()
}

const DARK: u32 = 0x1b323e;
const TILE: u32 = 0x305361;
const GREEN: u32 = 0x24716b;
const RED: u32 = 0xb8452a;
const GOLD: u32 = 0xe2a449;
const WOOD: u32 = 0x703930;
const OAK: u32 = 0xb17040;
const PAPER: u32 = 0xf4dba4;
const STONE: u32 = 0x829795;
const BASE: u32 = 0x4a6368;
const LAKE: u32 = 0x248f91;
fn at(x: f32, z: f32) -> Vec3 {
    vec3(x, 0., z)
}
fn y(h: f32) -> Vec3 {
    Vec3::Y * h
}

#[derive(Component, Clone, Copy)]
pub(crate) struct Townsperson {
    pub name: &'static str,
    pub level: u16,
}
#[derive(Component, Clone, Copy)]
enum Motion {
    Wheel,
    Drift(f32),
    Pulse(f32),
    Stroll {
        length: f32,
        phase: f32,
        person: Townsperson,
    },
    Smoke(f32),
    Stream,
}
#[derive(Component)]
struct Moving {
    scene: Scene,
    anim: Motion,
    base: Vec3,
}
struct Piece {
    mesh: Stonework,
    pos: Vec3,
    turn: f32,
    #[cfg(not(headless))]
    cover: Option<Cover>,
    motion: Option<Motion>,
}
#[derive(Default)]
struct Town {
    models: Vec<(Model, Vec3)>,
    ground: Stonework,
    pieces: Vec<Piece>,
    blocks: Vec<(Vec3, Vec3, f32)>,
}
impl Town {
    fn solid(&mut self, p: Vec3, w: f32, h: f32, d: f32) {
        self.blocks.push((p + y(h * 0.5), vec3(w, h, d), 0.));
    }
    fn piece(&mut self, mesh: Stonework, pos: Vec3, turn: f32, size: Vec3) {
        #[cfg(headless)]
        let _ = size;
        #[cfg(not(headless))]
        let half = if turn.abs() > 0.1 { size.zyx() } else { size } * 0.5;
        self.pieces.push(Piece {
            mesh,
            pos,
            turn,
            #[cfg(not(headless))]
            cover: Some(Cover::town(pos, half)),
            motion: None,
        });
    }
    fn moving(&mut self, mesh: Stonework, pos: Vec3, motion: Motion) {
        self.pieces.push(Piece {
            mesh,
            pos,
            turn: 0.,
            #[cfg(not(headless))]
            cover: None,
            motion: Some(motion),
        });
    }
    fn landscape() -> Self {
        let mut t = Self::default();
        t.land();
        t.walls();
        t.districts();
        t.gardens();
        t
    }
}
#[cfg(not(headless))]
pub fn build(
    mut cmd: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    finishes: Res<occlusion::Finishes>,
) {
    for (scene, mut town) in [
        (Scene::Town, Town::landscape()),
        (Scene::Chixia, chixia::layout()),
        (Scene::Beiming, beiming::layout()),
        (Scene::Tianque, tianque::layout()),
    ] {
        let origin = scene.origin();
        if let Some(cache) = block_cache(scene) {
            let _ = cache.set(std::mem::take(&mut town.blocks));
            spawn_blocks(&mut cmd, cache.get().unwrap(), origin);
        } else {
            spawn_blocks(&mut cmd, &town.blocks, origin);
        }
        crate::waypoints::landmark(&mut town.ground, scene);
        let solid = finishes.solid(scene);
        let root = cmd
            .spawn((
                layers::CityLayer(scene),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        if scene == Scene::Town {
            town.spawn_models(&mut cmd, &assets, solid, root);
        }
        // Coarse cells let the camera and shadow frustum cull distant forests
        // without submitting dozens of tiny batches in the atlas.
        for ground in town.ground.spatial_batches(64.) {
            cmd.spawn((
                ChildOf(root),
                Mesh3d(meshes.add(ground.finish())),
                MeshMaterial3d(solid.clone()),
                Transform::from_translation(origin),
            ));
        }
        for p in town.pieces.drain(..) {
            let mut e = cmd.spawn((
                ChildOf(root),
                Mesh3d(meshes.add(p.mesh.finish())),
                MeshMaterial3d(solid.clone()),
                Transform::from_translation(origin + p.pos)
                    .with_rotation(Quat::from_rotation_y(p.turn)),
            ));
            if let Some(c) = p.cover {
                e.insert(c.in_city(scene));
            }
            if let Some(anim) = p.motion {
                if let Motion::Stroll { person, .. } = anim {
                    e.insert(person);
                }
                e.insert(Moving {
                    scene,
                    anim,
                    base: origin + p.pos,
                });
            }
        }
    }
}
pub(crate) fn arrivals_clear(scene: Scene, p: Vec2) -> bool {
    scene.is_city()
        && !navigation_blocks(scene)
            .iter()
            .any(|&(center, size, angle)| {
                if center.y + size.y / 2. <= 0.1 || center.y - size.y / 2. > 1.8 {
                    return false;
                }
                let local = Rot2::radians(angle) * (p - center.xz());
                (local.abs() - size.xz() * 0.5)
                    .max(Vec2::ZERO)
                    .length_squared()
                    < 0.50 * 0.50
            })
}
type BlockCache = std::sync::OnceLock<Vec<(Vec3, Vec3, f32)>>;
fn block_cache(scene: Scene) -> Option<&'static BlockCache> {
    static EAST: BlockCache = std::sync::OnceLock::new();
    static WEST: BlockCache = std::sync::OnceLock::new();
    static NORTH: BlockCache = std::sync::OnceLock::new();
    static SKY: BlockCache = std::sync::OnceLock::new();
    match scene {
        Scene::Town => Some(&EAST),
        Scene::Chixia => Some(&WEST),
        Scene::Beiming => Some(&NORTH),
        Scene::Tianque => Some(&SKY),
        _ => None,
    }
}
pub(crate) fn navigation_blocks(scene: Scene) -> &'static [(Vec3, Vec3, f32)] {
    let Some(cache) = block_cache(scene) else {
        return &[];
    };
    cache.get_or_init(|| match scene {
        Scene::Town => Town::landscape().blocks,
        Scene::Chixia => chixia::layout().blocks,
        Scene::Beiming => beiming::layout().blocks,
        Scene::Tianque => tianque::layout().blocks,
        _ => unreachable!(),
    })
}
fn spawn_blocks(cmd: &mut Commands, blocks: &[(Vec3, Vec3, f32)], origin: Vec3) {
    if blocks.is_empty() {
        return;
    }
    let parts = blocks
        .iter()
        .map(|&(p, size, a)| {
            (
                p,
                Quat::from_rotation_y(a),
                Collider::cuboid(size.x, size.y, size.z),
            )
        })
        .collect();
    cmd.spawn((
        RigidBody::Static,
        Collider::compound(parts),
        Transform::from_translation(origin),
    ));
}
#[cfg(not(headless))]
fn animate(
    time: Res<Time>,
    visit: Single<&Visit, With<LocalPlayer>>,
    mut q: Query<(&Moving, &mut Transform)>,
) {
    if !visit.in_town() {
        return;
    }
    let t = time.elapsed_secs();
    for (Moving { scene, anim, base }, mut tr) in &mut q {
        if visit.scene != *scene {
            continue;
        }
        match *anim {
            Motion::Wheel => {
                tr.rotation = Quat::from_rotation_y(1.0) * Quat::from_rotation_x(t * 0.46)
            }
            Motion::Drift(a) => {
                tr.translation.y = base.y + 0.055 * (t * 1.4 + a).sin();
                tr.rotation = Quat::from_rotation_x(0.037 * (t * 1.2 + a).sin());
            }
            Motion::Pulse(a) => tr.scale.y = 0.87 + 0.22 * (t * 6. + a).sin(),
            Motion::Stroll { length, phase, .. } => {
                let a = phase + t * 0.41;
                tr.translation =
                    *base + vec3(length * a.sin(), 0.036 * (t * 8. + phase).sin().abs(), 0.);
                tr.rotation = Quat::from_rotation_y(if length == 0. {
                    phase + 0.12 * a.sin()
                } else {
                    a.cos().tanh() * 2.
                });
            }
            Motion::Smoke(a) => {
                let f = (t * 0.34 + a).fract();
                tr.translation = *base + vec3(0.7 * f + 0.16 * (t + a).sin(), 2.2 * f, 0.);
                tr.scale = Vec3::splat(0.03 + 0.37 * (PI * f).sin());
            }
            Motion::Stream => tr.translation.z = base.z + 0.53 * (t * 1.2).sin(),
        }
    }
}
pub struct Qingmo;
#[cfg(not(headless))]
impl Plugin for Qingmo {
    fn build(&self, app: &mut App) {
        models::register(app.world().resource());
        occlusion::install(app);
        layers::install(app);
        chixia::install(app);
        beiming::install(app);
        app.add_systems(Startup, build)
            .add_systems(Update, (animate, atlas::lens))
            .add_systems(
                PostUpdate,
                (atlas::labels, atlas::landscape)
                    .after(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[cfg(any(test, headless))]
pub(crate) fn simulation_colliders(mut cmd: Commands) {
    for scene in [Scene::Town, Scene::Chixia, Scene::Beiming, Scene::Tianque] {
        spawn_blocks(&mut cmd, navigation_blocks(scene), scene.origin());
    }
}
