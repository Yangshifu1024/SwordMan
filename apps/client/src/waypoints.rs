//! Named destinations are persistent. Temporary arena instance numbers, UI rows
//! and scene coordinates are never used as discovery keys.
use crate::{
    auto::{Pilot, navigation},
    character::{Character, LocalPlayer},
    input::InputQueue,
    inventory::Bag,
    movement::Hero,
    panels::Panels,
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
    fn tick(&mut self, hostile: bool) {
        self.combat = if hostile {
            300
        } else {
            self.combat.saturating_sub(1)
        };
    }
}

pub(crate) fn install(app: &mut App) {
    app.init_resource::<Travel>()
        .add_systems(FixedUpdate, observe.after(crate::loot::settle))
        .add_systems(PreUpdate, transfer.after(crate::compass::navigate));
}

type Watch<'a> = (&'a Hero, &'a Visit, &'a Quests, &'a Progress, &'a Pilot);
fn observe(
    mut travel: ResMut<Travel>,
    local: Single<Watch, With<LocalPlayer>>,
    queue: Res<InputQueue>,
    arenas: Res<Arenas>,
    mut panels: ResMut<Panels>,
    loading: Option<Res<crate::loading::Loading>>,
    login: Option<Res<crate::login::Login>>,
) {
    if queue.paused || loading.is_some() || login.is_some() {
        return;
    }
    let (h, v, q, p, pilot) = *local;
    observe_actor(&mut travel, (h, v, q, p), pilot.enabled(), &arenas, |msg| {
        panels.notify(msg)
    });
}

