use super::*;

#[test]
fn threat_gauge_uses_the_committed_move_even_when_life_crosses_a_phase() {
    let mut m = Demon::new(0., 0., 100, 0);
    m.kind = crate::wild::Kind::Boss;
    m.hp = 61;
    m.plan_boss();
    m.windup = m.charge();
    assert!(windup(&m) > 0. && windup(&m) < 0.05);
    m.hp = 15;
    m.windup = 1;
    assert_eq!(windup(&m), 1.);
    m.windup = 0;
    assert_eq!(windup(&m), 0.);
}

#[test]
fn a_field_leader_requires_engagement_and_does_not_mask_the_chapter_boss() {
    for r in Region::ALL {
        let mut arena = crate::enemy::Arena::wild(r);
        let index = arena.mobs.iter().position(|m| m.kind.is_leader()).unwrap();
        let feet = arena.mobs[index].pos;
        assert!(engaged(&arena, feet).is_none());
        arena.mobs[index].home.as_mut().unwrap().chase = true;
        assert_eq!(engaged(&arena, feet).unwrap().id(), arena.mobs[index].id());
        arena.mobs[index].hp = 0;
        assert!(engaged(&arena, feet).is_none());
        if let Some(m) = arena.mobs.iter().find(|m| m.kind.is_boss()) {
            assert_eq!(engaged(&arena, m.pos).unwrap().id(), m.id());
        }
    }
}

#[test]
fn leaders_fade_after_disengage_and_never_leak_into_a_new_scene() {
    let mut duel = Duel::default();
    duel.warm();
    for region in Region::ALL {
        let (kind, level) = region.leader();
        assert!(duel.gauge.as_ref().unwrap().title.contains(kind.name()));
        assert!(level > 0);
    }
    duel.update(None, None, 0.);
    assert!(duel.gauge.is_none());

    for region in Region::ALL {
        let mut m = Demon::new(0., 0., 1000, 0);
        (m.kind, m.level) = region.leader();
        m.hp = 478;
        duel.update(Some(region), Some(&m), 0.);
        assert!(duel.gauge.as_ref().unwrap().leader);
        assert_eq!(duel.alpha, 1.);
        duel.update(Some(region), None, 0.175);
        assert!((duel.alpha - 0.5).abs() < 0.01);
        assert_eq!(duel.gauge.as_ref().unwrap().hp, 478);
        duel.update(Some(region), None, 0.2);
        assert!(duel.gauge.is_none());
        duel.update(Some(region), Some(&m), 0.);
        duel.update(None, None, 0.01);
        assert!(duel.gauge.is_none());
    }
}
