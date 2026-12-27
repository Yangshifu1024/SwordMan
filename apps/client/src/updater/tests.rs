use super::*;
use std::io::{Read, Write};
use std::net::TcpListener;

#[test]
fn trusted_download_url_allowlist_blocks_untrusted_and_injection() {
    for good in [
        "https://swordman.io/",
        "https://swordman.io/#download",
        "https://swordman.io/version.json",
        "https://github.com/Yangshifu1024/SwordMan/releases/tag/v0.9.0",
        "https://github.com/Yangshifu1024/SwordMan/releases/download/v0.9.0/SwordMan-v0.9.0-linux-x86_64.AppImage",
    ] {
        assert!(is_trusted_download_url(good), "expected trusted: {good}");
    }
    for bad in [
        "",
        "http://swordman.io/",
        "https://evil.example/SwordMan.exe",
        "https://github.com/Other/SwordMan/releases/latest",
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://swordman.io/#download\" & calc",
        "https://swordman.io/#download\nfoo",
        "https://swordman.io/\\evil",
        "https://swordman.io/a b",
    ] {
        assert!(!is_trusted_download_url(bad), "expected rejected: {bad}");
    }
    assert_eq!(
        sanitize_download_url(Some("https://evil.example/bad.exe")),
        HOMEPAGE_DOWNLOAD_URL
    );
}

#[test]
fn launcher_state_roundtrips_and_recovers_from_corruption() {
    let dir = std::env::temp_dir().join(format!("swordman-launcher-state-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let path = dir.join("launcher-state.json");

    assert_eq!(LauncherState::load(&path), LauncherState::default());

    let state = LauncherState {
        last_mode: LaunchMode::Online,
        skipped_version: Some("v0.9.0".into()),
    };
    state.save(&path).unwrap();
    let loaded = LauncherState::load(&path);
    assert_eq!(loaded, state);
    assert!(loaded.is_skipped("0.9.0"));
    assert!(loaded.is_skipped("v0.9.0"));
    assert!(!loaded.is_skipped("0.9.1"));

    fs::write(&path, b"{not-json").unwrap();
    assert_eq!(LauncherState::load(&path), LauncherState::default());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn version_evaluation_and_mandatory_override_skip() {
    let current = Version::parse("0.8.0").unwrap();
    let manifest: VersionManifest = serde_json::from_str(
        r#"{
            "schema": 1,
            "version": "0.9.0",
            "tag": "v0.9.0",
            "title": "新章",
            "summary": "更新说明",
            "homepage_url": "https://swordman.io/#download",
            "release_url": "https://github.com/Yangshifu1024/SwordMan/releases/tag/v0.9.0",
            "downloads": {
                "linux-x86_64": "https://github.com/Yangshifu1024/SwordMan/releases/download/v0.9.0/SwordMan-v0.9.0-linux-x86_64.AppImage"
            }
        }"#,
    )
    .unwrap();
    let compatible = ServerMode {
        server_version: Some("0.8.0".into()),
        min_join_version: Some(protocol::JOIN_VERSION),
    };
    let (best, is_newer, required) =
        evaluate_versions(&current, Some(&manifest), Some(&compatible), None);
    assert_eq!(best, Some(Version::parse("0.9.0").unwrap()));
    assert!(is_newer);
    assert!(!required);

    let rc = Version::parse("0.9.0-rc.1").unwrap();
    assert!(Version::parse("0.9.0").unwrap() > rc);
    assert!(rc > current);

    let incompatible = ServerMode {
        server_version: Some("0.9.0".into()),
        min_join_version: Some(protocol::JOIN_VERSION + 1),
    };
    let (_, _, required) = evaluate_versions(&current, None, Some(&incompatible), None);
    assert!(required);

    let state = LauncherState {
        last_mode: LaunchMode::Offline,
        skipped_version: Some("0.9.0".into()),
    };
    let mut report = UpdateReport {
        target_version: "0.9.0".into(),
        title: manifest.title.clone(),
        summary: manifest.summary.clone(),
        download_url: manifest.download_for("linux-x86_64"),
        homepage_url: manifest.homepage(),
        online_required: false,
        delivery: UpdateDelivery::Manual(ManualReason::NotManaged),
        is_newer: true,
    };
    assert!(!report.should_prompt(&state, false));
    assert!(report.should_prompt(&state, true));
    report.online_required = true;
    assert!(report.should_prompt(&state, false));
}

#[test]
fn select_executable_prefers_existing_appimage() {
    let dir = std::env::temp_dir().join(format!("swordman-appimage-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let appimage = dir.join("SwordMan.AppImage");
    fs::write(&appimage, b"appimage").unwrap();
    let current = dir.join("mount/usr/bin/swordman");

    assert_eq!(
        select_executable(Some(&appimage), current.clone()),
        appimage
    );
    assert_eq!(
        select_executable(
            Some(Path::new("/nonexistent/SwordMan.AppImage")),
            current.clone()
        ),
        current
    );
    assert_eq!(select_executable(None, current.clone()), current);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn read_only_volume_detected_for_macos_dmg_mount() {
    assert!(is_read_only_location(
        Path::new("/Volumes/SwordMan/SwordMan.app/Contents/MacOS/swordman"),
        true
    ));
    assert!(!is_read_only_location(
        Path::new("/Applications/SwordMan.app/Contents/MacOS/swordman"),
        true
    ));
}

#[test]
fn fetch_json_reads_local_mock_manifest_and_handles_http_error() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        for status in ["200 OK", "503 Service Unavailable"] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 512];
            let _ = stream.read(&mut buf);
            let body = if status.starts_with("200") {
                r#"{"schema":1,"version":"0.9.0","tag":"v0.9.0","title":"t","summary":"s","downloads":{}}"#
            } else {
                "error"
            };
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(resp.as_bytes()).unwrap();
        }
    });

    let agent = build_http_agent();
    let ok: VersionManifest = fetch_json(&agent, &format!("http://{addr}/version.json")).unwrap();
    assert_eq!(ok.version, "0.9.0");
    assert!(fetch_json::<VersionManifest>(&agent, &format!("http://{addr}/version.json")).is_err());
    handle.join().unwrap();
}

#[test]
fn download_without_pending_package_emits_fallback_failure() {
    let session = UpdateSession::new();
    session.spawn_download_and_apply();
    let event = session
        .events
        .lock()
        .unwrap()
        .recv_timeout(Duration::from_secs(2))
        .unwrap();
    assert!(matches!(event, WorkerEvent::DownloadFailed(_)));
}
