use super::*;

#[test]
fn guards_and_both_boss_ranks_are_never_patrol_targets() {
    use crate::{enemy::Arena, wild::sites};
    for region in Region::ALL {
        let mut arena = Arena::wild(region);
        let anchor = sites::camps(region)
            .iter()
            .find(|s| !s.elite)
            .unwrap()
            .center;
        let camp = Camp {
            region,
            pos: anchor,
        };
        let hero = Hero::field(region, anchor);
        let mut pilot = Pilot {
            radius: 10,
            ..default()
        };
        pilot.toggle();
        // Move one ordinary escort off its static reservation to the current
        // training camp, as can happen after a player draws it down the road.
        let guard = arena
            .mobs
            .iter_mut()
            .find(|m| m.protected_pack() && !m.elite())
            .unwrap();
        guard.pos = hero.feet(1.);
        pilot.hunt(camp, anchor, &hero, 1, &arena.mobs);
        assert!(
            pilot.target.is_none(),
            "{region:?}: picked a moving guard or a guarded target"
        );
        arena.mobs.retain(|m| !m.protected_pack());
        pilot.hunt(camp, anchor, &hero, 1, &arena.mobs);
        assert!(
            pilot.target.is_some(),
            "{region:?}: no valid ordinary target"
        );
        let mut arena = Arena::wild(region);
        arena.mobs.retain(|m| m.protected_pack());
        assert!(!recommend::can_respawn(camp, 400., 1, &arena.mobs));
    }
}

#[test]
fn steer_retargets_and_throttles_replans_without_dropping_direction() {
    use crate::{enemy::Arena, wild::sites};
    let region = Region::Chama;
    let scene = Scene::Field(region);
    let mobs = Arena::wild(region).mobs;
    let pos = sites::camps(region)
        .iter()
        .find(|s| !s.elite)
        .unwrap()
        .center;
    let mut pilot = Pilot::default();
    pilot.toggle();
    pilot.checkpoint = pos;

    let goal = pos + vec2(10., 0.);
    assert!(pilot.steer(scene, pos, goal, 0.6, &mobs).is_some());
    assert_eq!(pilot.replan_cooldown, 12);

    // 轻微偏移应直接局部修补，不触发重新规划（冷却仅按步递减）。
    let nudged = goal + vec2(0.65, 0.);
    assert!(pilot.steer(scene, pos, nudged, 0.6, &mobs).is_some());
    assert_eq!(pilot.goal, nudged);
    assert_eq!(pilot.replan_cooldown, 11);

    // 冷却期内大幅变更目标仍保留旧路径并输出方向，避免卡顿或丢方向。
    let far = pos + vec2(0., 10.);
    assert!(pilot.steer(scene, pos, far, 0.6, &mobs).is_some());
    assert_eq!(pilot.goal, nudged);
    assert_eq!(pilot.replan_cooldown, 10);

    // 等待冷却归零后触发重规划并更新目标。
    for _ in 0..10 {
        let _ = pilot.steer(scene, pos, far, 0.6, &mobs);
    }
    assert_eq!(pilot.goal, far);
    assert_eq!(pilot.replan_cooldown, 12);
}
