//! Named destinations are persistent. Temporary arena instance numbers, UI rows
//! and scene coordinates are never used as discovery keys.
#[cfg(not(headless))]
use crate::panels::Panels;
use crate::{
    auto::{Pilot, navigation},
    character::{Character, LocalPlayer},
    input::InputQueue,
    inventory::Bag,
    movement::Hero,
    progression::Progress,
    quests::Quests,
    save::{Profile, Session},
    scene::{Arenas, City, Region, Scene},
    town::Visit,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Point {
    pub scene: Scene,
    pub pos: Vec2,
    pub name: &'static str,
    pub grade: (u16, u16),
    pub chapter: u8,
}
impl Point {
    pub fn all() -> impl Iterator<Item = Self> {
        City::ALL
            .into_iter()
            .flat_map(|city| {
                let s = city.scene();
                std::iter::once(s).chain(s.gates().map(Scene::Field))
            })
            .filter_map(Self::at)
    }
    pub fn at(scene: Scene) -> Option<Self> {
        let city = scene.home();
        let chapter = match city {
            City::Qingmo => 1,
            City::Chixia => 2,
            City::Beiming => 3,
            City::Tianque => 4,
        };
        let (pos, name, grade) = match scene {
            Scene::Court(_) | Scene::Trial(..) => return None,
            Scene::Town => (city.arrival(), "砚心坪", (1, 50)),
            Scene::Chixia => (city.arrival(), "赤霞驿", (51, 100)),
            Scene::Beiming => (city.arrival(), "归雁驿", (101, 150)),
            Scene::Tianque => (city.arrival(), "迎云驿", (151, 200)),
            Scene::Field(r) => {
                // Inside the trailhead, past the return gate and outside all pursuit
                // volumes (which start at 18 m). Arriving at the gate alone is insufficient.
                let name = match r {
                    Region::Chama => "古道石亭",
                    Region::Pine => "松烟南径",
                    Region::Reed => "白芦灯岸",
                    Region::Gorge => "沉砚北闸",
                    Region::Canyon => "覆车坡口",
                    Region::Dunes => "流沙驿道",
                    Region::Sun => "残渠入口",
                    Region::Frost => "松林道口",
                    Region::Lake => "冰湖渡头",
                    Region::Mine => "旧矿门",
                    Region::Ridge => "雪岭南坡",
                    Region::Palace => "关隧石灯",
                    Region::Skyway => "云栈茶棚",
                    Region::Stars => "落星台",
                    Region::Tombs => "祭剑亭",
                    Region::Citadel => "值夜房",
                    Region::Empyrean => "观云台",
                };
                (vec2(0., 13.), name, r.levels())
            }
        };
        Some(Self {
            scene,
            pos,
            name,
            grade,
            chapter,
        })
    }
    fn near(self, pos: Vec2) -> bool {
        self.pos.distance_squared(pos) <= 9. && navigation::passable(self.scene, pos, self.pos)
    }
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Discovery {
    cities: BTreeSet<City>,
    visited: BTreeSet<Region>,
    markers: BTreeSet<Region>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    territories: BTreeSet<Region>,
}
impl Discovery {
    pub(crate) fn tour() -> Self {
        let mut discovery = Self::default();
        for point in Point::all() {
            discovery.arrive(point.scene, true);
        }
        discovery.territories.extend(Region::ALL);
        discovery
    }

    fn arrive(&mut self, scene: Scene, discover: bool) -> bool {
        match scene {
            Scene::Field(r) => {
                self.visited.insert(r);
                discover && self.markers.insert(r)
            }
            Scene::Court(_) | Scene::Trial(..) => false,
            _ => self.cities.insert(scene.home()),
        }
    }
    pub fn valid(&self) -> bool {
        self.markers.is_subset(&self.visited) && self.territories.is_subset(&self.visited)
    }

    fn explore(&mut self, r: Region, position: Vec2) -> bool {
        if self.territories.contains(&r) {
            return false;
        }
        let den = crate::wild::sites::leader(r);
        position.distance_squared(den) <= 16. * 16.
            && r.clear_line(position, den)
            && self.territories.insert(r)
    }
}

#[derive(Resource, Default)]
pub(crate) struct Travel {
    // A runtime privilege, never inferred from a player's level or discoveries.
    tour: bool,
    pub discovery: Discovery,
    pub(crate) combat: u16,
    source: Option<Scene>,
    restriction: Option<&'static str>,
    level: u16,
    north: bool,
    request: Option<Scene>,
    pub(crate) prepared: Option<Scene>,
    previous_invulnerability: u8,
}
impl Travel {
    pub(crate) fn for_tour() -> Self {
        Self {
            tour: true,
            ..default()
        }
    }
    pub(crate) fn is_tour(&self) -> bool {
        self.tour
    }
    pub fn restore(&mut self, data: &Profile) {
        *self = Self {
            tour: self.tour,
            ..default()
        };
        if self.tour {
            self.level = data.progress.level;
            self.north = data.quests.north_open();
        }
        let d = &mut self.discovery;
        *d = data.discovery.clone();
        d.cities.extend([City::Qingmo, data.city, data.inn.city()]);
        if data.quests.visited_chixia() {
            d.cities.insert(City::Chixia);
        }
        for r in Region::ALL {
            if Some(r) == data.region || data.quests.visited_region(r) {
                d.visited.insert(r);
                d.cities.insert(r.city().home());
            }
        }
    }
    pub fn visited(&self, s: Scene) -> bool {
        match s {
            Scene::Field(r) => self.discovery.visited.contains(&r),
            _ => self.known(s),
        }
    }
    pub fn known(&self, s: Scene) -> bool {
        match s {
            Scene::Field(r) => self.discovery.markers.contains(&r),
            Scene::Court(_) | Scene::Trial(..) => false,
            _ => self.discovery.cities.contains(&s.home()),
        }
    }
    pub(crate) fn knows_territory(&self, r: Region) -> bool {
        self.discovery.territories.contains(&r)
    }
    pub fn blocked(&self, s: Scene) -> Option<&'static str> {
        if Point::at(s).is_none() {
            return Some("此处未开放");
        }
        if s.home().coach_level() > self.level {
            return Some("尚未达到进城等级");
        }
        if s == Scene::Field(Region::Gorge) && !self.north {
            return Some("请先查明北闸的两条线索");
        }
        if !self.known(s) {
            return Some(if s.is_city() {
                "请先乘驿车到访"
            } else {
                "请先步行靠近路标"
            });
        }
        if self.source == Some(s) {
            return Some("已在当前区域");
        }
        if let Some(r) = self.restriction {
            return Some(r);
        }
        if self.tour {
            return None;
        }
        if self.combat > 0 {
            return Some("请连续脱战五秒");
        }
        if !self.source.is_some_and(|p| self.known(p)) {
            return Some("请靠近已开通的驿站或路标");
        }
        None
    }
    pub fn pending(&self) -> bool {
        self.request.is_some()
    }
    pub fn request(&mut self, s: Scene) {
        if !self.pending() && self.blocked(s).is_none() {
            self.request = Some(s);
            self.prepared = None;
        }
    }
    pub(crate) fn preparing(&self) -> Option<Region> {
        if let Some(Scene::Field(r)) = self.request {
            Some(r)
        } else {
            None
        }
    }
    pub(crate) fn cancel(&mut self) {
        self.request = None;
        self.prepared = None;
    }
    #[cfg(any(test, headless))]
    pub(crate) fn clear_source(&mut self) {
        self.source = None;
    }
    fn tick(&mut self, hostile: bool) {
        self.combat = if hostile {
            300
        } else {
            self.combat.saturating_sub(1)
        };
    }
}

#[cfg(not(headless))]
include!("waypoints_observe.rs");
pub(crate) fn observe_actor(
    travel: &mut Travel,
    (h, v, q, p): (&Hero, &Visit, &Quests, &Progress),
    automatic: bool,
    arenas: &Arenas,
    notify: impl FnMut(String),
) {
    let hostile_mob = matches!(v.scene, Scene::Field(_))
        && arenas
            .get(v.scene)
            .mobs
            .iter()
            .any(|m| m.hp > 0 && (m.windup > 0 || m.slash > 0 || m.can_target(h.feet(1.))));
    observe_actor_with_threat(travel, (h, v, q, p), automatic, hostile_mob, notify);
}

pub(crate) fn observe_actor_with_threat(
    travel: &mut Travel,
    (h, v, q, p): (&Hero, &Visit, &Quests, &Progress),
    automatic: bool,
    hostile_mob: bool,
    mut notify: impl FnMut(String),
) {
    if travel.tour {
        // A court has no travel marker. It can be an origin, never a destination.
        travel.source = Some(v.scene);
        travel.restriction = (h.combat.life <= 0).then_some("败北后无法传送");
        return;
    }
    let Some(point) = Point::at(v.scene) else {
        travel.source = None;
        return;
    };
    let struck = h.combat.invulnerable > travel.previous_invulnerability;
    travel.previous_invulnerability = h.combat.invulnerable;
    let near = h.grounded && point.near(v.position(h));
    let hostile = h.combat.busy() || h.combat.wave.is_some() || struck || h.combat.stop > 0 || hostile_mob;
    travel.tick(hostile);
    if travel
        .discovery
        .arrive(v.scene, near && !automatic && h.combat.life > 0)
        && !v.in_town()
    {
        notify(format!("路标已开通    {}", point.name));
    }
    if let Scene::Field(r) = v.scene
        && h.combat.life > 0
        && travel.discovery.explore(r, v.position(h))
    {
        let (kind, level) = r.leader();
        notify(format!("发现领地    {}  Lv.{level}", kind.name()));
    }
    travel.level = p.level;
    travel.north = q.north_open();
    travel.source = near.then_some(v.scene);
    travel.restriction = if automatic {
        Some("请先停止挂机")
    } else if h.combat.life <= 0 {
        Some("败北后无法传送")
    } else if h.recall.ticks > 0 {
        Some("归燕诀施展中")
    } else {
        None
    };
}

#[cfg(not(headless))]
include!("waypoints_transfer.rs");
pub(crate) fn destination(
    t: &Travel,
    s: Scene,
    (h, v, q, p): (&Hero, &Visit, &Quests, &Progress),
    automatic: bool,
    arenas: &mut Arenas,
) -> Result<Point, &'static str> {
    let invalid_departure = !t.tour
        && (t.source != Some(v.scene)
            || !Point::at(v.scene).is_some_and(|a| a.near(v.position(h)))
            || !h.grounded
            || h.combat.busy()
            || h.recall.ticks > 0
            || automatic);
    if t.blocked(s).is_some()
        || invalid_departure
        || h.combat.life <= 0
        || p.level < s.home().coach_level()
        || s == Scene::Field(Region::Gorge) && !q.north_open()
    {
        return Err("传送条件已改变，请重新确认");
    }
    let point = Point::at(s).ok_or("此处未开放")?;
    let pos = point.pos;
    let city = s.home();
    if !point.near(pos)
        || !crate::town::arrivals_clear(city.scene(), city.arrival())
        || arenas
            .get_mut(s)
            .mobs
            .iter()
            .any(|m| m.hp > 0 && (m.pos.xz() - s.origin().xz()).distance_squared(pos) < 4.)
    {
        return Err("落点受阻，请稍后重试");
    }
    Ok(point)
}
pub(crate) fn arrive(t: &mut Travel, h: &mut Hero, v: &mut Visit, point: Point) {
    let s = point.scene;
    h.relocate(match s {
        Scene::Field(r) => Hero::field(r, point.pos),
        _ => Hero::in_city(s, point.pos),
    });
    *v = Visit {
        scene: s,
        ..default()
    };
    t.source = Some(s);
}

