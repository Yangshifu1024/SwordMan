use super::*;

#[test]
fn landmarks_keep_the_original_traversal_bounds() {
    let town = Town::landscape();
    // Visual overhang, roof height and storey count must never resize these.
    let footprints = [
        (Model::Inn, at(-11.9, 42.1), vec3(12.6, 9., 7.6)),
        (Model::Smithy, at(-48., -13.), vec3(12.7, 9., 7.)),
        (Model::Kiln, at(-52., -6.72), vec3(3.7, 5., 2.9)),
        (Model::Anvil, at(-46., -5.8), vec3(1.81, 1.18, 0.97)),
        (Model::Rack, at(-39., -6.), vec3(3.76, 1.96, 0.57)),
        (Model::Rack, at(-39., 5.8), vec3(3.76, 1.96, 0.57)),
    ];
    for (model, pos, size) in footprints {
        assert!(town.models.contains(&(model, pos)));
        assert!(town.blocks.contains(&(pos + y(size.y * 0.5), size, 0.)));
    }
    assert!(town.models.contains(&(Model::Tower, at(0., -56.))));
    assert!(
        town.blocks
            .contains(&(vec3(4., 12., -56.), vec3(160., 24., 1.6), 0.))
    );
    assert!(!town.blocks.iter().any(|(p, _, _)| p.xz() == vec2(0., -56.)));
    assert_eq!(town.models.len(), footprints.len() + 1);
}
