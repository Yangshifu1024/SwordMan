use super::*;

impl Region {
    pub fn near_gate(pos: Vec2) -> Option<Self> {
        Self::ALL.into_iter().find(|r| pos.distance(r.gate()) < 4.5)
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

#[test]
#[ignore = "Vacant map maintenance only, excludes occupied simulation and rendering"]
fn vacant_cost() {
    use std::{hint::black_box, time::Instant};
    for count in [1, 12] {
        for waiting in [false, true] {
            let mut arenas = Arenas::default();
            for &region in &Region::ALL[..count] {
                arenas.get_mut(Scene::Field(region));
            }
            if waiting {
                let waits = Region::ALL[..count].iter().map(|&r| (r, 12_000)).collect();
                arenas.restore_leaders(&waits);
            }
            let start = Instant::now();
            for _ in 0..6_000 {
                black_box(&mut arenas).vacant(|_| false);
            }
            let us = start.elapsed().as_micros();
            eprintln!("vacant {count} {waiting} {us}");
            for &r in &Region::ALL[..count] {
                assert_eq!(arenas.leader_wait(r), if waiting { 6_000 } else { 0 });
            }
        }
    }
}
