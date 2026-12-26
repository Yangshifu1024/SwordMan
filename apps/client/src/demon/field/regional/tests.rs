use super::*;

#[test]
fn regional_models_have_five_finite_parts_and_distinct_body_geometry() {
    let mut bodies = Vec::new();
    for kind in [
        Tusk, Charcoal, AxeChief, Hook, ReedBow, Claw, InkHound, Stele, InkSpirit, Warden,
    ] {
        assert_eq!(beast(kind), matches!(kind, Tusk | InkHound));
        for part in [
            Part::Body,
            Part::Arm(1.),
            Part::Arm(-1.),
            Part::Boot(1.),
            Part::Boot(-1.),
        ] {
            let mesh = make(kind, part);
            let positions = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let normals = mesh
                .attribute(Mesh::ATTRIBUTE_NORMAL)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(!positions.is_empty() && positions.len().is_multiple_of(3));
            assert_eq!(positions.len(), normals.len());
            assert!(
                positions.iter().all(|&v| Vec3::from_array(v).is_finite()),
                "{kind:?} vertex"
            );
            assert!(
                normals.iter().all(|&v| Vec3::from_array(v).is_normalized()),
                "{kind:?} degenerate face"
            );
            if matches!(part, Part::Body) {
                assert!(
                    bodies
                        .iter()
                        .all(|previous: &Vec<[f32; 3]>| previous.as_slice() != positions),
                    "duplicate body for {kind:?}"
                );
                bodies.push(positions.to_vec());
            }
        }
    }
}
