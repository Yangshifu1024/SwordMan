use super::*;

#[test]
fn spatial_batches_keep_complete_faces_and_vertex_attributes() {
    let mut source = Stonework::default();
    for x in [-92., 31.75, 90.] {
        source.block(vec3(x, 0., -3.), Vec3::splat(2.), 0x56abce);
    }
    source.block(Vec3::ZERO, vec3(190., 1., 3.), 0x453182);
    let triangles = |s: &Stonework| {
        let mut faces = Vec::new();
        for start in (0..s.positions.len()).step_by(3) {
            faces.push(std::array::from_fn::<_, 3, _>(|j| {
                let i = start + j;
                (s.positions[i], s.normals[i], s.colors[i])
            }));
        }
        faces
    };
    let mut expected = triangles(&source);
    let batches = source.spatial_batches(64.).collect::<Vec<_>>();
    assert!(batches.len() >= 4);
    for face in batches.iter().flat_map(triangles) {
        let i = expected.iter().position(|f| f == &face).unwrap();
        expected.swap_remove(i);
    }
    assert!(expected.is_empty());
}
