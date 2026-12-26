use super::*;

#[test]
fn archer_creation_is_open_by_default_and_respects_operator_overrides() {
    assert!(archer_creation_enabled(None));
    assert!(archer_creation_enabled(Some("1")));
    assert!(!archer_creation_enabled(Some("0")));
    assert!(!archer_creation_enabled(Some("invalid")));
}

#[test]
fn umbrella_creation_is_open_by_default_but_invalid_overrides_fail_closed() {
    assert!(umbrella_creation_enabled(None));
    assert!(umbrella_creation_enabled(Some("1")));
    for disabled in ["0", "", "true", "invalid"] {
        assert!(!umbrella_creation_enabled(Some(disabled)));
    }
}

#[test]
fn embroiderer_creation_is_open_by_default_but_invalid_overrides_fail_closed() {
    assert!(embroiderer_creation_enabled(None));
    assert!(embroiderer_creation_enabled(Some("1")));
    for disabled in ["0", "", "true", "invalid"] {
        assert!(!embroiderer_creation_enabled(Some(disabled)));
    }
}
