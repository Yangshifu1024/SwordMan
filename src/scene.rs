//! Separate simulation state for each occupied map instance.
use crate::enemy::Arena;
use bevy::prelude::*;
use std::collections::BTreeMap;

/// Courts share static geometry but never share guards across instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scene {
    Town,
    Chixia,
    Beiming,
    Field(Region),
    Court(u64),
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
}
impl City {
    pub fn scene(self) -> Scene {
        match self {
            Self::Qingmo => Scene::Town,
            Self::Chixia => Scene::Chixia,
            Self::Beiming => Scene::Beiming,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Qingmo => "青墨镇",
            Self::Chixia => "赤霞城",
            Self::Beiming => "北溟关",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Qingmo => "第一章　·　青墨镇",
            Self::Chixia => "第二章　·　赤霞城",
            Self::Beiming => "第三章　·　北溟关",
        }
    }
    pub fn inn(self) -> crate::character::InnId {
        use crate::character::InnId;
        match self {
            Self::Qingmo => InnId::RAIN,
            Self::Chixia => InnId::SUN,
            Self::Beiming => InnId::SNOW,
        }
    }
}
impl Scene {
    pub fn is_city(self) -> bool {
        matches!(self, Self::Town | Self::Chixia | Self::Beiming)
    }
    pub fn origin(self) -> Vec3 {
        match self {
            Self::Town => crate::town::ORIGIN,
            Self::Chixia => vec3(768., 0., 0.),
            Self::Beiming => vec3(1536., 0., 0.),
            Self::Court(_) => Vec3::ZERO,
            Self::Field(r) => r.origin(),
        }
    }
    pub fn home(self) -> City {
        match self {
            Self::Chixia => City::Chixia,
            Self::Beiming => City::Beiming,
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
        }
    }
    pub const ALL: [Self; 12] = [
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
}

impl Default for Arenas {
    fn default() -> Self {
        Self {
            next: 1,
            rooms: BTreeMap::from([
                (Scene::Town, Arena::default()),
                (Scene::Chixia, Arena::default()),
                (Scene::Beiming, Arena::default()),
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
            Scene::Field(r) => Arena::wild(r),
            _ => default(),
        })
    }

    pub fn vacant(&mut self, occupied: impl Fn(Scene) -> bool) {
        for (&scene, arena) in &mut self.rooms {
            if matches!(scene, Scene::Field(_)) && !occupied(scene) {
                arena.vacant_tick();
            }
        }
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
        self.rooms
            .retain(|&scene, _| !matches!(scene, Scene::Court(_)) || occupied(scene));
    }
}
