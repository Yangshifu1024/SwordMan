use super::*;

#[test]
fn archer_creation_is_open_by_default_and_respects_operator_overrides() {
    assert!(archer_creation_enabled(None));
    assert!(archer_creation_enabled(Some("1")));
    assert!(!archer_creation_enabled(Some("0")));
    assert!(!archer_creation_enabled(Some("invalid")));
}