pub(crate) fn observe_actor(
    travel: &mut Travel,
    (h, v, q, p): (&Hero, &Visit, &Quests, &Progress),
    automatic: bool,
    arenas: &Arenas,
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
    let hostile = h.combat.swing.is_some()
        || h.combat.wave.is_some()
        || struck
        || h.combat.stop > 0
        || matches!(v.scene, Scene::Field(_))
            && arenas
                .get(v.scene)
                .mobs
                .iter()
                .any(|m| m.hp > 0 && (m.windup > 0 || m.slash > 0 || m.can_target(h.feet(1.))));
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

type Passenger<'a> = (
    &'a Character,
    &'a mut Hero,
    &'a mut Visit,
    &'a Progress,
    &'a Bag,
    &'a Quests,
    &'a mut Pilot,
);
fn transfer(
    mut net: Option<ResMut<crate::multiplayer::Network>>,
    mut t: ResMut<Travel>,
    actor: Single<Passenger, With<LocalPlayer>>,
    mut arenas: ResMut<Arenas>,
    mut session: Option<ResMut<Session>>,
    mut panels: ResMut<Panels>,
    menu: Res<crate::settings::Menu>,
) {
    let Some(s) = t.request else { return };
    let (c, mut h, mut v, p, b, q, mut pilot) = actor.into_inner();
    if !v.map || panels.blocks() || menu.blocks_game() {
        t.cancel();
        return;
    }
    if matches!(s, Scene::Field(_)) && t.prepared != Some(s) {
        return;
    }
    t.cancel();
    let point = match destination(&t, s, (&h, &v, q, p), pilot.enabled(), &mut arenas) {
        Ok(point) => point,
        Err(error) => {
            panels.notify(error.into());
            return;
        }
    };
    if let Some(net) = net.as_deref_mut() {
        net.operations
            .push(crate::multiplayer::Operation::Waypoint(s));
        v.map = false;
        return;
    }
    let city = s.home();
    let region = if let Scene::Field(r) = s {
        Some(r)
    } else {
        None
    };
    if let Some(session) = session.as_deref_mut() {
        let mut next = crate::services::snapshot(c, &h, &v, p, b, q, Some(session));
        next.leader_waits = arenas.leader_waits();
        next.discovery = t.discovery.clone();
        next.auto = pilot.history();
        next.city = city;
        next.safe = city.arrival().to_array();
        next.region = region;
        if let Err(error) = session.write(next) {
            panels.notify(error);
            return;
        }
    }
    // Stop an ongoing patrol only after a successful tour transfer. Relocation
    // also clears the old attack and recall without resetting life or cooldowns.
    if t.tour && pilot.enabled() {
        pilot.stop("巡览传送，已停止挂机");
    }
    arrive(&mut t, &mut h, &mut v, point);
    panels.notify(format!("抵达    {}", point.name));
}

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
            || h.combat.swing.is_some()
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_save_separates_evidence_from_activation() {
        for r in Region::ALL {
            let mut p = Profile {
                city: r.city().home(),
                region: Some(r),
                ..default()
            };
            p.progress.level = 200;
            let mut travel = Travel::default();
            travel.restore(&p);
            assert!(travel.known(r.city()));
            assert!(travel.visited(Scene::Field(r)));
            assert!(!travel.discovery.territories.contains(&r));
            for other in Region::ALL {
                assert!(!travel.known(Scene::Field(other)))
            }
            assert!(travel.discovery.arrive(Scene::Field(r), true));
            assert!(!travel.discovery.arrive(Scene::Field(r), true));
            p.discovery = travel.discovery.clone();
            travel.restore(&serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap());
            assert!(travel.known(Scene::Field(r)));
            assert_eq!(travel.discovery.markers.len(), 1);
        }
    }
    #[test]
    fn entering_a_den_discovers_it_once_independently_of_the_road_marker() {
        let mut discovery = Discovery::default();
        for r in Region::ALL {
            assert!(Discovery::tour().territories.contains(&r));
            discovery.arrive(Scene::Field(r), false);
            assert!(!discovery.explore(r, r.entry()));

            let den = crate::wild::sites::leader(r);
            assert!(discovery.explore(r, den));
            assert!(!discovery.explore(r, den));
        }
        assert!(discovery.valid() && discovery.markers.is_empty());
        let restored: Discovery =
            serde_json::from_value(serde_json::to_value(&discovery).unwrap()).unwrap();
        assert_eq!(restored, discovery);
    }
    #[test]
    fn all_points_land_on_clear_approaches() {
        let mut names = BTreeSet::new();
        for p in Point::all() {
            assert!(names.insert(p.name));
            assert!(p.near(p.pos), "{p:?}");
            if let Scene::Field(r) = p.scene {
                assert!(!p.near(r.entry()));
                assert!(navigation::passable(p.scene, r.entry(), p.pos));
                assert!(
                    crate::enemy::Arena::wild(r)
                        .mobs
                        .iter()
                        .all(|m| (m.pos.xz() - r.origin().xz()).distance(p.pos) > 4.)
                );
            } else {
                assert!(crate::town::arrivals_clear(p.scene, p.pos));
            }
        }
        assert_eq!(names.len(), Region::ALL.len() + City::ALL.len());
    }
    #[test]
    fn travel_requires_two_points_and_five_seconds() {
        let mut t = Travel {
            source: Some(Scene::Town),
            level: 200,
            ..default()
        };
        t.discovery.arrive(Scene::Town, true);
        let dest = Scene::Field(Region::Chama);
        t.discovery.arrive(dest, false);
        assert!(t.blocked(dest).is_some());
        t.discovery.arrive(dest, true);
        t.tick(true);
        for _ in 0..299 {
            t.tick(false)
        }
        assert!(t.blocked(dest).is_some());
        t.tick(false);
        assert!(t.blocked(dest).is_none());
        t.request(dest);
        t.request(Scene::Town);
        assert_eq!(t.preparing(), Some(Region::Chama));
        t.cancel();
        assert!(!t.pending());
        t.discovery.arrive(Scene::Field(Region::Gorge), true);
        assert!(t.blocked(Scene::Field(Region::Gorge)).is_some());
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn prepared_passage_is_atomic_and_cancelable() {
    use crate::character::{CharacterId, WeaponId};
    let folder = std::env::temp_dir().join(format!("swordman-travel-{}", std::process::id()));
    let mut session = Session::open(folder.clone());
    session.enter("归舟").unwrap();
    let from = Scene::Town;
    let to = Scene::Field(Region::Chama);
    let mut travel = Travel {
        source: Some(from),
        level: 1,
        ..default()
    };
    for s in [from, to] {
        travel.discovery.arrive(s, true);
    }
    travel.request(to);
    let mut app = App::new();
    app.init_resource::<Panels>()
        .init_resource::<crate::settings::Menu>()
        .init_resource::<Arenas>()
        .insert_resource(session)
        .insert_resource(travel)
        .add_systems(Update, transfer);
    let e = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Character::swordsman(CharacterId(1), "归舟", WeaponId(1)),
            Hero::in_city(from, City::Qingmo.arrival()),
            Visit {
                map: true,
                ..Visit::start()
            },
            Progress::default(),
            Bag::default(),
            Quests::default(),
            Pilot::default(),
        ))
        .id();
    app.update();
    assert!(app.world().resource::<Travel>().pending());
    app.world_mut().get_mut::<Visit>(e).unwrap().map = false;
    app.update();
    assert!(!app.world().resource::<Travel>().pending());
    assert_eq!(app.world().get::<Visit>(e).unwrap().scene, from);
    let mut other = Session::open(folder.clone());
    other.enter("过客").unwrap();
    for conflict in [true, false] {
        if !conflict {
            app.world_mut().resource_mut::<Session>().reload();
        }
        app.world_mut().get_mut::<Visit>(e).unwrap().map = true;
        let mut t = app.world_mut().resource_mut::<Travel>();
        t.request(to);
        t.prepared = Some(to);
        app.update();
        let disk = Session::open(folder.clone());
        if conflict {
            assert_eq!(disk.snapshot(), other.snapshot());
            assert_eq!(app.world().get::<Visit>(e).unwrap().scene, from);
        } else {
            assert_eq!(app.world().get::<Visit>(e).unwrap().scene, to);
            assert_eq!(disk.snapshot().region, Some(Region::Chama));
            assert_eq!(disk.snapshot().inn, City::Qingmo.inn());
            assert_eq!(disk.snapshot().safe, City::Qingmo.arrival().to_array());
            app.update();
            assert_eq!(
                app.world().resource::<Session>().revision(),
                disk.revision()
            );
        }
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[cfg(test)]
fn tour_app() -> (App, Entity) {
    use crate::{input, save, terrain, town};
    let mut app = crate::tests::simulation();
    app.add_plugins(input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<Panels>()
        .add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    input::start_in_town(&mut app);
    save::install_tour(&mut app);
    install(&mut app);
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let id = app.world().resource_entity::<LocalPlayer>().unwrap();
    (app, id)
}

#[test]
fn tour_visits_every_playable_destination_with_a_fresh_temporary_hero() {
    use crate::progression::MAX_LEVEL;
    let (mut app, id) = tour_app();
    let actor = app.world().entity(id);
    let progress = actor.get::<Progress>().unwrap();
    assert_eq!(actor.get::<Character>().unwrap().name, "隼");
    assert_eq!(progress.level, MAX_LEVEL);
    assert_eq!(
        actor.get::<Hero>().unwrap().combat.life,
        progress.stats().max_life
    );
    assert!(actor.get::<Quests>().unwrap().north_open());
    assert!(!app.world().contains_resource::<crate::login::Login>());
    let travel = app.world().resource::<Travel>();
    assert_eq!(travel.source, Some(Scene::Town));
    assert_eq!(Point::all().count(), City::ALL.len() + Region::ALL.len());
    for point in Point::all() {
        assert!(travel.known(point.scene) && travel.visited(point.scene));
        if point.scene != Scene::Town {
            assert_eq!(travel.blocked(point.scene), None, "{point:?}");
        }
    }
    // Simulate only the renderer's ready signal. Use the real transfer,
    // fixed tick, checkpoint and arrival checks for every stop.
    for point in Point::all().skip(1).chain(Point::at(Scene::Town)) {
        app.world_mut().get_mut::<Visit>(id).unwrap().map = true;
        let mut t = app.world_mut().resource_mut::<Travel>();
        t.request(point.scene);
        assert!(t.pending(), "{point:?}");
        t.prepared = Some(point.scene);
        app.update();
        let visit = app.world().get::<Visit>(id).unwrap();
        assert_eq!(visit.scene, point.scene);
        assert!(
            visit
                .position(app.world().get::<Hero>(id).unwrap())
                .distance(point.pos)
                < 0.1
        );
        let session = app.world().resource::<Session>();
        assert_eq!(session.error, None);
        assert_eq!(session.snapshot().city, point.scene.home());
        assert_eq!(session.snapshot().discovery, Discovery::tour());
    }
}

#[test]
fn only_tour_can_leave_mid_attack_away_from_a_marker() {
    let (mut app, id) = tour_app();
    let dest = Scene::Field(Region::Palace);
    let start = Scene::Town;
    let mut h = app.world_mut().get_mut::<Hero>(id).unwrap();
    h.relocate(Hero::in_town(crate::town::SPAWN));
    let hp = h.combat.life - 5;
    h.combat.life = hp;
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::Space);
    keys.press(KeyCode::KeyJ);
    app.update();
    let hero = app.world().get::<Hero>(id).unwrap();
    assert!(!hero.grounded && hero.combat.swing.is_some());
    assert!(!Point::at(start).unwrap().near(Visit::local(hero)));
    let cooldown = hero.combat.cooldown;
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    keys.press(KeyCode::KeyM);
    app.update();
    assert!(app.world().get::<Visit>(id).unwrap().map);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();

    // An identical profile in normal play does not confer tour privileges.
    let snapshot = app.world().resource::<Session>().snapshot();
    let mut normal = Travel::default();
    normal.restore(&snapshot);
    normal.level = snapshot.progress.level;
    normal.north = snapshot.quests.north_open();
    normal.request(dest);
    assert!(!normal.pending());
    normal.source = Some(start);
    normal.tick(true);
    normal.request(dest);
    assert!(!normal.pending());
    // Even if conditions change after the original confirmation, the
    // pre-transfer check still rejects leaving an invalid source.
    normal.combat = 0;
    normal.request(dest);
    assert!(normal.pending());
    normal.prepared = Some(dest);
    let tour = app.world_mut().remove_resource::<Travel>().unwrap();
    app.insert_resource(normal);
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, start);
    assert!(!app.world().resource::<Travel>().pending());

    app.insert_resource(tour);
    let mut travel = app.world_mut().resource_mut::<Travel>();
    travel.tick(true);
    travel.request(Scene::Court(42));
    assert!(!travel.pending());
    travel.request(dest);
    assert!(travel.pending());
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, start);
    app.world_mut().resource_mut::<Travel>().prepared = Some(dest);
    app.update();
    let visit = app.world().get::<Visit>(id).unwrap();
    let h = app.world().get::<Hero>(id).unwrap();
    assert_eq!(visit.scene, dest);
    assert!(!visit.map && h.combat.swing.is_none() && h.combat.wave.is_none());
    assert_eq!(h.combat.life, hp);
    assert!(
        h.combat
            .cooldown
            .iter()
            .zip(cooldown)
            .all(|(&after, before)| after == before.saturating_sub(1))
    );
}

#[test]
fn tour_can_open_the_map_from_a_court_and_cancel_before_leaving() {
    let (mut app, id) = tour_app();
    let scene = app.world_mut().resource_mut::<Arenas>().enter(true);
    app.world_mut().entity_mut(id).insert((
        Visit {
            scene,
            court_origin: City::Beiming,
            ..default()
        },
        Hero::default(),
    ));
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyM);
    app.update();
    assert!(app.world().get::<Visit>(id).unwrap().map);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    let mut travel = app.world_mut().resource_mut::<Travel>();
    travel.request(Scene::Field(Region::Gorge));
    assert!(travel.pending());
    travel.cancel();
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, scene);
    app.world_mut()
        .resource_mut::<Travel>()
        .request(Scene::Beiming);
    app.update();
    assert_eq!(app.world().get::<Visit>(id).unwrap().scene, Scene::Beiming);
}
