use super::*;
use crate::{scene::Region, terrain};

#[test]
fn sealed_court_keeps_the_boss_leash_free_of_pillars_and_respawns() {
    let r = Region::Sun;
    let (boss, packs) = PLAN.camps.split_last().unwrap();
    assert_eq!(boss.center, SUN_HOME);
    assert_eq!(boss.kinds, &[SunLord]);
    assert!(packs.iter().all(|c| c.center.y < SUN_HOME.y - 26.));
    assert!(packs.iter().any(|c| c.kinds.contains(&SealKeeper)));
    for i in 0..144 {
        let a = Vec2::from_angle(i as f32 * TAU / 144.);
        for radius in 0..=14 {
            let p = SUN_HOME + a * radius as f32;
            assert!(r.walkable(p) && r.clear_line(SUN_HOME, p), "blocked at {p}");
            assert_eq!(terrain::height(r, p), 0.);
        }
    }
}
