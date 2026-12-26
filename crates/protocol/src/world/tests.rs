use super::*;

#[test]
fn pictures_are_independent_and_bounded() {
    let data = "江湖".repeat(2048);
    let encoded = compact(&data);
    assert!(encoded.len() < data.len() / 2);
    assert_eq!(expand(encoded), Some(data));
    assert_eq!(expand("[]".into()).as_deref(), Some("[]"));
    assert!(expand("~?".into()).is_none());
    assert!(expand(compact(&"x".repeat(super::super::MAX_FRAME + 1))).is_none());
}

#[test]
fn ordered_patches_are_utf8_safe() {
    let old = "青墨镇".repeat(130);
    for next in [
        old.clone(),
        old.replacen("青", "静", 1),
        old.replacen("墨", "~:江湖", 80),
        old[..120].to_owned(),
    ] {
        let packet = delta(&old, &next);
        assert!(packet.starts_with('+'));
        assert_eq!(restore(&old, packet), Some(next));
    }
    assert_eq!(restore(&old, "+1:0:=x".into()), None);
    assert_eq!(restore(&old, "+0:999999:=x".into()), None);
}

#[test]
fn long_field_changes_are_compressed_only_for_separated_streams() {
    let header = "战斗".repeat(20);
    let before = format!("{header}A{}", "旧值".repeat(1200));
    let after = format!("{header}B{}", "新值".repeat(1200));
    let wire = personal_delta(&before, &after);
    assert!(wire.len() < delta(&before, &after).len());
    assert_eq!(restore(&before, wire).unwrap(), after);
}
