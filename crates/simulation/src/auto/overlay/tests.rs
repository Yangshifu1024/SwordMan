use super::*;

#[test]
fn elapsed_time_counts_simulation_ticks_and_net_gold_can_be_negative() {
    assert_eq!(duration(60 * 60 * 60 * 8 + 59), "08:00:00");
    assert_eq!(duration(60 * 60 * 60 * 110), "110:00:00");
    assert_eq!(net(3, 22), -19);
    assert_eq!(net(u64::MAX, 0), i128::from(u64::MAX));
}

#[test]
fn auto_overlay_stacks_cleanly_below_party_frames() {
    assert_eq!(top_for_party(0), 116.);
    let mut prev = 116.;
    for n in 1..=4 {
        let top = top_for_party(n);
        assert!(top > prev);
        let party_bottom = crate::multiplayer::hall::PARTY_TOP
            + n as f32 * crate::multiplayer::hall::PARTY_STEP;
        assert!(top >= party_bottom + 6.);
        prev = top;
    }
    assert_eq!(top_for_party(6), top_for_party(4));
    let field = Visit {
        scene: Scene::Field(crate::scene::Region::Chama),
        ..default()
    };
    let mut pilot = Pilot::default();
    assert_eq!(collapsed_height(&Visit::start(), &pilot, false, 10), 0.);
    assert_eq!(collapsed_height(&field, &pilot, false, 10), 54.);
    pilot.toggle();
    assert_eq!(collapsed_height(&field, &pilot, false, 10), 76.);
}
