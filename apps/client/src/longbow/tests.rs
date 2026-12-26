use super::*;

#[test]
fn archer_mesh_grid_is_finite_and_all_liveries_are_distinct() {
    grid(School::Archer);
}
#[test]
fn umbrella_mesh_grid() {
    grid(School::Umbrella);
}
#[test]
fn embroiderer_mesh_grid() {
    grid(School::Embroiderer);
}
fn grid(school: School) {
    use bevy::mesh::VertexAttributeValues;
    use std::collections::HashSet;
    assert_eq!(ARMOR.into_iter().collect::<HashSet<_>>().len(), 41);
    assert_eq!(AURA.into_iter().collect::<HashSet<_>>().len(), 21);
    let mut looks = HashSet::new();
    for l in 0..=40 {
        for g in 0..=20 {
            let p = Progress {
                school,
                level: (l * 5).max(1),
                enhancement: g * 5,
                ..default()
            };
            let mesh = body(&Hero::default(), &p, false);
            let Some(VertexAttributeValues::Float32x3(vertices)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            assert!(vertices.len() > 900);
            assert!(
                vertices
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() < 3.)
            );
            let Some(VertexAttributeValues::Float32x4(colors)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!()
            };
            let mut key = 0u64;
            for value in vertices.iter().flatten().chain(colors.iter().flatten()) {
                key = key.rotate_left(9).wrapping_mul(31) ^ u64::from(value.to_bits());
            }
            assert!(looks.insert(key), "{l}/{g}");
        }
    }
    assert_eq!(looks.len(), 861);
}
