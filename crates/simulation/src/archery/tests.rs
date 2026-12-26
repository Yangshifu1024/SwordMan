use super::*;

#[test]
fn swept_capsule_catches_crossings_caps_and_overlap() {
    assert_eq!(contact(Vec3::Y, Vec3::X, 1.), Some(0.));
    let t = contact(vec3(-2., 1., 0.), Vec3::X * 4., 1.).unwrap();
    assert!((t - 0.4025).abs() < 0.0001);
    assert!(contact(vec3(0., 2., 0.), Vec3::NEG_Y, 1.).is_some());
    assert!(contact(vec3(0., 2., 0.), Vec3::X, 1.).is_none());
}
