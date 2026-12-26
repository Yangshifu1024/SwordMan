//! Separate simulation state for each occupied map instance.
use crate::enemy::Arena;
use bevy::prelude::*;
use std::collections::BTreeMap;

/// Courts share static geometry but never share guards across instances.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Scene {
    Town,
    Chixia,
    Beiming,
    Tianque,
    Field(Region),
    Court(u64),
    Trial(u64, crate::endgame::Trial),
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum Region {
    #[default]
    Chama,
    Pine,
    Reed,
    Gorge,
    Sun,
    Dunes,
    Canyon,
    Frost,
    Lake,
    Mine,
    Ridge,
    Palace,
    Skyway,
    Stars,
    Tombs,
    Citadel,
    Empyrean,
}
/// Persistent home of a safe point, independent of both the temporary
/// instance a player is visiting and the inn bound to their recall.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum City {
    #[default]
    Qingmo,
    Chixia,
    Beiming,
    Tianque,
}
impl City {
    pub fn scene(self) -> Scene {
        match self {
            Self::Qingmo => Scene::Town,
            Self::Chixia => Scene::Chixia,
            Self::Beiming => Scene::Beiming,
            Self::Tianque => Scene::Tianque,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Qingmo => "青墨镇",
            Self::Chixia => "赤霞城",
            Self::Beiming => "北溟关",
            Self::Tianque => "天阙城",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Qingmo => "第一章　·　青墨镇",
            Self::Chixia => "第二章　·　赤霞城",
            Self::Beiming => "第三章　·　北溟关",
            Self::Tianque => "第四章　·　天阙城",
        }
    }
    pub fn inn(self) -> crate::character::InnId {
        use crate::character::InnId;
        match self {
            Self::Qingmo => InnId::RAIN,
            Self::Chixia => InnId::SUN,
            Self::Beiming => InnId::SNOW,
            Self::Tianque => InnId::CLOUD,
        }
    }
}
impl Scene {
    pub fn is_city(self) -> bool {
        matches!(
            self,
            Self::Town | Self::Chixia | Self::Beiming | Self::Tianque
        )
    }
    pub fn origin(self) -> Vec3 {
        match self {
            Self::Town => crate::town::ORIGIN,
            Self::Chixia => vec3(768., 0., 0.),
            Self::Beiming => vec3(1536., 0., 0.),
            Self::Tianque => vec3(2304., 0., 0.),
            Self::Court(_) => Vec3::ZERO,
            Self::Trial(_, kind) => kind.origin(),
            Self::Field(r) => r.origin(),
        }
    }
    pub fn home(self) -> City {
        match self {
            Self::Chixia => City::Chixia,
            Self::Beiming => City::Beiming,
            Self::Tianque => City::Tianque,
            Self::Field(r) => r.city().home(),
            _ => City::Qingmo,
        }
    }
    pub fn gates(self) -> impl Iterator<Item = Region> {
        Region::ALL.into_iter().filter(move |r| r.city() == self)
    }
    pub fn gate_at(self, p: Vec2) -> Option<Region> {
        self.gates().find(|r| p.distance(r.gate()) < 4.5)
    }
}
impl Region {
    pub fn city(self) -> Scene {
        match self {
            Self::Chama | Self::Pine | Self::Reed | Self::Gorge => Scene::Town,
            Self::Canyon | Self::Dunes | Self::Sun => Scene::Chixia,
            Self::Frost | Self::Lake | Self::Mine | Self::Ridge | Self::Palace => Scene::Beiming,
            Self::Skyway | Self::Stars | Self::Tombs | Self::Citadel | Self::Empyrean => {
                Scene::Tianque
            }
        }
    }
    pub const ALL: [Self; 17] = [
        Self::Chama,
        Self::Pine,
        Self::Reed,
        Self::Gorge,
        Self::Canyon,
        Self::Dunes,
        Self::Sun,
        Self::Frost,
        Self::Lake,
        Self::Mine,
        Self::Ridge,
        Self::Palace,
        Self::Skyway,
        Self::Stars,
        Self::Tombs,
        Self::Citadel,
        Self::Empyrean,
    ];
    pub fn origin(self) -> Vec3 {
        match self {
            Self::Chama => vec3(0., 0., 96.),
            Self::Pine => vec3(-256., 0., -118.),
            Self::Reed => vec3(256., 0., 110.),
            Self::Gorge => vec3(0., 0., -350.),
            Self::Sun => vec3(768., 0., -350.),
            Self::Dunes => vec3(1024., 0., -135.),
            Self::Canyon => vec3(512., 0., -135.),
            Self::Frost => vec3(1280., 0., -135.),
            Self::Lake => vec3(1792., 0., -135.),
            Self::Mine => vec3(1280., 0., -440.),
            Self::Ridge => vec3(1536., 0., -350.),
            Self::Palace => vec3(1792., 0., -440.),
            Self::Skyway => vec3(2048., 0., -135.),
            Self::Stars => vec3(2560., 0., -135.),
            Self::Tombs => vec3(2048., 0., -440.),
            Self::Citadel => vec3(2560., 0., -440.),
            Self::Empyrean => vec3(2304., 0., -350.),
        }
    }
    pub fn entry(self) -> Vec2 {
        vec2(0., 5.)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Chama => "茶马古道",
            Self::Pine => "松烟岭",
            Self::Reed => "白芦渡",
            Self::Gorge => "沉砚峡",
            Self::Sun => "日轮遗址",
            Self::Dunes => "流沙古道",
            Self::Canyon => "赤岩峡道",
            Self::Frost => "寒松林",
            Self::Lake => "冰镜湖",
            Self::Mine => "断剑矿窟",
            Self::Ridge => "伏龙雪岭",
            Self::Palace => "玄冰地宫",
            Self::Skyway => "云栈古道",
            Self::Stars => "悬星群岛",
            Self::Tombs => "万剑冢",
            Self::Citadel => "九霄禁庭",
            Self::Empyrean => "天外秘境",
        }
    }
    pub fn levels(self) -> (u16, u16) {
        match self {
            Self::Chama => (1, 15),
            Self::Pine => (12, 30),
            Self::Reed => (15, 35),
            Self::Gorge => (30, 50),
            Self::Sun => (80, 100),
            Self::Dunes => (65, 85),
            Self::Canyon => (51, 70),
            Self::Frost => (101, 115),
            Self::Lake => (110, 125),
            Self::Mine => (120, 135),
            Self::Ridge => (130, 145),
            Self::Palace => (140, 150),
            Self::Skyway => (151, 165),
            Self::Stars => (160, 175),
            Self::Tombs => (170, 185),
            Self::Citadel => (180, 195),
            Self::Empyrean => (190, 200),
        }
    }
    pub fn gate(self) -> Vec2 {
        match self {
            Self::Chama => vec2(0., 57.),
            Self::Pine => vec2(-69., 0.),
            Self::Reed => vec2(77., 0.),
            Self::Gorge => vec2(0., -46.),
            Self::Sun => vec2(0., -46.),
            Self::Dunes => vec2(77., 0.),
            Self::Canyon => vec2(-69., 0.),
            Self::Frost => vec2(-69., 0.),
            Self::Lake => vec2(77., 0.),
            Self::Mine => vec2(-55., -40.),
            Self::Ridge => vec2(0., -46.),
            Self::Palace => vec2(51., -43.),
            Self::Skyway => vec2(-69., 0.),
            Self::Stars => vec2(77., 0.),
            Self::Tombs => vec2(-55., -40.),
            Self::Citadel => vec2(51., -43.),
            Self::Empyrean => vec2(0., -46.),
        }
    }
    #[cfg(test)]
    pub fn near_gate(pos: Vec2) -> Option<Self> {
        Self::ALL.into_iter().find(|r| pos.distance(r.gate()) < 4.5)
    }
}
impl Default for Scene {
    fn default() -> Self {
        Self::Court(0)
    }
}

