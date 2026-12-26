use super::*;

#[test]
fn navigation_requires_two_confirmations_and_rechecks_the_destination() {
    use Action::*;
    let mut page = Page::default();
    let mut act = |action, blocked| page.act(action, Scene::Town, |_| blocked);
    assert_eq!(act(World, false), None);
    assert_eq!(act(Select(Scene::Chixia), false), None);
    assert_eq!(act(Confirm, false), None);
    assert_eq!(act(Confirm, true), None);
    assert_eq!(act(Confirm, false), None);
    assert_eq!(act(Step(1), false), None);
    assert_eq!(act(Confirm, false), None);
    assert_eq!(act(Cancel, false), None);
    assert_eq!(act(Confirm, false), None);
    assert_eq!(act(Confirm, false), Some(Scene::Field(Region::Canyon)));
    assert_eq!(act(Confirm, false), None);
    assert_eq!(act(Regional, false), None);
    assert_eq!(page, Page::default());
}

#[test]
fn every_real_destination_is_keyboard_accessible_in_both_directions() {
    let mut page = Page::default();
    page.act(Action::World, Scene::Town, |_| false);
    for target in Point::all() {
        assert_eq!(page.target, Some(target.scene));
        page.act(Action::Step(1), Scene::Town, |_| false);
    }
    assert_eq!(page.target, Some(Scene::Town));
    page.act(Action::Step(-1), Scene::Town, |_| false);
    assert_eq!(page.target, Point::all().last().map(|p| p.scene));
}

#[test]
fn warp_skips_nearby_leader_and_cycles_only_valid_targets() {
    use crate::multiplayer::PartyMate;
    let mate = |id, line, x| {
        let p = PartyMate {
            id,
            line,
            name: "行者".into(),
            leader: id == 1,
            scene: Scene::Town,
            pos: vec2(x, 0.),
            world_feet: None,
            level: 1,
            life: 10,
            max_life: 10,
        };
        WorldMate {
            id,
            line,
            can_warp: p.can_warp(1, Scene::Town, Vec2::ZERO),
            name: p.name,
            scene: p.scene,
            alive: true,
        }
    };
    let leader = mate(1, 1, 4.);
    let far = mate(2, 1, 100.);
    let other_line = mate(3, 2, 1.);
    let mates = [&leader, &far, &other_line];
    assert_eq!(warp_choices(&mates, None), Some((&far, Some(3))));
    assert_eq!(warp_choices(&mates, Some(3)), Some((&other_line, Some(2))));
    assert_eq!(warp_choices(&mates[..2], Some(3)), Some((&far, None)));
    assert_eq!(warp_choices(&mates[..1], None), None);
}
