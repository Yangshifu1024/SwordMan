//! Cross-platform startup launcher state, version discovery, and Velopack auto-update.
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};
use velopack::{UpdateCheck, UpdateInfo, UpdateManager, VelopackAsset, sources};

pub(crate) const VERSION_URL: &str = match option_env!("SWORDMAN_VERSION_URL") {
    Some(value) if !value.is_empty() => value,
    _ => "https://swordman.io/version.json",
};

pub(crate) const VELOPACK_FEED_URL: &str = match option_env!("SWORDMAN_UPDATES_URL") {
    Some(value) if !value.is_empty() => value,
    _ => "https://github.com/Yangshifu1024/SwordMan/releases/latest/download",
};

pub(crate) const HOMEPAGE_DOWNLOAD_URL: &str = "https://swordman.io/#download";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_REDIRECTS: u32 = 5;

/// Must run at the very start of `main()` before Bevy or diagnostics spawn windows.
/// Avoids auto-applying pending updates inside child game/watcher invocations.
pub fn bootstrap() {
    #[cfg(not(test))]
    {
        let first = std::env::args().nth(1);
        if first.as_deref() == Some("--diagnostic-watch") {
            return;
        }
        let is_launcher = matches!(first.as_deref(), None | Some("--launcher"));
        velopack::VelopackApp::build()
            .set_auto_apply_on_startup(is_launcher)
            .run();
    }
}

pub(crate) fn current_version() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("valid workspace SemVer")
}

pub(crate) fn current_version_tag() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

