use super::*;
use crate::{enemy::Arena, scene::Region};

#[test]
fn the_entire_sealed_court_is_open_for_dodging_restarts_and_telegraphs() {
    let region = Region::Gorge;
    for &(_, p) in PLAN.stops {
        assert!(region.walkable(p), "inaccessible stop at {p}");
    }
    // Test the entire disc against the capsule-expanded footprint,
    // including diagonal approaches between the pillars.
    for lot in region.lots() {
        let nearest =
            ((lot.center - BOSS_HOME).abs() - lot.size * 0.5 - Vec2::splat(0.5)).max(Vec2::ZERO);
        assert!(nearest.length() > 14., "lot intrudes at {}", lot.center);
    }
    for i in 0..32 {
        let point = BOSS_HOME + polar(TAU * i as f32 / 32.).xz() * 14.;
        assert!(region.walkable(point));
        assert!(region.clear_line(BOSS_HOME, point));
        assert_eq!(crate::terrain::height(region, point), 0.);
    }
    let arena = Arena::wild(region);
    let (king, sentries) = arena.mobs.split_last().unwrap();
    assert_eq!(king.kind, Boss);
    assert_eq!((king.pos - region.origin()).xz(), BOSS_HOME);
    for mob in sentries {
        let point = (mob.pos - region.origin()).xz();
        assert!(region.spawnable(point));
        assert!(point.distance(region.entry()) > 18. + mob.reach());
        let pursuit_limit = (point.y + 18.).min(MAIN[12].y);
        assert!(pursuit_limit + mob.reach() < BOSS_HOME.y - 14.);
    }
}
