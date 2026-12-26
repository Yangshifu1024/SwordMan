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
