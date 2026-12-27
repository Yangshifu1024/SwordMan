use super::*;

#[test]
fn rotation_keeps_recent_reports_and_unrelated_files() {
    let root = env::temp_dir().join(format!(
        "swordman-log-test-{}-{}",
        std::process::id(),
        OffsetDateTime::now_utc().unix_timestamp_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let other = root.join("swordman-crash-user-copy.log");
    fs::write(&other, "keep").unwrap();
    for n in 0..KEEP + 3 {
        write(&root, &format!("20081230-1200{n:02}"), "report").unwrap();
    }
    assert_eq!(fs::read_dir(&root).unwrap().count(), KEEP + 1);
    assert_eq!(fs::read_to_string(other).unwrap(), "keep");
    let first = root.join(format!(
        "{PREFIX}20081230-120000-{}.log",
        std::process::id()
    ));
    assert!(!first.exists());
    let latest = write(&root, "20081230-120059", "new").unwrap();
    assert!(write(&root, "20081230-120059", "overwrite").is_err());
    assert_eq!(fs::read_to_string(latest).unwrap(), "new");
    fs::remove_dir_all(root).unwrap();
}
