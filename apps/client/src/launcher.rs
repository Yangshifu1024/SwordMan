//! Lightweight 2D launcher for mode selection and unified Velopack updates.
//! Runs without 3D physics, town meshes, world shaders, or audio devices.
mod ui;

use crate::updater::{
    self, HOMEPAGE_DOWNLOAD_URL, LaunchMode, LauncherState, ManualReason, UpdateDelivery,
    UpdateReport, UpdateSession, WorkerEvent,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    ui::RelativeCursorPosition,
};
use std::path::PathBuf;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Control {
    Offline,
    Online,
    Start,
    UpdateAuto,
    OpenDownload,
    OpenHomepage,
    CopyLink,
    Skip,
    CheckNow,
    Quit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum NoticeTone {
    Info,
    Ok,
    Warn,
}

#[derive(Debug, Clone)]
pub(super) enum UpdatePhase {
    Checking,
    UpToDate,
    Available(UpdateReport),
    Downloading { report: UpdateReport, percent: i16 },
    Applying { report: UpdateReport },
    Error,
}

impl UpdatePhase {
    pub(super) fn report(&self) -> Option<&UpdateReport> {
        match self {
            Self::Available(r)
            | Self::Downloading { report: r, .. }
            | Self::Applying { report: r } => Some(r),
            _ => None,
        }
    }
}

#[derive(Resource)]
pub(super) struct Launcher {
    pub(super) state: LauncherState,
    state_path: Option<PathBuf>,
    pub(super) focus: Control,
    pub(super) phase: UpdatePhase,
    pub(super) online_required: bool,
    pub(super) notice: String,
    pub(super) notice_tone: NoticeTone,
    session: Option<UpdateSession>,
    pub(super) preview: bool,
    pub(super) exit_requested: bool,
}

impl Launcher {
    fn new(preview: bool) -> Self {
        let state_path = (!preview).then(updater::launcher_state_path);
        let mut state = state_path
            .as_deref()
            .map(LauncherState::load)
            .unwrap_or_default();
        let (phase, online_required, session) = if preview {
            let args: Vec<String> = std::env::args().collect();
            let has = |flag: &str| args.iter().any(|a| a == flag);
            if has("--online") {
                state.last_mode = LaunchMode::Online;
            }
            if has("--update-downloading") {
                let mut report = UpdateReport::preview_manual(false);
                report.delivery = UpdateDelivery::Auto;
                (
                    UpdatePhase::Downloading {
                        report,
                        percent: 62,
                    },
                    false,
                    None,
                )
            } else if has("--update-mandatory") {
                let report = UpdateReport::preview_manual(true);
                (UpdatePhase::Available(report), true, None)
            } else if has("--update-auto") {
                let mut report = UpdateReport::preview_manual(false);
                report.delivery = UpdateDelivery::Auto;
                (UpdatePhase::Available(report), false, None)
            } else if has("--update-manual") {
                let report = UpdateReport::preview_manual(false);
                (UpdatePhase::Available(report), false, None)
            } else {
                (UpdatePhase::UpToDate, false, None)
            }
        } else {
            let session = UpdateSession::new();
            session.spawn_check(false);
            (UpdatePhase::Checking, false, Some(session))
        };
        let focus = match &phase {
            UpdatePhase::Available(rep) => match rep.delivery {
                UpdateDelivery::Auto | UpdateDelivery::PendingRestart => Control::UpdateAuto,
                UpdateDelivery::Manual(_) => Control::OpenDownload,
            },
            UpdatePhase::Downloading { .. } | UpdatePhase::Applying { .. } => Control::Quit,
            _ => Control::Start,
        };
        Self {
            state,
            state_path,
            focus,
            phase,
            online_required,
            notice: String::new(),
            notice_tone: NoticeTone::Info,
            session,
            preview,
            exit_requested: false,
        }
    }

    pub(super) fn visible_controls(&self) -> Vec<Control> {
        use Control::*;
        match &self.phase {
            UpdatePhase::Checking => vec![Offline, Online, Start, Quit],
            UpdatePhase::UpToDate | UpdatePhase::Error => {
                vec![Offline, Online, Start, CheckNow, Quit]
            }
            UpdatePhase::Available(report) => {
                let mut items = vec![Offline, Online, Start];
                match report.delivery {
                    UpdateDelivery::Auto | UpdateDelivery::PendingRestart => {
                        items.push(UpdateAuto);
                        items.push(OpenHomepage);
                    }
                    UpdateDelivery::Manual(_) => {
                        items.push(OpenDownload);
                        items.push(OpenHomepage);
                        items.push(CopyLink);
                    }
                }
                if !report.online_required {
                    items.push(Skip);
                }
                items.push(CheckNow);
                items.push(Quit);
                items
            }
            UpdatePhase::Downloading { .. } | UpdatePhase::Applying { .. } => vec![Quit],
        }
    }

    pub(super) fn select_mode(&mut self, mode: LaunchMode) {
        if self.state.last_mode != mode {
            self.state.last_mode = mode;
            self.save_state();
            if self.notice_tone == NoticeTone::Warn {
                self.notice.clear();
            }
        }
    }

    pub(super) fn move_focus(&mut self, delta: isize) {
        let items = self.visible_controls();
        if items.is_empty() {
            return;
        }
        let idx = items.iter().position(|&c| c == self.focus).unwrap_or(0) as isize;
        let next = (idx + delta).rem_euclid(items.len() as isize) as usize;
        self.focus = items[next];
    }

    pub(super) fn apply_event(&mut self, event: WorkerEvent) {
        match event {
            WorkerEvent::CheckComplete {
                report,
                online_required,
                check_error,
                manual_check,
            } => {
                self.online_required = online_required;
                if let Some(rep) = report {
                    if rep.should_prompt(&self.state, manual_check) {
                        self.focus = match rep.delivery {
                            UpdateDelivery::Auto | UpdateDelivery::PendingRestart => {
                                Control::UpdateAuto
                            }
                            UpdateDelivery::Manual(_) => Control::OpenDownload,
                        };
                        if online_required {
                            self.notice = "当前客户端协议已过期，联网前请先更新至最新版本。".into();
                            self.notice_tone = NoticeTone::Warn;
                        } else if manual_check {
                            self.notice = format!("发现新版本 v{}。", rep.target_version);
                            self.notice_tone = NoticeTone::Ok;
                        }
                        self.phase = UpdatePhase::Available(rep);
                    } else {
                        self.phase = UpdatePhase::UpToDate;
                    }
                } else if let Some(err) = check_error {
                    self.phase = UpdatePhase::Error;
                    if manual_check {
                        self.notice = format!("检查更新失败（{err}），请稍后重试或访问官网下载。");
                        self.notice_tone = NoticeTone::Warn;
                    }
                } else {
                    self.phase = UpdatePhase::UpToDate;
                    if manual_check {
                        self.notice = "当前已是最新版本。".into();
                        self.notice_tone = NoticeTone::Ok;
                    }
                }
            }
            WorkerEvent::DownloadProgress(pct) => {
                if let UpdatePhase::Downloading { percent, .. } = &mut self.phase {
                    *percent = pct.clamp(0, 100);
                }
            }
            WorkerEvent::ReadyToRestart => {
                if let Some(report) = self.phase.report().cloned() {
                    self.phase = UpdatePhase::Applying { report };
                }
                self.notice = "更新包已校验完成，正在退出并安装重启…".into();
                self.notice_tone = NoticeTone::Ok;
                self.exit_requested = true;
            }
            WorkerEvent::DownloadFailed(reason) => {
                if let Some(mut report) = self.phase.report().cloned() {
                    report.delivery = UpdateDelivery::Manual(ManualReason::DownloadFailed);
                    self.phase = UpdatePhase::Available(report);
                    self.focus = Control::OpenDownload;
                } else {
                    self.phase = UpdatePhase::Error;
                }
                self.notice = format!("{reason}，请点击下方按钮手动下载。");
                self.notice_tone = NoticeTone::Warn;
            }
        }
    }

    fn save_state(&self) {
        if let Some(path) = &self.state_path
            && let Err(err) = self.state.save(path)
        {
            warn!("Failed to save launcher state: {err}");
        }
    }

    fn launch_mode(&mut self, mode: LaunchMode) -> bool {
        if matches!(
            self.phase,
            UpdatePhase::Downloading { .. } | UpdatePhase::Applying { .. }
        ) {
            self.notice = "正在下载安装更新，请稍候完成后再进入游戏。".into();
            self.notice_tone = NoticeTone::Warn;
            return false;
        }
        if mode == LaunchMode::Online && self.online_required {
            self.notice = "客户端与服务器版本不兼容，请先更新游戏（单机江湖仍可正常进入）。".into();
            self.notice_tone = NoticeTone::Warn;
            if let Some(report) = self.phase.report() {
                self.focus = match report.delivery {
                    UpdateDelivery::Auto | UpdateDelivery::PendingRestart => Control::UpdateAuto,
                    UpdateDelivery::Manual(_) => Control::OpenDownload,
                };
            }
            return false;
        }
        self.state.last_mode = mode;
        self.save_state();
        if self.preview {
            self.notice = format!(
                "预览模式：模拟启动{}。",
                if mode == LaunchMode::Online {
                    "联网江湖"
                } else {
                    "单机江湖"
                }
            );
            self.notice_tone = NoticeTone::Ok;
            return false;
        }
        let arg = match mode {
            LaunchMode::Offline => "--offline",
            LaunchMode::Online => "--online",
        };
        match updater::relaunch(&[arg]) {
            Ok(()) => {
                self.exit_requested = true;
                true
            }
            Err(err) => {
                self.notice = format!("无法启动游戏进程：{err}");
                self.notice_tone = NoticeTone::Warn;
                false
            }
        }
    }

    fn activate(&mut self, control: Control) {
        match control {
            Control::Offline => {
                if self.state.last_mode == LaunchMode::Offline {
                    self.focus = Control::Start;
                    self.launch_mode(LaunchMode::Offline);
                } else {
                    self.select_mode(LaunchMode::Offline);
                    self.focus = Control::Start;
                }
            }
            Control::Online => {
                if self.state.last_mode == LaunchMode::Online {
                    self.focus = Control::Start;
                    self.launch_mode(LaunchMode::Online);
                } else {
                    self.select_mode(LaunchMode::Online);
                    self.focus = Control::Start;
                }
            }
            Control::Start => {
                self.focus = Control::Start;
                self.launch_mode(self.state.last_mode);
            }
            Control::CheckNow => {
                self.focus = control;
                if let Some(session) = &self.session {
                    self.phase = UpdatePhase::Checking;
                    self.notice = "正在检查最新版本…".into();
                    self.notice_tone = NoticeTone::Info;
                    session.spawn_check(true);
                } else {
                    self.notice = "预览模式不发起网络请求。".into();
                    self.notice_tone = NoticeTone::Info;
                }
            }
            Control::UpdateAuto => {
                self.focus = control;
                if let Some(report) = self.phase.report().cloned() {
                    if let Some(session) = &self.session {
                        self.phase = UpdatePhase::Downloading { report, percent: 0 };
                        self.notice = "正在下载并校验更新包…".into();
                        self.notice_tone = NoticeTone::Info;
                        session.spawn_download_and_apply();
                    } else {
                        self.phase = UpdatePhase::Downloading {
                            report,
                            percent: 62,
                        };
                    }
                }
            }
            Control::OpenDownload => {
                self.focus = control;
                let url = self
                    .phase
                    .report()
                    .map(|r| r.download_url.clone())
                    .unwrap_or_else(|| HOMEPAGE_DOWNLOAD_URL.to_owned());
                self.open_link(&url);
            }
            Control::OpenHomepage => {
                self.focus = control;
                let url = self
                    .phase
                    .report()
                    .map(|r| r.homepage_url.clone())
                    .unwrap_or_else(|| HOMEPAGE_DOWNLOAD_URL.to_owned());
                self.open_link(&url);
            }
            Control::CopyLink => {
                self.focus = control;
                let url = self
                    .phase
                    .report()
                    .map(|r| r.download_url.clone())
                    .unwrap_or_else(|| HOMEPAGE_DOWNLOAD_URL.to_owned());
                if updater::copy_to_clipboard(&url) {
                    self.notice = "已复制下载链接至剪贴板。".into();
                    self.notice_tone = NoticeTone::Ok;
                } else {
                    self.notice = "无法访问剪贴板，请点击「打开官网下载页」。".into();
                    self.notice_tone = NoticeTone::Warn;
                }
            }
            Control::Skip => {
                if let Some(report) = self.phase.report()
                    && !report.online_required
                {
                    let skipped = report.target_version.clone();
                    self.state.skipped_version = Some(skipped.clone());
                    self.save_state();
                    self.phase = UpdatePhase::UpToDate;
                    self.focus = Control::Start;
                    self.notice = format!("已跳过 v{skipped}，后续仍可在更新区重新检查。");
                    self.notice_tone = NoticeTone::Info;
                }
            }
            Control::Quit => {
                self.focus = control;
                self.exit_requested = true;
            }
        }
    }

    fn open_link(&mut self, url: &str) {
        if self.preview {
            self.notice = "预览模式：已校验并模拟打开下载链接。".into();
            self.notice_tone = NoticeTone::Ok;
            return;
        }
        match updater::open_download_url(url) {
            Ok(()) => {
                self.notice = "已在系统浏览器中打开下载地址。".into();
                self.notice_tone = NoticeTone::Ok;
            }
            Err(err) => {
                self.notice = err;
                self.notice_tone = NoticeTone::Warn;
            }
        }
    }
}

pub(crate) fn run() -> AppExit {
    let preview = std::env::args().any(|a| a == "--launcher-preview");
    let offscreen = preview && std::env::args().any(|a| a == "--offscreen");
    let mut app = App::new();
    app.add_plugins(crate::diagnostics::plugins().set(WindowPlugin {
        primary_window: Some(Window {
            name: Some("swordman".into()),
            title: "青墨行 · 启动器".into(),
            resolution: (1152, 648).into(),
            ..default()
        }),
        ..default()
    }));
    if offscreen {
        crate::capture::install(&mut app);
    }
    app.insert_resource(Launcher::new(preview))
        .add_systems(Startup, ui::spawn)
        .add_systems(Update, (poll_updates, interact, ui::draw).chain());
    if preview {
        app.add_systems(Update, preview_capture);
    }
    crate::diagnostics::step("显示启动器");
    app.run()
}

fn poll_updates(mut launcher: ResMut<Launcher>, mut exit: MessageWriter<AppExit>) {
    let events = launcher
        .session
        .as_ref()
        .map(UpdateSession::poll)
        .unwrap_or_default();
    for event in events {
        launcher.apply_event(event);
    }
    if launcher.exit_requested {
        exit.write(AppExit::Success);
    }
}

fn interact(
    mut launcher: ResMut<Launcher>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    buttons: Query<(&Control, &RelativeCursorPosition, &Node)>,
    mut exit: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    if launcher.exit_requested {
        exit.write(AppExit::Success);
        return;
    }
    if keys.just_pressed(Escape) {
        exit.write(AppExit::Success);
        return;
    }
    if keys.just_pressed(Digit1) || keys.just_pressed(Numpad1) {
        launcher.select_mode(LaunchMode::Offline);
        launcher.launch_mode(LaunchMode::Offline);
    } else if keys.just_pressed(Digit2) || keys.just_pressed(Numpad2) {
        launcher.select_mode(LaunchMode::Online);
        launcher.launch_mode(LaunchMode::Online);
    } else if keys.just_pressed(Tab) {
        let back = keys.pressed(ShiftLeft) || keys.pressed(ShiftRight);
        launcher.move_focus(if back { -1 } else { 1 });
    } else if keys.just_pressed(ArrowLeft) {
        if matches!(
            launcher.focus,
            Control::Offline | Control::Online | Control::Start
        ) {
            launcher.select_mode(LaunchMode::Offline);
            launcher.focus = Control::Start;
        } else {
            launcher.move_focus(-1);
        }
    } else if keys.just_pressed(ArrowRight) {
        if matches!(
            launcher.focus,
            Control::Offline | Control::Online | Control::Start
        ) {
            launcher.select_mode(LaunchMode::Online);
            launcher.focus = Control::Start;
        } else {
            launcher.move_focus(1);
        }
    } else if keys.just_pressed(ArrowDown) {
        launcher.move_focus(1);
    } else if keys.just_pressed(ArrowUp) {
        launcher.move_focus(-1);
    } else if keys.just_pressed(Enter) || keys.just_pressed(NumpadEnter) {
        let target = launcher.focus;
        launcher.activate(target);
    } else if mouse.just_pressed(MouseButton::Left) {
        let visible = launcher.visible_controls();
        if let Some((&control, _, _)) = buttons.iter().find(|(control, cursor, node)| {
            cursor.cursor_over && node.display != Display::None && visible.contains(control)
        }) {
            launcher.activate(control);
        }
    }
    if launcher.exit_requested {
        exit.write(AppExit::Success);
    }
}

fn preview_capture(
    mut frames: Local<u32>,
    mut requested: Local<Option<u32>>,
    time: Res<Time<Real>>,
    mut cmd: Commands,
    pending: Query<(), With<Screenshot>>,
    mut exit: MessageWriter<AppExit>,
) {
    *frames += 1;
    if requested.is_none() && *frames >= 24 && time.elapsed_secs() >= 4.0 {
        let _ = std::fs::create_dir_all("target");
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk("target/preview.png"));
        *requested = Some(*frames);
    }
    if let Some(at_frame) = *requested
        && *frames > at_frame + 6
        && pending.is_empty()
    {
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests;
