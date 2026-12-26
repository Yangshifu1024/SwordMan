use super::*;
use crate::{scene::Region, terrain};

#[test]
fn fresh_water_stays_off_the_trails_and_both_oases_have_banks() {
    let r = Region::Dunes;
    for center in OASES {
        assert!(terrain::water(r, center) && !r.walkable(center));
        for (z, x, w) in SHELVES {
            for side in [-1., 1.] {
                let edge = center + vec2(x + w * 0.5 * side, z);
                assert!(terrain::water(r, edge - Vec2::X * side));
                assert!(!terrain::water(r, edge + Vec2::X * side));
            }
        }
    }
    assert_eq!(SUPPLY.first(), Some(&MAIN[5]));
    assert_eq!(SUPPLY.last(), Some(&MAIN[10]));
    let elite = PLAN.camps.last().unwrap();
    assert!(elite.kinds.contains(&DuneChief));
    for p in SUPPLY {
        assert!(p.distance(elite.center) > 40. && r.walkable(*p));
    }
    assert!(
        PLAN.camps
            .iter()
            .any(|c| c.kinds.contains(&SandRam) && c.kinds.contains(&Blowgun))
    );
}
