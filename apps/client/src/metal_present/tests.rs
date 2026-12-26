use super::*;

#[test]
fn refresh_follows_mode_changes_and_rechecks_on_focus() {
    let mut cache = Refresh::default();
    let id = Entity::PLACEHOLDER;
    let t = Instant::now();
    assert_eq!(cache.current(t, id, true, || Some(144_000)), Some(144_000));
    assert_eq!(cache.current(t, id, true, || unreachable!()), Some(144_000));
    let next = t + Duration::from_secs(1);
    assert_eq!(cache.current(next, id, true, || Some(60_000)), Some(60_000));
    assert_eq!(cache.current(next, id, false, || None), None);
    assert_eq!(
        cache.current(next, id, true, || Some(144_000)),
        Some(144_000)
    );
}

#[test]
fn only_visible_fast_fifo_windows() {
    let mut window = Window {
        present_mode: PresentMode::Fifo,
        focused: true,
        visible: true,
        ..default()
    };
    assert!(eligible(&window, Some(144_000)));
    assert!(!eligible(&window, None));
    assert!(!eligible(&window, Some(60_000)));
    window.visible = false;
    assert!(!eligible(&window, Some(144_000)));
    window.visible = true;
    window.present_mode = PresentMode::AutoNoVsync;
    assert!(!eligible(&window, Some(144_000)));
}
