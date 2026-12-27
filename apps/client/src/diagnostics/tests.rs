use super::*;

#[test]
fn normal_and_unstarted_processes_do_not_open_a_report() {
    assert!(read_session(&b""[..]).is_none());
    assert!(read_session(&b"broken"[..]).is_none());
    assert!(read_session(&b"[0,{\"Start\":\"offline\"}]\n[2,{\"Exit\":0}]\n"[..]).is_none());
}

#[test]
fn interrupted_pipe_and_app_errors_preserve_the_last_complete_stage() {
    for (suffix, expected) in [
        ("", "意外中断"),
        ("[8,", "意外中断"),
        ("[8,{\"Exit\":1}]\n", "AppExit 1"),
    ] {
        let data = format!("[0,{{\"Start\":\"联网\"}}]\n[6,{{\"Step\":\"收到首帧\"}}]\n{suffix}");
        let result = read_session(data.as_bytes()).unwrap();
        assert_eq!(result.stage, "收到首帧");
        assert!(result.reason().contains(expected));
    }
}

#[test]
fn crash_report_reduces_paths_and_sensitive_payloads_to_safe_symbols() {
    let trace = "  1: swordman::diagnostics::run
        2: <bevy_ecs::world::entity_command::insert<swordman::outfit::Worn>>::run
             at C:\\Users\\private-name\\secret.rs:42
        3: swordman::outfit::equip
        4: swordman::outfit::equip
        5: unknown (cookie=secret)";
    assert_eq!(
        report::symbols(trace),
        "swordman::outfit::Worn\nswordman::outfit::equip\n"
    );
    assert_eq!(
        report::category("Entity despawned password=private"),
        "访问已移除的实体 · Entity despawned"
    );
    assert_eq!(
        report::category("ticket=private username=login"),
        "程序内部异常"
    );
}

#[test]
fn warnings_are_deduplicated_and_recent_events_are_bounded() {
    let mut journal = Journal::default();
    journal.push(0, &Record::Start("联网".into()));
    journal.push(1, &Record::Graphics("Vulkan".into()));
    let warning = Record::Warning("WARN bevy:12".into());
    assert!(journal.push(2, &warning));
    assert!(!journal.push(3, &warning));
    for ms in 4..1000 {
        journal.push(ms, &Record::Step(format!("test-{ms}")));
    }
    journal.push(1000, &Record::Panic("panic\ncode.rs:1".into()));
    let report = journal.text();
    assert!(
        report.contains("Vulkan") && report.contains("test-999") && report.contains("code.rs:1")
    );
    assert!(!report.contains("test-201"));
    assert!(!journal.push(1001, &Record::Step("unwinding".into())));
    assert!(journal.push(1002, &Record::Exit(0)));
    assert_eq!(journal.text(), report);
}
