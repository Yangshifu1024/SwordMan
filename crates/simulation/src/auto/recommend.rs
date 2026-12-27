//! Advice only. Neither the anchor nor the controller's travel phase changes.
use super::{Camp, Region, Scene, navigation};
use crate::{enemy::Demon, inventory::EnemyRank, terrain};
use bevy::prelude::*;

pub(super) const RELOCATE: &str = "本处无适级目标";

pub(super) fn eligible(hero: u16, enemy: u16) -> bool {
    enemy.saturating_add(10) >= hero
}

// A dead or chasing enemy can still return. Use its spawn point, not its
// current position, and the same radius as the running hunt.
pub(super) fn can_respawn(camp: Camp, radius: f32, level: u16, mobs: &[Demon]) -> bool {
    let anchor = camp.pos + camp.region.origin().xz();
    mobs.iter().any(|m| {
        !m.protected_pack()
            && eligible(level, m.level)
            && m.home
                .is_some_and(|home| home.destination().distance_squared(anchor) <= radius * radius)
    })
}

fn ordinary(c: &terrain::Camp) -> bool {
    c.kinds
        .iter()
        .take(c.count)
        .any(|k| matches!(k.rank(), EnemyRank::Normal | EnemyRank::Enhanced))
}

#[derive(Clone, Copy)]
struct Stop {
    region: Region,
    pos: Vec2,
    level: u16,
}

fn best(camp: Camp, level: u16, north_open: bool, mobs: &[Demon]) -> Option<Stop> {
    // Recommendations use the same anchors as navigation, including
    // Chama. Never create remote encounters or consume a MobId for advice.
    let occupied = navigation::exclusions(Scene::Field(camp.region), mobs);
    let planned = Region::ALL
        .into_iter()
        .filter(|r| r.city().home().coach_level() <= level && (*r != Region::Gorge || north_open))
        .flat_map(|region| {
            crate::wild::sites::camps(region)
                .iter()
                .filter(move |s| !s.elite && !terrain::perch(region, s.center))
                .map(move |s| Stop {
                    region,
                    pos: s.center,
                    level: crate::wild::formation::level(region, s),
                })
        });
    planned
        .filter(|stop| eligible(level, stop.level))
        .filter(|stop| stop.region != camp.region || !occupied.contains(stop.pos))
        .min_by_key(|stop| {
            (
                stop.level.abs_diff(level),
                stop.region != camp.region,
                stop.region.city() != camp.region.city(),
                stop.pos.distance_squared(camp.pos) as u32,
            )
        })
}

#[cfg(not(headless))]
pub(super) fn hint(camp: Camp, level: u16, north_open: bool, mobs: &[Demon]) -> String {
    let Some(stop) = best(camp, level, north_open, mobs) else {
        if !north_open && best(camp, level, true, mobs).is_some() {
            return "北闸未开 · 请先交付松烟与红绳线索".into();
        }
        return "暂无适级营地 · 等待中".into();
    };
    let center = stop.pos;
    let camps = terrain::camps(stop.region).unwrap_or_default();
    let markers = if stop.region == Region::Chama {
        &crate::town::atlas::CHAMA[..]
    } else {
        terrain::stops(stop.region)
    };
    let place = markers
        .iter()
        .skip(1) // town exit
        .filter(|(_, p)| !camps.iter().any(|c| c.center == *p && !ordinary(c)))
        .min_by_key(|(_, p)| p.distance_squared(center) as u32)
        .map_or_else(
            || format!("东{:+.0} 南{:+.0}", center.x, center.y),
            |(name, pos)| {
                let delta = center - *pos;
                if delta.length() < 6. {
                    return (*name).to_owned();
                }
                let dir = ["东", "东南", "南", "西南", "西", "西北", "北", "东北"];
                let i = (delta.to_angle() / std::f32::consts::FRAC_PI_4).round() as i32;
                format!("{name}{}", dir[i.rem_euclid(8) as usize])
            },
        );
    format!(
        "手动前往 {}·{} Lv.{}",
        stop.region.name(),
        place,
        stop.level
    )
}

#[cfg(all(test, not(headless)))]
mod tests;