#[derive(Resource)]
pub struct Arenas {
    next: u64,
    rooms: BTreeMap<Scene, Arena>,
    // Only for maps not yet instantiated after login. Once a field is loaded
    // its leader's Home owns the timer, including when the player leaves.
    dormant: LeaderWaits,
}

pub(crate) type LeaderWaits = BTreeMap<Region, u16>;

impl Default for Arenas {
    fn default() -> Self {
        Self {
            next: 1,
            dormant: default(),
            rooms: BTreeMap::from([
                (Scene::Town, Arena::default()),
                (Scene::Chixia, Arena::default()),
                (Scene::Beiming, Arena::default()),
                (Scene::Tianque, Arena::default()),
                (Scene::default(), Arena::default()),
            ]),
        }
    }
}

impl Arenas {
    pub fn get(&self, scene: Scene) -> &Arena {
        &self.rooms[&scene]
    }

    pub fn get_mut(&mut self, scene: Scene) -> &mut Arena {
        self.rooms.entry(scene).or_insert_with(|| match scene {
            Scene::Field(r) => {
                let mut arena = Arena::wild(r);
                if let Some(wait) = self.dormant.remove(&r) {
                    resume_wait(&mut arena, wait);
                }
                arena
            }
            _ => default(),
        })
    }

    pub(crate) fn restore_leaders(&mut self, waits: &LeaderWaits) {
        self.dormant.clone_from(waits);
        for (&scene, arena) in &mut self.rooms {
            if let Scene::Field(r) = scene
                && let Some(wait) = self.dormant.remove(&r)
            {
                resume_wait(arena, wait);
            }
        }
    }

