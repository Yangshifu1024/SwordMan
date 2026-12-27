use super::*;

#[test]
fn mandatory_update_blocks_online_but_allows_offline_state_checks() {
    let mut launcher = Launcher::new(true);
    let report = UpdateReport::preview_manual(true);
    launcher.apply_event(WorkerEvent::CheckComplete {
        report: Some(report),
        online_required: true,
        check_error: None,
        manual_check: false,
    });
    assert!(launcher.online_required);
    assert_eq!(launcher.focus, Control::OpenDownload);
    assert!(!launcher.visible_controls().contains(&Control::Skip));
    assert!(!launcher.launch_mode(LaunchMode::Online));
    assert!(launcher.notice.contains("不兼容"));

    // Preview offline launch records mode without spawning an external binary.
    assert!(!launcher.launch_mode(LaunchMode::Offline));
    assert_eq!(launcher.state.last_mode, LaunchMode::Offline);
}

#[test]
fn auto_download_failure_transitions_to_manual_fallback_controls() {
    let mut launcher = Launcher::new(true);
    let mut report = UpdateReport::preview_manual(false);
    report.delivery = UpdateDelivery::Auto;
    launcher.apply_event(WorkerEvent::CheckComplete {
        report: Some(report.clone()),
        online_required: false,
        check_error: None,
        manual_check: true,
    });
    assert!(launcher.visible_controls().contains(&Control::UpdateAuto));
    assert!(launcher.visible_controls().contains(&Control::Skip));

    launcher.phase = UpdatePhase::Downloading {
        report,
        percent: 45,
    };
    launcher.apply_event(WorkerEvent::DownloadProgress(78));
    assert!(matches!(
        launcher.phase,
        UpdatePhase::Downloading { percent: 78, .. }
    ));

    launcher.apply_event(WorkerEvent::DownloadFailed("校验失败".into()));
    let visible = launcher.visible_controls();
    assert!(!visible.contains(&Control::UpdateAuto));
    assert!(visible.contains(&Control::OpenDownload));
    assert!(visible.contains(&Control::OpenHomepage));
    assert!(visible.contains(&Control::CopyLink));
    assert_eq!(launcher.focus, Control::OpenDownload);
}

#[test]
fn focus_navigation_wraps_across_visible_controls() {
    let mut launcher = Launcher::new(true);
    launcher.phase = UpdatePhase::UpToDate;
    launcher.focus = Control::Offline;
    let count = launcher.visible_controls().len();
    assert!(count >= 4);
    launcher.move_focus(-1);
    assert_eq!(launcher.focus, Control::Quit);
    launcher.move_focus(1);
    assert_eq!(launcher.focus, Control::Offline);
}

#[test]
fn mode_cards_switch_selection_and_focus_start_before_launching() {
    let mut launcher = Launcher::new(true);
    launcher.state.last_mode = LaunchMode::Offline;
    launcher.focus = Control::Start;

    // Clicking the unselected card selects it and moves focus to Start without launching.
    launcher.activate(Control::Online);
    assert_eq!(launcher.state.last_mode, LaunchMode::Online);
    assert_eq!(launcher.focus, Control::Start);
    assert!(launcher.notice.is_empty());

    // Pressing Start or clicking the already-selected card launches the selected mode.
    launcher.activate(Control::Start);
    assert!(launcher.notice.contains("联网江湖"));

    launcher.notice.clear();
    launcher.activate(Control::Online);
    assert!(launcher.notice.contains("联网江湖"));
}

#[test]
fn optional_update_auto_focuses_primary_update_button() {
    let mut launcher = Launcher::new(true);
    let mut report = UpdateReport::preview_manual(false);
    report.delivery = UpdateDelivery::Auto;
    launcher.apply_event(WorkerEvent::CheckComplete {
        report: Some(report),
        online_required: false,
        check_error: None,
        manual_check: false,
    });
    assert_eq!(launcher.focus, Control::UpdateAuto);
    launcher.activate(Control::UpdateAuto);
    assert!(matches!(
        launcher.phase,
        UpdatePhase::Downloading { percent: 62, .. }
    ));
}

#[test]
fn draw_system_has_disjoint_queries() {
    let mut world = World::new();
    let mut sys = IntoSystem::into_system(super::ui::draw);
    sys.initialize(&mut world);
}
