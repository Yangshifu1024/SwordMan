use super::*;

#[test]
fn bell_wings_open_then_rise_and_all_commands_are_distinct() {
    let mut prev = Vec::new();
    for stage in 1..=3 {
        let mesh = frame(stage);
        let attr = |key| mesh.attribute(key).unwrap().as_float3().unwrap();
        assert!(
            attr(Mesh::ATTRIBUTE_NORMAL)
                .iter()
                .all(|&v| Vec3::from_array(v).is_normalized())
        );
        let points = attr(Mesh::ATTRIBUTE_POSITION);
        assert_ne!(points, prev.as_slice());
        prev = points.to_vec();
    }
    let mut m = Demon::new(0., 0., 100, 0);
    m.kind = Puppeteer;
    let mut raised = Vec::new();
    let f = Motion {
        bob: 0.,
        step: 0.,
        lift: 1.,
        hit: 0.,
        flash: 0.,
    };
    use Pattern::*;
    for command in [FlagLine, BellLeft, BellRight, Wheel, Outside] {
        m.sequence.pattern = command;
        let arm = pose(&m, Part::Arm(1.), f);
        assert!(!raised.contains(&arm));
        raised.push(arm);
        m.hp = 20;
        assert_eq!(pose(&m, Part::Arm(1.), f), arm);
        m.hp = 100;
    }
}
