use super::*;
use crate::terrain::{height, plan, water};

#[test]
fn return_from_bell_corridor_clears_the_northwest_corner() {
    let origin = vec2(-14.323, 105.81);
    assert!(Region::Palace.walkable(vec2(-12., 105.81)));
    assert!(Region::Palace.clear_line(origin, vec2(-3., 100.)));
}

#[test]
fn frozen_lake_has_two_openings_and_the_mine_ramp_meets_its_deck() {
    for z in 95..=111 {
        for x in [-27., 55.] {
            let p = vec2(x, z as f32);
            assert!(Region::Lake.walkable(p) && !water(Region::Lake, p));
        }
        let p = vec2(0., z as f32);
        assert!(!Region::Lake.walkable(p) && water(Region::Lake, p));
    }
    for (z, h) in [
        (76., 0.),
        (82., 1.2),
        (88., 2.4),
        (102., 2.4),
        (116., 2.4),
        (122., 1.2),
        (128., 0.),
    ] {
        let p = vec2(54., z);
        assert!(Region::Mine.walkable(p) && !Region::Mine.spawnable(p));
        assert!((height(Region::Mine, p) - h).abs() < 0.001);
    }
}

#[test]
fn northern_signposts_and_lone_enemy_markers_match_their_encounters() {
    for region in [
        Region::Frost,
        Region::Lake,
        Region::Mine,
        Region::Ridge,
        Region::Palace,
    ] {
        let map = plan(region).unwrap();
        assert!(map.roads[0].0.contains(&vec2(0., 13.)));
        for camp in map.camps.iter().filter(|camp| camp.count == 1) {
            assert!(map.stops.contains(&(camp.kinds[0].name(), camp.center)));
        }
    }
    assert!(
        TEMPLE
            .camps
            .iter()
            .any(|camp| camp.count > 1 && camp.level == 150)
    );
    for i in 0..48 {
        let angle = std::f32::consts::TAU * i as f32 / 48.;
        let p = PALACE_HOME + Vec2::from_angle(angle) * 14.;
        assert!(Region::Palace.walkable(p) && Region::Palace.clear_line(PALACE_HOME, p));
    }
}
