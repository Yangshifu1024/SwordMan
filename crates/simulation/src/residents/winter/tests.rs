use super::*;

#[test]
fn every_northern_service_has_a_work_pose_without_caravan_freight() {
    for npc in Npc::ALL {
        let rig = caravan(npc, City::Beiming);
        assert!(rig.body.finish().count_vertices() > 0);
        assert!(rig.working.finish().count_vertices() > 0);
        assert!(rig.freight.is_none());
    }
}
