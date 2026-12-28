//! Service providers use the same local coordinates for art, targeting and wayfinding.
#[cfg(not(headless))]
mod gesture;
#[cfg(not(headless))]
pub mod preview;
#[cfg(not(headless))]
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
#[cfg(not(headless))]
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

pub fn nearby_in_reach(hero: &Hero, visit: &Visit) -> bool {
    if hero.combat.life <= 0 {
        return false;
    }
    let p = hero.feet(1.);
    match visit.scene {
        Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
            let local = visit.position(hero);
            Npc::ALL
                .into_iter()
                .any(|npc| (npc.position() - local).length_squared() <= REACH * REACH)
        }
        Scene::Field(r) => {
            let place = match r {
                Region::Chama => DRIVER,
                Region::Reed => FERRY,
                _ => return false,
            };
            let local = (p - r.origin()).xz();
            local.distance(place) <= REACH && r.clear_line(local, place)
        }
        _ => false,
    }
}

pub fn nearby(hero: &Hero, visit: &Visit) -> Option<Npc> {
    let p = hero.feet(1.);
    let local_y = p.y - visit.scene.origin().y;
    if hero.combat.life <= 0
        || !hero.grounded
        || !(-0.6..=0.95).contains(&local_y)
    {
        return None;
    }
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

#[cfg(not(headless))]
include!("residents_desktop.rs");

#[cfg(all(test, not(headless)))]
mod tests;