    pub(crate) fn leader_wait(&self, r: Region) -> u16 {
        if let Some(&wait) = self.dormant.get(&r) {
            return wait;
        }
        self.rooms
            .get(&Scene::Field(r))
            .and_then(|a| a.mobs.iter().find(|m| m.kind.is_leader() && m.hp == 0))
            .and_then(|m| m.home)
            .map_or(0, |home| home.wait)
    }

    pub(crate) fn leader_waits(&self) -> LeaderWaits {
        Region::ALL
            .into_iter()
            .filter_map(|r| {
                let wait = self.leader_wait(r);
                (wait > 0).then_some((r, wait))
            })
            .collect()
    }

    pub fn vacant(&mut self, occupied: impl Fn(Scene) -> bool) {
        // Players entering a field this step will tick it in Arena::advance.
        self.dormant.retain(|&r, wait| {
            if !occupied(Scene::Field(r)) {
                *wait -= 1;
            }
            *wait > 0
        });
        for (&scene, arena) in &mut self.rooms {
            if !occupied(scene) {
                arena.arrows.clear();
                arena.flashes.clear();
                arena.pictures.clear();
            }
            if matches!(scene, Scene::Field(_)) && !occupied(scene) {
                arena.vacant_tick();
            }
        }
    }
    #[cfg(any(test, headless))]
    pub(crate) fn active_group(&self, scene: Scene) -> bool {
        self.rooms
            .get(&scene)
            .and_then(|a| a.trial.as_ref())
            .is_some_and(|r| r.shared && r.phase != crate::endgame::arena::Phase::Cleared)
    }

    pub fn trial(&mut self, kind: crate::endgame::Trial) -> Scene {
        let scene = Scene::Trial(self.next, kind);
        self.next += 1;
        self.rooms.insert(scene, default());
        scene
    }
    pub fn enter(&mut self, challenge: bool) -> Scene {
        let scene = Scene::Court(self.next);
        self.next += 1;
        self.rooms.insert(
            scene,
            if challenge {
                Arena::battle()
            } else {
                Arena::default()
            },
        );
        scene
    }

    pub fn restart(&mut self, previous: Scene) -> Scene {
        // Command consumption precedes the first simulation step. A new
        // participant's empty practice court may not have been allocated yet.
        let challenge = self
            .rooms
            .get(&previous)
            .is_some_and(|arena| !arena.mobs.is_empty());
        self.enter(challenge)
    }

    pub fn retain_occupied(&mut self, occupied: impl Fn(Scene) -> bool) {
        self.rooms.retain(|&scene, _| {
            !matches!(scene, Scene::Court(_) | Scene::Trial(..)) || occupied(scene)
        });
    }
}

fn resume_wait(arena: &mut Arena, wait: u16) {
    if let Some(m) = arena.mobs.iter_mut().find(|m| m.kind.is_leader())
        && let Some(home) = &mut m.home
    {
        // Suppress the initial spawn without playing death or emitting a kill.
        m.hp = 0;
        m.fallen = 0;
        home.active = false;
        home.chase = false;
        home.wait = wait;
    }
}

#[test]
fn restoring_a_preloaded_leader_touches_only_its_home_and_counts_each_step_once() {
    for r in Region::ALL {
        let mut arenas = Arenas::default();
        let scene = Scene::Field(r);
        let a = arenas.get_mut(scene);
        a.mobs.reverse();
        let other_lives = |arena: &Arena| {
            arena
                .mobs
                .iter()
                .filter(|m| !m.kind.is_leader())
                .map(|m| (m.id(), m.hp))
                .collect::<Vec<_>>()
        };
        let original = other_lives(a);
        let old = a.mobs.iter().find(|m| m.kind.is_leader()).unwrap().id();
        arenas.restore_leaders(&LeaderWaits::from([(r, 3)]));
        assert_eq!(arenas.leader_wait(r), 3);
        arenas.vacant(|s| s == scene);
        assert_eq!(arenas.leader_wait(r), 3);
        for left in (0..3).rev() {
            arenas.vacant(|_| false);
            assert_eq!(arenas.leader_wait(r), left);
        }
        let a = arenas.get(scene);
        let leader = a.mobs.iter().find(|m| m.kind.is_leader()).unwrap();
        assert_ne!(leader.id(), old);
        assert_eq!(leader.hp, leader.max);
        assert_eq!(other_lives(a), original);
        assert!(arenas.leader_waits().is_empty());
    }
}
