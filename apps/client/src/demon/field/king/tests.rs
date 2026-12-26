use super::*;

#[test]
fn king_keeps_horns_cleaver_and_pearl_on_their_animated_parts() {
    for part in [
        Part::Body,
        Part::Boot(-1.),
        Part::Boot(1.),
        Part::Arm(-1.),
        Part::Arm(1.),
    ] {
        let mesh = make(Boss, part);
        let vertices = |attribute| mesh.attribute(attribute).unwrap().as_float3().unwrap();
        let points = vertices(Mesh::ATTRIBUTE_POSITION);
        let near = |at: Vec3, radius: f32| {
            points
                .iter()
                .any(|&p| Vec3::from_array(p).distance(at) < radius)
        };
        assert!(!points.is_empty());
        assert!(points.iter().all(|&p| Vec3::from_array(p).is_finite()));
        assert!(
            vertices(Mesh::ATTRIBUTE_NORMAL)
                .iter()
                .all(|&n| Vec3::from_array(n).is_normalized())
        );
        match part {
            Part::Body => {
                for side in [-1., 1.] {
                    assert!(near(vec3(0.096, 1.876, side * 0.68), 0.01));
                }
            }
            Part::Arm(side) => {
                assert_eq!(near(vec3(0.55, 1.18, 0.), 0.021), side > 0.);
                assert_eq!(near(vec3(0.46, 0.299, 0.), 0.06), side < 0.);
            }
            Part::Boot(_) => assert!(near(vec3(0.312, -0.282, 0.), 0.06)),
        }
    }
}
