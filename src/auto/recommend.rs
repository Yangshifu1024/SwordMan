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
    // Chama's packs live directly in Arena::wild. Read the active arena
    // without allocating any remote encounters or consuming a MobId.
    let road = mobs.iter().filter_map(|m| {
        if camp.region != Region::Chama || m.protected_pack() {
            return None;
        }
        let pos = m.home?.destination() - camp.region.origin().xz();
        (!navigation::protected(Scene::Field(camp.region), pos, mobs)).then_some(Stop {
            region: camp.region,
            pos,
            level: m.level,
        })
    });
    let planned = Region::ALL
        .into_iter()
        .filter(|r| r.city().home().coach_level() <= level && (*r != Region::Gorge || north_open))
        .flat_map(|region| {
            let original = terrain::camps(region)
                .unwrap_or_default()
                .iter()
                .filter(move |c| !region.expanded() && ordinary(c))
                .map(move |c| Stop {
                    region,
                    pos: c.center,
                    level: c.level,
                });
            let fresh = crate::wild::sites::camps(region)
                .iter()
                .filter(move |s| region.expanded() && !s.elite && !terrain::perch(region, s.center))
                .map(move |s| Stop {
                    region,
                    pos: s.center,
                    level: crate::wild::formation::level(region, s),
                });
            original.chain(fresh)
        });
    road.chain(planned)
        .filter(|stop| eligible(level, stop.level))
        .min_by_key(|stop| {
            (
                stop.level.abs_diff(level),
                stop.region != camp.region,
                stop.region.city() != camp.region.city(),
                stop.pos.distance_squared(camp.pos) as u32,
            )
        })
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::Arena;
    #[test]
    fn cooldown_and_radius_do_not_impersonate_an_outgrown_camp() {
        let mut arena = Arena::wild(Region::Sun);
        let mob = arena.mobs.iter_mut().find(|m| m.level == 96).unwrap();
        let mut camp = Camp {
            region: Region::Sun,
            pos: mob.home.unwrap().destination() - Region::Sun.origin().xz(),
        };
        mob.hp = 0;
        mob.pos += Vec3::X * 30.;
        let mobs = std::slice::from_ref(mob);
        assert!(can_respawn(camp, 10., 106, mobs));
        assert!(!can_respawn(camp, 10., 107, mobs));
        camp.pos.x += 14.;
        assert!(!can_respawn(camp, 10., 106, mobs));
        assert!(can_respawn(camp, 16., 106, mobs));
    }
    #[test]
    fn cap_tracks_ordinary_camps_not_the_boss_or_the_region_label() {
        let camp = Camp {
            region: Region::Pine,
            pos: Vec2::ZERO,
        };
        let highest = Region::ALL
            .into_iter()
            .filter_map(terrain::camps)
            .flatten()
            .filter(|c| ordinary(c))
            .map(|c| c.level)
            .max()
            .unwrap();
        assert_eq!(best(camp, highest + 10, true, &[]).unwrap().level, highest);
        assert!(hint(camp, highest + 11, true, &[]).contains("暂无适级营地"));
        assert!(hint(camp, 49, false, &[]).contains("北闸"));
        assert_eq!(best(camp, 49, true, &[]).unwrap().region, Region::Gorge);
        assert_eq!(best(camp, 50, false, &[]).unwrap().region, Region::Canyon);
        assert!(hint(camp, 96, false, &[]).contains("日轮遗址"));
    }
}
