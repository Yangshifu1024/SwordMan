use super::*;

#[test]
fn archer_local_slots_versions_and_legacy_bytes_stay_separate() {
    use crate::character::School;
    let path = std::env::temp_dir().join(format!(
        "archer-slots-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut s = Session::open(path.clone());
    s.enter("剑").unwrap();
    let original = std::fs::read(path.join("character-1.json")).unwrap();
    s.select_slot(CharacterId(2));
    s.select_school(School::Archer);
    assert!(!path.join("character-2.json").exists());
    s.enter("弓").unwrap();
    let mut a = s.snapshot();
    assert_eq!(a.life, 80);
    a.life = 21;
    s.write(a).unwrap();
    s.select_slot(CharacterId(1));
    assert_eq!(s.name.as_deref(), Some("剑"));
    assert_eq!(s.revision(), 1);
    s.select_slot(CharacterId(2));
    assert_eq!(s.data.life, 21);
    assert_eq!(s.revision(), 2);
    assert!(matches!(
        s.data.weapon,
        crate::character::Weapon::Moonchaser(WeaponId(2))
    ));
    let data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path.join("character-2.json")).unwrap()).unwrap();
    assert_eq!(data["version"], 3);
    assert_eq!(
        std::fs::read(path.join("character-1.json")).unwrap(),
        original
    );
    std::fs::remove_dir_all(path).unwrap();
}
