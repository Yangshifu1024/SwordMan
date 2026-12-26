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
