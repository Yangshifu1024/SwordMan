use super::*;

pub(super) fn check(kinds: &[Kind]) {
    let mut bodies = Vec::new();
    for &k in kinds {
        let mut m = Demon::new(0., 0., 100, 0);
        m.kind = k;
        let mut movement = false;
        for part in [
            Part::Body,
            Part::Arm(-1.),
            Part::Arm(1.),
            Part::Boot(-1.),
            Part::Boot(1.),
        ] {
            let mesh = make(k, part);
            let vertices = |attr| mesh.attribute(attr).unwrap().as_float3().unwrap();
            let points = vertices(Mesh::ATTRIBUTE_POSITION);
            assert!(!points.is_empty());
            assert!(points.iter().all(|&p| Vec3::from_array(p).is_finite()));
            assert!(
                vertices(Mesh::ATTRIBUTE_NORMAL)
                    .iter()
                    .all(|&p| Vec3::from_array(p).is_normalized()),
                "{k:?} degenerate face"
            );
            if matches!(part, Part::Body) {
                assert!(
                    bodies
                        .iter()
                        .all(|v: &Vec<[f32; 3]>| v.as_slice() != points)
                );
                bodies.push(points.to_vec());
            }
            let raised = pose(&m, part, 0., 0., 1., 0., 0.);
            let impact = pose(&m, part, 0., 0., 0., 1., 0.);
            movement |= raised != impact;
        }
        assert!(movement, "{k:?} has no attack pose");
    }
}
