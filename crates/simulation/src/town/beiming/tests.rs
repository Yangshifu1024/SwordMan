use super::*;
use crate::{quests::Npc, scene::Scene};

#[test]
fn northern_stops_do_not_block_the_courier_desk_court_or_pharmacy() {
    use crate::{auto::navigation::passable, scene::Region};
    let route = |points: &[Vec2]| {
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(passable(Scene::Beiming, a, b), "blocked from {a} to {b}");
        }
    };
    assert!(!crate::town::navigation_blocks(Scene::Beiming).is_empty());
    assert!(ARRIVAL.distance(STATION) < 2.2);
    for site in SITES {
        assert!(passable(Scene::Beiming, site.p, site.p), "{}", site.name);
    }
    for npc in Npc::ALL {
        assert!(Scene::Beiming.gate_at(npc.position()).is_none(), "{npc:?}");
        assert!(
            passable(Scene::Beiming, npc.position(), npc.position()),
            "{npc:?}"
        );
    }
    route(&[STATION, ARRIVAL, Vec2::ZERO]);
    route(&[vec2(-14., 0.), vec2(-14., -4.)]);
    route(&[Region::Frost.gate(), Region::Lake.gate()]);
    route(&[
        super::super::SPAWN,
        Region::Ridge.gate(),
        vec2(0., -52.6),
        Npc::Keeper.position(),
    ]);
    route(&[super::super::SPAWN, vec2(-10.2, 49.), Npc::Inn.position()]);
    for npc in [Npc::Smith, Npc::Herbalist, Npc::Trader] {
        route(&[vec2(npc.position().x, 0.), npc.position()]);
    }
    for (x, gate) in [(-24., Region::Mine), (26., Region::Palace)] {
        route(&[
            vec2(x, 0.),
            vec2(x, -23.),
            vec2(gate.gate().x, -23.),
            gate.gate(),
        ]);
    }
    route(&[vec2(-24., -23.), vec2(-46., -23.), super::super::COURT]);
    route(&[vec2(-24., -23.), vec2(-37.2, -23.), Npc::Coach.position()]);
    route(&[vec2(51., -40.), vec2(37.3, -40.), Npc::Ink.position()]);
    for (x, npc) in [(-24., Npc::Granny), (26., Npc::Boatman)] {
        route(&[vec2(x, 0.), vec2(x, 41.), npc.position()]);
    }
}