// Inlaid compass rose surrounded by eight short brass waymarks. Keep the
// lantern on the shoulder, clear of the actual landing circle.
pub(crate) fn landmark(mesh: &mut crate::court::geometry::Stonework, scene: Scene) {
    let Some(point) = Point::at(scene) else {
        return;
    };
    let at = vec3(point.pos.x, 0.03, point.pos.y);
    let brass = 0xe3ad56;
    let jade = 0x48b8a4;
    let stone = 0x344454;
    mesh.ring(at, 1.32, 0.11, 16, stone);
    mesh.ring(at + Vec3::Y * 0.004, 1.29, 0.037, 16, brass);
    mesh.ring(at, 0.91, 0.05, 8, jade);
    for n in 0..8 {
        let d = crate::court::geometry::polar(n as f32 * std::f32::consts::FRAC_PI_4);
        let v = d.cross(Vec3::Y) * 0.094;
        let t = at + d * 0.52;
        mesh.up(
            [t - v, t + v, at + d * if n % 2 == 0 { 0.85 } else { 0.68 }],
            if n % 2 == 0 { brass } else { jade },
        );
    }
    let post = at
        + if scene.is_city() {
            vec3(1.6, 0., -0.8)
        } else {
            vec3(1.95, 0., 0.)
        };
    for (h, k, r, b, col) in [
        (0., 0.19, 0.41, 0.32, stone),
        (0.19, 0.28, 0.34, 0.34, brass),
        (0.28, 1.04, 0.22, 0.18, stone),
        (1.04, 1.16, 0.27, 0.37, brass),
        (1.16, 1.64, 0.25, 0.24, 0xffdb85),
        (1.64, 1.71, 0.52, 0.51, brass),
        (1.71, 1.98, 0.52, 0.11, 0x136357),
        (1.98, 2.14, 0.12, 0.02, brass),
    ] {
        mesh.taper(post + Vec3::Y * h, post + Vec3::Y * k, r, b, 8, col);
    }
    for i in [-1., 1.] {
        for j in [-1., 1.] {
            mesh.block(
                post + vec3(i * 0.19, 1.39, j * 0.19),
                vec3(0.047, 0.48, 0.047),
                stone,
            );
        }
    }
}

#[cfg(all(test, not(headless)))]
mod tests;
