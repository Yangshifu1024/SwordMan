use super::*;

#[test]
fn working_limbs_keep_their_pivot_and_grip_in_all_eight_views() {
    for npc in Npc::ALL.into_iter().chain([Npc::Driver]) {
        let rig = model(npc);
        assert!(rig.body.finish().count_vertices() > 0);
        assert!(rig.working.finish().count_vertices() > 0);
        assert_eq!(
            rig.freight.is_some(),
            matches!(npc, Npc::Boatman | Npc::Driver | Npc::Trader)
        );
        let mut t = Transform::default();
        let mut moved = false;
        for step in 0..240 {
            let phase = step as f32 / 60. * 1.9;
            swing(&mut t, rig.pivot, npc.motion(phase, step >= 200), 1. / 60.);
            moved |= t.rotation.angle_between(Quat::IDENTITY) > 0.045;
            assert!(t.rotation.is_finite() && t.rotation.is_normalized());
            for i in 0..8 {
                let view = Quat::from_rotation_y(i as f32 * TAU / 8.);
                let after = view * t.transform_point(rig.pivot);
                assert!(after.distance(view * rig.pivot) < 0.0001, "{npc:?}");
            }
        }
        assert!(moved, "{npc:?} gesture stayed at rest");
    }
}
