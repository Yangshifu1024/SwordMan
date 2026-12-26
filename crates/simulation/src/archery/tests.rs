use super::*;

#[test]
fn swept_capsule_catches_crossings_caps_and_overlap() {
    assert_eq!(contact(Vec3::Y, Vec3::X, 1.), Some(0.));
    let t = contact(vec3(-2., 1., 0.), Vec3::X * 4., 1.).unwrap();
    assert!((t - 0.4025).abs() < 0.0001);
    assert!(contact(vec3(0., 2., 0.), Vec3::NEG_Y, 1.).is_some());
    assert!(contact(vec3(0., 2., 0.), Vec3::X, 1.).is_none());
}

#[test]
fn target_caps_and_secondary_coefficients_scale_per_tier() {
    for tier in 0..=6 {
        assert_eq!(cap(tier), 5 + tier);
        assert_eq!(damage_coeff(false, tier, 0), 1.);
        assert_eq!(damage_coeff(false, tier, 1), 0.55);
        assert_eq!(damage_coeff(false, tier, 10), 0.55);
        assert_eq!(damage_coeff(true, tier, 0), 1.);
    }
    assert_eq!(damage_coeff(true, 0, 1), 0.80);
    assert_eq!(damage_coeff(true, 2, 1), 0.85);
    assert_eq!(damage_coeff(true, 4, 2), 1.);
    assert_eq!(damage_coeff(true, 4, 3), 0.85);
    assert_eq!(damage_coeff(true, 5, 3), 0.90);
    assert_eq!(damage_coeff(true, 6, 10), 0.90);
}

#[test]
fn compact_salvo_reconstructs_eleven_360_bolts_within_one_centimetre() {
    let origin = vec3(12.34, 1.08, -45.67);
    let dist = 9.5;
    let dirs: Vec<Vec3> = (0..11)
        .map(|i| {
            let yaw = std::f32::consts::TAU * i as f32 / 11.;
            let pitch = ((i as f32 - 5.) * 0.12).clamp(-0.85, 0.85);
            vec3(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos()).normalize()
        })
        .collect();
    let anchor_pos = origin + dirs[0] * dist;
    let anchor = Flight(
        CharacterId(7),
        2,
        120,
        (anchor_pos * 100.).round().as_ivec3().to_array(),
        dirs[0].to_array().map(|v| (v * 1000.).round() as i16),
        true,
    );
    let mut extras = Vec::new();
    for &d in &dirs[1..] {
        let [yaw, pitch] = pack_dir(d);
        extras.push(yaw);
        extras.push(pitch);
    }
    let salvo = Salvo(0, (dist * 100.).round() as u16, extras);
    let expanded: Vec<_> = salvo.expand(&anchor).collect();
    assert_eq!(expanded.len(), 10);
    for (idx, (pos, dir)) in expanded.into_iter().enumerate() {
        let expected_dir = dirs[idx + 1];
        let expected_pos = origin + expected_dir * dist;
        assert!((dir - expected_dir).length() < 0.002, "dir {idx}");
        assert!((pos - expected_pos).length() < 0.02, "pos {idx}");
    }
    let raw = serde_json::to_string(&salvo).unwrap();
    assert!(raw.len() < 140, "salvo json too large: {} bytes", raw.len());
}
