use super::*;

#[test]
fn archer_local_slots_versions_and_legacy_bytes_stay_separate() {
    check_school(crate::character::School::Archer, 80, 3);
}
#[test]
fn umbrella_local_slots_versions_and_legacy_bytes_stay_separate() {
    check_school(crate::character::School::Umbrella, 90, 4);
}
fn check_school(school: crate::character::School, life: i32, version: u8) {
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
    s.select_school(school);
    assert!(!path.join("character-2.json").exists());
    s.enter("弓").unwrap();
    let mut a = s.snapshot();
    assert_eq!(a.life, life);
    a.life = 21;
    s.write(a).unwrap();
    s.select_slot(CharacterId(1));
    assert_eq!(s.name.as_deref(), Some("剑"));
    assert_eq!(s.revision(), 1);
    s.select_slot(CharacterId(2));
    assert_eq!(s.data.life, 21);
    assert_eq!(s.revision(), 2);
    assert_eq!(s.data.weapon, school.starter(WeaponId(2)));
    let data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path.join("character-2.json")).unwrap()).unwrap();
    assert_eq!(data["version"], version);
    assert_eq!(
        std::fs::read(path.join("character-1.json")).unwrap(),
        original
    );
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn delete_rechecks_revision_and_reusing_a_slot_fences_old_sessions() {
    let path = std::env::temp_dir().join(format!("delete-slot-{}", std::process::id()));
    let mut s = Session::open(path.clone());
    assert!(s.delete_selected().is_err());
    s.enter("旧名").unwrap();
    let mut stale = Session::open(path.clone());
    s.enter("新名").unwrap();
    assert!(stale.delete_selected().is_err());
    assert_eq!(stale.name.as_deref(), Some("新名"));
    s.select_slot(CharacterId(2));
    s.enter("邻栏").unwrap();
    let other = std::fs::read(path.join("character-2.json")).unwrap();
    s.select_slot(CharacterId(1));
    assert_eq!(
        s.preview_slot(CharacterId(2)).unwrap().unwrap().name,
        "邻栏"
    );
    s.delete_selected().unwrap();
    assert_eq!(s.revision(), 0);
    assert!(s.name.is_none());
    assert!(!path.join("character-1.json").exists());
    s.select_school(crate::character::School::Archer);
    s.enter("重建").unwrap();
    assert!(stale.enter("旧档").is_err());
    assert!(stale.delete_selected().is_err());
    assert_eq!(stale.name.as_deref(), Some("重建"));
    s.active = true;
    assert!(s.delete_selected().is_err());
    assert_eq!(std::fs::read(path.join("character-2.json")).unwrap(), other);
    assert_eq!(Session::open(path.clone()).name.as_deref(), Some("重建"));
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn unreadable_slot_is_not_empty_or_deletable() {
    let path = std::env::temp_dir().join(format!("delete-damaged-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let file = path.join("character-1.json");
    std::fs::write(&file, b"{").unwrap();
    let mut s = Session::open(path.clone());
    assert!(s.preview_slot(CharacterId(1)).is_err());
    assert!(s.delete_selected().is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"{");
    std::fs::remove_dir_all(path).unwrap();
}
