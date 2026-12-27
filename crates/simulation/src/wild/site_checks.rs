//! Exercise each authored point against production collision, targeting and
//! respawning, even when a chapter is still using the old field roster.
use super::*;
use crate::{
    auto::navigation,
    character::CharacterId,
    combat::Combat,
    inventory::EnemyRank,
    residents::{DRIVER, FERRY},
    scene::Scene,
    terrain,
    waypoints::Point,
};
use std::collections::HashSet;

fn target(r: Region, p: Vec2, combat: &mut Combat) -> Target<'_> {
    Target {
        id: CharacterId(1),
        pos: r.origin() + vec3(p.x, terrain::height(r, p), p.y),
        combat,
    }
}

#[test]
fn each_site_is_clear_reachable_and_outside_reservations() {
    for r in Region::ALL {
        let scene = Scene::Field(r);
        let entry = Point::at(scene).unwrap().pos;
        let leader = sites::leader(r);
        assert!(r.spawnable(leader) && !terrain::perch(r, leader));
        let mut ids = HashSet::new();
        let camps = sites::camps(r);
        for (i, camp) in camps.iter().enumerate() {
            assert!(ids.insert(camp.id) && usize::from(camp.id) < camps.len());
            assert!(camp.center.distance(leader) >= 28.);
            assert!(r.spawnable(camp.center));
            for other in &camps[..i] {
                let min = if camp.elite || other.elite { 24. } else { 18. };
                assert!(
                    camp.center.distance(other.center) >= min,
                    "{r:?} camps {i} and {}",
                    other.id
                );
            }
            for (j, &p) in camp.points.iter().enumerate() {
                assert!(camp.points[..j].iter().all(|q| p.distance(*q) >= 1.8));
                assert!(p.distance(camp.center) <= 5.5);
                assert!(r.spawnable(p) && terrain::same_bank(r, p, camp.center));
                assert!(p.y >= 18. && p.distance(entry) >= 14. && !terrain::crossing(r, p));
                assert!(r != Region::Chama || p.distance(DRIVER) >= 10.);
                assert!(r != Region::Reed || p.distance(FERRY) >= 10.);
                assert!(r.boss_home().is_none_or(|b| p.y < b.y - 26.));
                assert!(r.clear_line(p, camp.center));
                assert!(
                    navigation::passable(scene, p, camp.center),
                    "{r:?} camp {i} at {p}"
                );
            }
        }
    }
}

#[test]
fn every_home_can_repopulate_in_place_without_reusing_a_life() {
    for r in Region::ALL {
        let mut arena = formation::populate(r);
        let mut combat = Combat::default();
        arena.mobs.reverse(); // No lookup by current vector position.
        for i in 0..arena.mobs.len() {
            let m = &arena.mobs[i];
            let home = m.home.unwrap();
            let old = m.id();
            let pos = m.pos;
            let shape = (m.kind, m.level);
            assert!(
                home.in_bounds(home.pos),
                "{r:?} {:?} at {}",
                m.kind,
                home.pos
            );
            assert_eq!(pos.xz(), home.destination());
            if m.kind.is_boss() {
                continue;
            }
            if !home.leader {
                let site = sites::camps(r)
                    .iter()
                    .find(|s| usize::from(s.id) == home.pack)
                    .unwrap();
                assert!(site.points.contains(&home.pos));
                assert_eq!(home.guarded, site.elite);
            }
            arena.mobs[i].hp = 0;
            assert!(!home.valid(home.pos, &[target(r, home.pos, &mut combat)], &arena.mobs));
            assert!(home.valid(home.pos, &[], &arena.mobs));
            arena.mobs[i].home.as_mut().unwrap().wait = 1;
            arena.wild.as_mut().unwrap().mark_active();
            arena.vacant_tick();
            let born = &arena.mobs[i];
            assert_ne!(born.id(), old);
            assert_eq!(born.pos, pos);
            assert_eq!((born.kind, born.level), shape);
            assert_eq!(born.home.unwrap().pack, home.pack);
        }
    }
}

#[test]
fn first_alert_at_each_center_stays_local_and_releases_at_the_gate() {
    for r in Region::ALL {
        let mut arena = formation::populate(r);
        let pop = arena.wild.as_mut().unwrap();
        let mut combat = Combat::default();
        for camp in sites::camps(r) {
            pop.prepare(&mut arena.mobs, &[target(r, camp.center, &mut combat)]);
            assert_eq!(
                pop.alerts.iter().filter(|&&a| a).count(),
                1,
                "{r:?} {}",
                camp.center
            );
            assert!(pop.alerts[usize::from(camp.id)]);
            assert_eq!(
                arena.mobs.iter().filter(|m| m.home.unwrap().chase).count(),
                8
            );
            pop.prepare(&mut arena.mobs, &[target(r, r.entry(), &mut combat)]);
            assert!(pop.alerts.iter().all(|&a| !a));
        }
    }
}

#[test]
fn original_officers_still_hold_their_marked_posts() {
    for r in Region::ALL {
        let arena = formation::populate(r);
        let old = if r == Region::Chama {
            vec![
                (WolfKing, vec2(-78., 61.)),
                (Chief, vec2(59., 89.)),
                (Iron, vec2(5., 208.)),
            ]
        } else {
            terrain::camps(r)
                .unwrap()
                .iter()
                .filter(|c| c.kinds[0].rank() == EnemyRank::Elite)
                .map(|c| (c.kinds[0], c.center))
                .collect()
        };
        for &(kind, pos) in &old {
            let matches = arena.mobs.iter().filter(|m| m.kind == kind);
            assert!(
                matches.clone().any(|m| m.home.unwrap().pos == pos),
                "{r:?} {kind:?} at {pos}"
            );
            assert_eq!(
                matches.count(),
                old.iter().filter(|&&(k, _)| k == kind).count()
            );
        }
    }
}
