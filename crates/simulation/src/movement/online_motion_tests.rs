use super::*;

#[test]
fn interpolation_is_visual_and_never_blends_teleports() {
    let old = Hero::default();
    let mut next = Hero::default();
    next.center.x += 0.3;
    let before = serde_json::to_string(&next).unwrap();
    next.reconcile(&old);
    next.animate_network(0.025, None);
    assert!((next.display_feet(1.).x - 0.15).abs() < 0.001);
    next.animate_network(0.025, None);
    assert_eq!(next.display_feet(0.), next.feet(1.));
    assert_eq!(before, serde_json::to_string(&next).unwrap());
    let mut moved = Hero::default();
    moved.placement += 1;
    moved.center.x = 0.6;
    moved.reconcile(&next);
    assert!(moved.presentation.is_none());
}
#[test]
fn remote_jitter_stays_bounded_and_never_changes_authority() {
    let mut prev = Hero::default();
    for (i, dt) in [0.05, 0.08, 0.018, 0.095, 0.03, 0.20, 0.05]
        .into_iter()
        .enumerate()
    {
        let mut next = Hero::default();
        next.center.x = (i + 1) as f32 * 0.2;
        let state = serde_json::to_string(&next).unwrap();
        next.reconcile_peer(&prev);
        let span = next.presentation.as_ref().unwrap().span;
        assert!((0.05..=0.075).contains(&span));
        if i == 2 {
            assert!(span > 0.05);
        }
        if i == 6 {
            assert_eq!(span, 0.05);
        }
        next.animate_network(dt, None);
        assert!(next.display_feet(1.).x >= prev.display_feet(1.).x);
        assert!(next.display_feet(1.).x <= next.feet(1.).x);
        assert_eq!(state, serde_json::to_string(&next).unwrap());
        prev = next;
    }
}
#[test]
fn local_prediction_is_bounded_and_expires_on_a_stalled_connection() {
    let mut h = Hero::default();
    h.reconcile(&Hero::default());
    h.animate_network(0.05, Some(Vec2::X));
    let lead = h.display_feet(1.).x;
    assert!(lead > 0. && lead <= 0.35);
    assert_eq!(h.feet(1.).x, 0.);
    h.animate_network(0.2, Some(Vec2::X));
    assert_eq!(h.display_feet(1.), h.feet(1.));
}

#[test]
fn dense_peer_motion_keeps_position_and_running_threshold() {
    for speed in [0.00199, 0.00201, 0.1213, 0.129] {
        let mut hero = Hero::default();
        hero.center.x += speed;
        hero.velocity = vec3(0.0000015, 0., -3.74399);
        hero.stride = 0.0183;
        hero.support_y = 0.0030001;
        let mut copy = hero.clone();
        copy.compact_peer_motion();
        assert_eq!(copy.feet(1.), hero.feet(1.));
        assert_eq!(copy.running(), hero.running());
        assert!((copy.velocity - hero.velocity).abs().max_element() <= 1. / 2048.);
        assert!((copy.support_y - hero.support_y).abs() <= 1. / 8192.);
        assert!((copy.stride - hero.stride).abs() <= 1. / 8192.);
        assert!((copy.previous - hero.previous).abs().max_element() <= 1. / 8192.);
    }
}

#[test]
fn collision_cache_never_rounds_coordinates_or_velocity() {
    let start = vec3(0., 1., -1.);
    let speed = vec3(0., -0.5, 1.);
    let exact = sweep_key(start, speed, true);
    assert_ne!(exact, sweep_key(start, speed, false));
    assert_ne!(
        exact,
        sweep_key(start.with_y(1.0_f32.next_up()), speed, true)
    );
    assert_ne!(
        exact,
        sweep_key(start, speed.with_z(1.0_f32.next_down()), true)
    );
    assert_ne!(exact, sweep_key(start.with_x(-0.), speed, true));
}
