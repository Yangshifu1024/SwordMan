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

#[test]
fn scenery_tints_match_bevy_for_every_channel_value() {
    for r in 0..=u8::MAX {
        let (g, b) = (r.rotate_left(3), !r);
        let tint = u32::from_be_bytes([0, r, g, b]);
        let expected = Color::srgb_u8(r, g, b).to_linear().to_f32_array();
        assert_eq!(
            linear_tint(tint).map(f32::to_bits),
            expected.map(f32::to_bits)
        );
    }
}

#[test]
fn spatial_batches_preserve_order_across_separate_runs_in_the_same_cell() {
    assert_eq!(Stonework::default().spatial_batches(30.).count(), 0);
    let mut source = Stonework::default();
    for (i, x) in [0., 0., -30., 0., 30., 30.].into_iter().enumerate() {
        let p = Vec3::X * x;
        source.tri([p, p + Vec3::Y, p + Vec3::Z], i as u32);
    }
    let batches = source.spatial_batches(30.).collect::<Vec<_>>();
    assert_eq!(batches.len(), 3);
    for (batch, faces) in batches.iter().zip([&[2][..], &[0, 1, 3], &[4, 5]]) {
        let expected: Vec<_> = faces.iter().flat_map(|&i| [linear_tint(i); 3]).collect();
        assert_eq!(batch.colors, expected);
    }
}
