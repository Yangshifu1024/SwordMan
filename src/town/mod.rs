//! Qingmo uses local metres east (+X) and south (+Z). Keeping the two play
//! spaces apart lets Avian keep both sets of static colliders across visits.
pub(crate) mod atlas;
pub(crate) mod buildings;
mod landscape;
mod models;
use models::Model;
pub(crate) mod props;
mod streets;

use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    input::{Actions, Travel},
    movement::Hero,
    scene::{Arenas, Region, Scene},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const ORIGIN: Vec3 = Vec3::new(256., 0., 0.);
pub const SPAWN: Vec2 = Vec2::new(0., 49.);
pub const COURT: Vec2 = Vec2::new(-46., -26.);
pub const PITCH: f32 = 47_f32.to_radians();
pub const OVERHEAD: f32 = 64_f32.to_radians();

#[derive(Component, Default)]
pub struct Visit {
    pub scene: Scene,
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
    pub fn in_town(&self) -> bool {
        self.scene == Scene::Town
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
        if let Scene::Field(r) = self.scene {
            let local = (hero.feet(1.) - r.origin()).xz();
            if input.travel == Some(Interact) {
                if hero.combat.life <= 0 {
                    *self = Self::start();
                    hero.reset_to(Hero::in_town(SPAWN));
                    hero.combat.life = p.stats().max_life;
                } else if local.y < 8. && local.x.abs() < 6. {
                    *self = Self::start();
                    hero.relocate(Hero::in_town(r.gate()));
                } else if r == Region::Gorge
                    && (4.0..=8.).contains(&local.distance(crate::wild::BOSS_HOME))
                {
                    arenas.get_mut(self.scene).reset_boss();
                }
            }
            return;
        }
        if self.in_town()
            && input.travel == Some(Interact)
            && let Some(r) = Region::near_gate(Self::local(hero))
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
            (true, Some(Interact | Practice)) if Self::entrance(Self::local(hero)) => {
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
                *self = Self::start();
                // Leaving after defeat must still allow movement in the town.
                if hero.combat.life == 0 {
                    hero.reset_to(Hero::in_town(COURT));
                    hero.combat.life = p.stats().max_life;
                } else {
                    hero.relocate(Hero::in_town(COURT));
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
pub fn nearest(p: Vec2) -> &'static Site {
    SITES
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
    anim: Motion,
    base: Vec3,
}
#[derive(Component, Clone, Copy)]
struct Cover {
    center: Vec3,
    half: Vec3,
}
struct Piece {
    mesh: Stonework,
    pos: Vec3,
    turn: f32,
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
        let half = if turn.abs() > 0.1 { size.zyx() } else { size } * 0.5;
        self.pieces.push(Piece {
            mesh,
            pos,
            turn,
            cover: Some(Cover {
                center: pos + y(half.y),
                half,
            }),
            motion: None,
        });
    }
    fn moving(&mut self, mesh: Stonework, pos: Vec3, motion: Motion) {
        self.pieces.push(Piece {
            mesh,
            pos,
            turn: 0.,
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
#[derive(Resource)]
struct Finishes(Handle<StandardMaterial>, Handle<StandardMaterial>);
pub fn build(
    mut cmd: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut town = Town::landscape();
    spawn_blocks(&mut cmd, &town);
    let matte = StandardMaterial {
        perceptual_roughness: 0.93,
        reflectance: 0.15,
        ..default()
    };
    let solid = materials.add(matte.clone());
    let glass = materials.add(StandardMaterial {
        alpha_mode: AlphaMode::Blend,
        base_color: Color::srgba(1., 1., 1., 0.023),
        unlit: true,
        ..matte
    });
    town.spawn_models(&mut cmd, &assets, &solid);
    // Coarse cells let the camera and shadow frustum cull distant forests
    // without submitting dozens of tiny batches in the atlas.
    for ground in town.ground.spatial_batches(64.) {
        cmd.spawn((
            Mesh3d(meshes.add(ground.finish())),
            MeshMaterial3d(solid.clone()),
            Transform::from_translation(ORIGIN),
        ));
    }
    for p in town.pieces.drain(..) {
        let mut e = cmd.spawn((
            Mesh3d(meshes.add(p.mesh.finish())),
            MeshMaterial3d(solid.clone()),
            Transform::from_translation(ORIGIN + p.pos)
                .with_rotation(Quat::from_rotation_y(p.turn)),
        ));
        if let Some(c) = p.cover {
            e.insert(c);
        }
        if let Some(anim) = p.motion {
            if let Motion::Stroll { person, .. } = anim {
                e.insert(person);
            }
            e.insert(Moving {
                anim,
                base: ORIGIN + p.pos,
            });
        }
    }
    cmd.insert_resource(Finishes(solid, glass));
}
fn spawn_blocks(cmd: &mut Commands, t: &Town) {
    for &(p, size, a) in &t.blocks {
        cmd.spawn((
            RigidBody::Static,
            Collider::cuboid(size.x, size.y, size.z),
            Transform::from_translation(ORIGIN + p).with_rotation(Quat::from_rotation_y(a)),
        ));
    }
}
fn animate(
    time: Res<Time>,
    visit: Single<&Visit, With<LocalPlayer>>,
    mut q: Query<(&Moving, &mut Transform)>,
) {
    if !visit.in_town() {
        return;
    }
    let t = time.elapsed_secs();
    for (Moving { anim, base }, mut tr) in &mut q {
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
// Project the player's head and feet towards the camera through the building bounds.
fn reveal(
    hero: Single<&Hero, With<LocalPlayer>>,
    visit: Single<&Visit, With<LocalPlayer>>,
    paint: Res<Finishes>,
    mut cmd: Commands,
    mut q: Query<(Entity, &Cover, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if !visit.in_town() {
        return;
    }
    let p = hero.feet(1.) - ORIGIN;
    for (entity, c, mut mat) in &mut q {
        let near = (c.center.z - c.half.z - p.z).max(0.);
        let hide = !visit.map
            && (p.x - c.center.x).abs() < c.half.x + 0.62
            && c.center.z + c.half.z > p.z - 0.1
            && p.y + near * PITCH.tan() < c.center.y + c.half.y + 0.18;
        let handle = if hide { &paint.1 } else { &paint.0 };
        if mat.0 != *handle {
            mat.0 = handle.clone();
            if hide {
                cmd.entity(entity).insert(bevy::light::NotShadowCaster);
            } else {
                cmd.entity(entity).remove::<bevy::light::NotShadowCaster>();
            }
        }
    }
}

pub struct Qingmo;
impl Plugin for Qingmo {
    fn build(&self, app: &mut App) {
        models::register(app.world().resource());
        app.add_systems(Startup, build)
            .add_systems(Update, (reveal, animate, atlas::lens))
            .add_systems(
                PostUpdate,
                (atlas::labels, atlas::landscape)
                    .after(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
pub(crate) fn test_colliders(mut cmd: Commands) {
    spawn_blocks(&mut cmd, &Town::landscape());
}