pub(crate) fn current_platform_key() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows-x86_64"
    } else if cfg!(target_os = "macos") {
        "macos-arm64"
    } else {
        "linux-x86_64"
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum LaunchMode {
    #[default]
    Offline,
    Online,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct LauncherState {
    pub(crate) last_mode: LaunchMode,
    pub(crate) skipped_version: Option<String>,
}

impl LauncherState {
    pub(crate) fn load(path: &Path) -> Self {
        let Ok(bytes) = fs::read(path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, path)
    }

    pub(crate) fn is_skipped(&self, version: &str) -> bool {
        self.skipped_version
            .as_deref()
            .is_some_and(|saved| saved.trim_start_matches('v') == version.trim_start_matches('v'))
    }
}

pub(crate) fn launcher_state_path() -> PathBuf {
    if let Some(parent) = crate::settings::settings_path().parent() {
        parent.join("launcher-state.json")
    } else {
        PathBuf::from("launcher-state.json")
    }
}

fn select_executable(appimage: Option<&Path>, current_exe: PathBuf) -> PathBuf {
    if let Some(path) = appimage
        && !path.as_os_str().is_empty()
        && path.is_file()
    {
        return path.to_path_buf();
    }
    current_exe
}

/// On Linux AppImage, `current_exe()` points inside the temporary FUSE mount
/// which disappears once the parent exits. Always relaunch `$APPIMAGE` on disk.
pub(crate) fn executable_for_relaunch() -> io::Result<PathBuf> {
    let current = std::env::current_exe()?;
    #[cfg(target_os = "linux")]
    {
        let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
        Ok(select_executable(appimage.as_deref(), current))
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(current)
    }
}

pub(crate) fn relaunch(args: &[&str]) -> io::Result<()> {
    #[cfg(test)]
    {
        let _ = args;
        Ok(())
    }
    #[cfg(not(test))]
    {
        let exe = executable_for_relaunch()?;
        Command::new(exe).args(args).spawn().map(|_| ())
    }
}

pub(crate) fn is_trusted_download_url(url: &str) -> bool {
    if url.is_empty()
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\'))
    {
        return false;
    }
    url.starts_with("https://swordman.io/")
        || url.starts_with("https://github.com/Yangshifu1024/SwordMan/")
}

pub(crate) fn sanitize_download_url(raw: Option<&str>) -> String {
    match raw {
        Some(url) if is_trusted_download_url(url) => url.to_owned(),
        _ => HOMEPAGE_DOWNLOAD_URL.to_owned(),
    }
}

pub(crate) fn open_download_url(url: &str) -> Result<(), String> {
    if !is_trusted_download_url(url) {
        return Err("拒绝打开未受信任的下载链接。".into());
    }
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("rundll32.exe");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("/usr/bin/open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    cmd.spawn()
        .map(|_| ())
        .map_err(|_| "无法打开系统浏览器，请复制链接自行下载。".into())
}

pub(crate) fn copy_to_clipboard(text: &str) -> bool {
    arboard::Clipboard::new()
        .and_then(|mut c| c.set_text(text.to_owned()))
        .is_ok()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct VersionManifest {
    #[serde(default)]
    pub(crate) schema: u32,
    pub(crate) version: String,
    #[serde(default)]
    pub(crate) tag: String,
    #[serde(default)]
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) summary: String,
    #[serde(default)]
    pub(crate) homepage_url: String,
    #[serde(default)]
    pub(crate) downloads: BTreeMap<String, String>,
}

impl VersionManifest {
    pub(crate) fn parsed_version(&self) -> Option<Version> {
        Version::parse(self.version.trim().trim_start_matches('v')).ok()
    }

    pub(crate) fn download_for(&self, platform: &str) -> String {
        sanitize_download_url(self.downloads.get(platform).map(String::as_str))
    }

    pub(crate) fn homepage(&self) -> String {
        sanitize_download_url((!self.homepage_url.is_empty()).then_some(self.homepage_url.as_str()))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ServerMode {
    #[serde(default)]
    pub(crate) server_version: Option<String>,
    #[serde(default)]
    pub(crate) min_join_version: Option<u16>,
}

impl ServerMode {
    pub(crate) fn requires_client_update(&self, client_join_version: u16) -> bool {
        self.min_join_version
            .is_some_and(|min| min > client_join_version)
    }

    pub(crate) fn parsed_server_version(&self) -> Option<Version> {
        self.server_version
            .as_deref()
            .and_then(|v| Version::parse(v.trim().trim_start_matches('v')).ok())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ManualReason {
    ReadOnlyVolume,
    NotManaged,
    FeedUnavailable,
    DownloadFailed,
}

impl ManualReason {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::ReadOnlyVolume if cfg!(target_os = "macos") => {
                "当前运行于只读磁盘映像，请先拖入「应用程序」文件夹，或手动下载新版 DMG。"
            }
            Self::ReadOnlyVolume => "当前程序所在目录无写入权限，请手动下载最新版本覆盖。",
            Self::NotManaged => "当前为开发运行或非受管安装版本，请使用以下地址手动更新。",
            Self::FeedUnavailable => "暂未获取自动更新补丁清单，请使用以下地址手动下载。",
            Self::DownloadFailed => "自动下载更新失败，已保留当前版本，请重试或手动下载。",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UpdateDelivery {
    Auto,
    PendingRestart,
    Manual(ManualReason),
}

#[derive(Debug, Clone)]
pub(crate) struct UpdateReport {
    pub(crate) target_version: String,
    pub(crate) title: String,
    pub(crate) summary: String,
    pub(crate) download_url: String,
    pub(crate) homepage_url: String,
    pub(crate) online_required: bool,
    pub(crate) delivery: UpdateDelivery,
    pub(crate) is_newer: bool,
}

impl UpdateReport {
    pub(crate) fn should_prompt(&self, state: &LauncherState, manual_check: bool) -> bool {
        if self.online_required {
            return true;
        }
        if !self.is_newer {
            return false;
        }
        manual_check || !state.is_skipped(&self.target_version)
    }

    pub(crate) fn preview_manual(mandatory: bool) -> Self {
        Self {
            target_version: "0.9.0".into(),
            title: "青墨行 · 预览新版 v0.9.0".into(),
            summary: "新增内置启动器与三端统一自动更新，优化模式切换体验。".into(),
            download_url: format!(
                "https://github.com/Yangshifu1024/SwordMan/releases/download/v0.9.0/SwordMan-v0.9.0-{}{}",
                current_platform_key(),
                if cfg!(target_os = "windows") {
                    "-setup.exe"
                } else if cfg!(target_os = "macos") {
                    ".dmg"
                } else {
                    ".AppImage"
                }
            ),
            homepage_url: HOMEPAGE_DOWNLOAD_URL.into(),
            online_required: mandatory,
            delivery: UpdateDelivery::Manual(if mandatory {
                ManualReason::ReadOnlyVolume
            } else {
                ManualReason::NotManaged
            }),
            is_newer: true,
        }
    }
}

pub(crate) fn is_read_only_location(exe: &Path, is_macos: bool) -> bool {
    if is_macos && exe.starts_with("/Volumes/") {
        return true;
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(parent) = exe.parent()
            && exe.extension().is_some_and(|e| e == "AppImage")
            && !dir_is_writable(parent)
            && !has_pkexec()
        {
            return true;
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".swordman-write-check-{}", std::process::id()));
    match fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(target_os = "linux")]
fn has_pkexec() -> bool {
    Command::new("which")
        .arg("pkexec")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn build_http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(MAX_REDIRECTS)
        .timeout_global(Some(REQUEST_TIMEOUT))
        .build()
        .into()
}

fn fetch_json<T: for<'de> Deserialize<'de>>(agent: &ureq::Agent, url: &str) -> Result<T, String> {
    let mut response = agent
        .get(url)
        .header("cache-control", "no-cache")
        .call()
        .map_err(|_| "无法连接更新服务".to_owned())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status().as_u16()));
    }
    response
        .body_mut()
        .read_json::<T>()
        .map_err(|_| "更新信息格式异常".to_owned())
}

#[derive(Clone)]
enum PendingInstall {
    Update {
        manager: UpdateManager,
        info: Box<UpdateInfo>,
    },
    AlreadyDownloaded {
        manager: UpdateManager,
        asset: VelopackAsset,
    },
}

pub(crate) enum WorkerEvent {
    CheckComplete {
        report: Option<UpdateReport>,
        online_required: bool,
        check_error: Option<String>,
        manual_check: bool,
    },
    DownloadProgress(i16),
    ReadyToRestart,
    DownloadFailed(String),
}

#[derive(Default)]
struct SharedUpdate {
    pending: Option<PendingInstall>,
}

pub(crate) struct UpdateSession {
    events: Mutex<Receiver<WorkerEvent>>,
    tx: Sender<WorkerEvent>,
    shared: Arc<Mutex<SharedUpdate>>,
}

impl UpdateSession {
    pub(crate) fn new() -> Self {
        let (tx, events) = mpsc::channel();
        Self {
            events: Mutex::new(events),
            tx,
            shared: Arc::new(Mutex::new(SharedUpdate::default())),
        }
    }

    pub(crate) fn poll(&self) -> Vec<WorkerEvent> {
        self.events
            .lock()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default()
    }

    pub(crate) fn spawn_check(&self, manual_check: bool) {
        let tx = self.tx.clone();
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let (report, pending, online_required, check_error) = run_check();
            if let Ok(mut guard) = shared.lock() {
                guard.pending = pending;
            }
            let _ = tx.send(WorkerEvent::CheckComplete {
                report,
                online_required,
                check_error,
                manual_check,
            });
        });
    }

    pub(crate) fn spawn_download_and_apply(&self) {
        let pending = self
            .shared
            .lock()
            .ok()
            .and_then(|guard| guard.pending.clone());
        let Some(pending) = pending else {
            let _ = self.tx.send(WorkerEvent::DownloadFailed(
                "当前没有可自动安装的更新包".into(),
            ));
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || match pending {
            PendingInstall::AlreadyDownloaded { manager, asset } => {
                match manager.wait_exit_then_apply_updates(
                    &asset,
                    false,
                    true,
                    Vec::<String>::new(),
                ) {
                    Ok(()) => {
                        let _ = tx.send(WorkerEvent::ReadyToRestart);
                    }
                    Err(err) => {
                        let _ = tx.send(WorkerEvent::DownloadFailed(format!(
                            "启动安装程序失败：{err}"
                        )));
                    }
                }
            }
            PendingInstall::Update { manager, info } => {
                let (ptx, prx) = mpsc::channel::<i16>();
                let progress_tx = tx.clone();
                let forward = std::thread::spawn(move || {
                    let mut last = -1;
                    while let Ok(pct) = prx.recv() {
                        let clamped = pct.clamp(0, 100);
                        if clamped != last {
                            last = clamped;
                            let _ = progress_tx.send(WorkerEvent::DownloadProgress(clamped));
                        }
                    }
                });
                let result = manager.download_updates(&info, Some(ptx));
                let _ = forward.join();
                match result {
                    Ok(()) => {
                        match manager.wait_exit_then_apply_updates(
                            &*info,
                            false,
                            true,
                            Vec::<String>::new(),
                        ) {
                            Ok(()) => {
                                let _ = tx.send(WorkerEvent::ReadyToRestart);
                            }
                            Err(err) => {
                                let _ = tx.send(WorkerEvent::DownloadFailed(format!(
                                    "启动安装程序失败：{err}"
                                )));
                            }
                        }
                    }
                    Err(err) => {
                        let _ =
                            tx.send(WorkerEvent::DownloadFailed(format!("下载校验失败：{err}")));
                    }
                }
            }
        });
    }
}

fn evaluate_versions(
    current: &Version,
    manifest: Option<&VersionManifest>,
    server: Option<&ServerMode>,
    velopack_version: Option<&Version>,
) -> (Option<Version>, bool, bool) {
    let online_required =
        server.is_some_and(|mode| mode.requires_client_update(protocol::JOIN_VERSION));
    let mut best: Option<Version> = None;
    for candidate in [
        velopack_version.cloned(),
        manifest.and_then(VersionManifest::parsed_version),
        server.and_then(ServerMode::parsed_server_version),
    ]
    .into_iter()
    .flatten()
    {
        if best.as_ref().is_none_or(|b| candidate > *b) {
            best = Some(candidate);
        }
    }
    let is_newer = best.as_ref().is_some_and(|v| v > current);
    (best, is_newer, online_required)
}

fn run_check() -> (
    Option<UpdateReport>,
    Option<PendingInstall>,
    bool,
    Option<String>,
) {
    let current = current_version();
    let agent = build_http_agent();
    let mut check_error = None;

    let manifest = match fetch_json::<VersionManifest>(&agent, VERSION_URL) {
        Ok(m) => Some(m),
        Err(err) => {
            check_error = Some(err);
            None
        }
    };

    let server = crate::native_online::server_origin().and_then(|origin| {
        let url = format!("{origin}/api/mode");
        fetch_json::<ServerMode>(&agent, &url).ok()
    });

    let read_only = executable_for_relaunch()
        .map(|exe| is_read_only_location(&exe, cfg!(target_os = "macos")))
        .unwrap_or(false);

    let mut pending = None;
    let delivery: UpdateDelivery;
    let mut velopack_version = None;

    if read_only {
        delivery = UpdateDelivery::Manual(ManualReason::ReadOnlyVolume);
    } else {
        let source = sources::HttpSource::new(VELOPACK_FEED_URL);
        match UpdateManager::new(source, None, None) {
            Ok(manager) => {
                if let Some(asset) = manager.get_update_pending_restart() {
                    velopack_version = Version::parse(&asset.Version).ok();
                    delivery = UpdateDelivery::PendingRestart;
                    pending = Some(PendingInstall::AlreadyDownloaded { manager, asset });
                } else {
                    match manager.check_for_updates() {
                        Ok(UpdateCheck::UpdateAvailable(info)) => {
                            velopack_version = Version::parse(&info.TargetFullRelease.Version).ok();
                            delivery = UpdateDelivery::Auto;
                            pending = Some(PendingInstall::Update { manager, info });
                        }
                        Ok(UpdateCheck::NoUpdateAvailable | UpdateCheck::RemoteIsEmpty) => {
                            delivery = UpdateDelivery::Manual(ManualReason::FeedUnavailable);
                        }
                        Err(err) => {
                            if check_error.is_none() {
                                check_error = Some(format!("自动更新源暂不可用：{err}"));
                            }
                            delivery = UpdateDelivery::Manual(ManualReason::FeedUnavailable);
                        }
                    }
                }
            }
            Err(velopack::Error::NotInstalled(_)) => {
                delivery = UpdateDelivery::Manual(ManualReason::NotManaged);
            }
            Err(_) => {
                delivery = UpdateDelivery::Manual(ManualReason::FeedUnavailable);
            }
        }
    }

    let (best, is_newer, online_required) = evaluate_versions(
        &current,
        manifest.as_ref(),
        server.as_ref(),
        velopack_version.as_ref(),
    );

    if !is_newer && !online_required {
        return (None, None, false, check_error);
    }

    let target_version = best
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_owned());
    let platform = current_platform_key();
    let title = manifest
        .as_ref()
        .map(|m| m.title.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("青墨行 v{target_version}"));
    let summary = manifest
        .as_ref()
        .map(|m| m.summary.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            if online_required {
                "当前客户端协议已过期，请更新后进入联网江湖。".into()
            } else {
                "发现新版本，建议更新以获得最新玩法与修复。".into()
            }
        });
    let download_url = manifest
        .as_ref()
        .map(|m| m.download_for(platform))
        .unwrap_or_else(|| HOMEPAGE_DOWNLOAD_URL.to_owned());
    let homepage_url = manifest
        .as_ref()
        .map(VersionManifest::homepage)
        .unwrap_or_else(|| HOMEPAGE_DOWNLOAD_URL.to_owned());

    let report = UpdateReport {
        target_version,
        title,
        summary,
        download_url,
        homepage_url,
        online_required,
        delivery,
        is_newer,
    };

    (Some(report), pending, online_required, check_error)
}

#[cfg(test)]
mod tests;
