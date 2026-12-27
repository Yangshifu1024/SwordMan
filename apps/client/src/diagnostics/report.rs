use serde::{Deserialize, Serialize};
use std::{
    backtrace::Backtrace,
    collections::VecDeque,
    env, fs,
    io::{self, Write},
    panic::PanicHookInfo,
    path::{Path, PathBuf},
};
use time::OffsetDateTime;

const HISTORY: usize = 40;
const KEEP: usize = 10;
const PREFIX: &str = "swordman-crash-";

#[derive(Serialize, Deserialize)]
pub(super) enum Record {
    Start(String),
    Step(String),
    Warning(String),
    Graphics(String),
    Panic(String),
    Exit(u8),
}

#[derive(Default)]
pub(super) struct Journal {
    pub mode: String,
    pub stage: String,
    pub panic: Option<String>,
    exit: Option<u8>,
    history: VecDeque<(u64, String)>,
    saved: Option<PathBuf>,
    timestamp: String,
    graphics: Option<String>,
}

fn utc() -> String {
    let t = OffsetDateTime::now_utc();
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

fn directory() -> Option<PathBuf> {
    let base = |key| {
        env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        base("LOCALAPPDATA").map(|p| p.join("SwordMan/logs"))
    } else if cfg!(target_os = "macos") {
        base("HOME").map(|p| p.join("Library/Logs/SwordMan"))
    } else {
        base("XDG_STATE_HOME")
            .or_else(|| base("HOME").map(|p| p.join(".local/state")))
            .map(|p| p.join("SwordMan/logs"))
    }
}

impl Journal {
    pub fn started(&self) -> bool {
        !self.mode.is_empty()
    }

    pub fn push(&mut self, ms: u64, record: &Record) -> bool {
        if self.panic.is_some() {
            return matches!(record, Record::Exit(_));
        }
        if matches!(record, Record::Panic(_) | Record::Exit(1..)) {
            self.timestamp = utc();
        }
        let entry = match record {
            Record::Start(mode) => {
                self.mode.clone_from(mode);
                self.stage = "启动客户端".into();
                self.stage.clone()
            }
            Record::Step(label) => {
                self.stage.clone_from(label);
                label.clone()
            }
            Record::Warning(text) => {
                if self.history.iter().any(|(_, line)| line == text) {
                    return false;
                }
                text.clone()
            }
            Record::Graphics(gpu) => {
                self.graphics = Some(gpu.clone());
                "图形设备就绪".into()
            }
            Record::Panic(detail) => {
                self.panic = Some(detail.clone());
                "Rust panic".into()
            }
            Record::Exit(code) => {
                self.exit = Some(*code);
                format!("AppExit {code}")
            }
        };
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back((ms, entry));
        true
    }

    pub fn reason(&self) -> String {
        if let Some(detail) = &self.panic {
            detail.lines().next().unwrap_or("Rust panic").to_owned()
        } else if let Some(code) = self.exit {
            format!("客户端返回错误 · AppExit {code}")
        } else {
            "进程意外中断 · 未收到正常退出标记".into()
        }
    }

    pub fn text(&self) -> String {
        let mut body = format!(
            "青墨行 SwordMan v{} · {} · {} {}\n时间 {} UTC · {}\n图形 {}\n阶段 {}\n异常 {}\n\n近期事件（启动后毫秒）\n",
            env!("CARGO_PKG_VERSION"),
            self.mode,
            env::consts::OS,
            env::consts::ARCH,
            self.timestamp,
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            },
            self.graphics.as_deref().unwrap_or("未获取"),
            self.stage,
            self.reason()
        );
        for (ms, entry) in &self.history {
            body.push_str(&format!("+{ms:>7}  {entry}\n"));
        }
        if let Some(detail) = &self.panic {
            body.push('\n');
            for line in detail.lines().skip(1) {
                body.push_str(line);
                body.push('\n');
            }
        }
        body
    }

    pub fn save(&mut self) -> Option<PathBuf> {
        if self.timestamp.is_empty() {
            self.timestamp = utc();
        }
        if self.saved.is_none() {
            let temp = env::temp_dir().join("SwordMan/logs");
            let directory = if cfg!(debug_assertions) && self.mode == "诊断预览" {
                env::current_dir()
                    .ok()
                    .map(|p| p.join("target/diagnostics-preview"))
            } else {
                directory()
            };
            for dir in directory.into_iter().chain([temp]) {
                if let Ok(file) = write(&dir, &self.timestamp, &self.text()) {
                    self.saved = Some(file);
                    break;
                }
            }
        }
        self.saved.clone()
    }
}

fn write(dir: &Path, timestamp: &str, text: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let mut options = fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let path = dir.join(format!("{PREFIX}{timestamp}-{}.log", std::process::id()));
    let mut file = options.open(&path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    prune(dir);
    Ok(path)
}

fn own_log(name: &str) -> bool {
    let Some(id) = name
        .strip_prefix(PREFIX)
        .and_then(|s| s.strip_suffix(".log"))
    else {
        return false;
    };
    let parts: Vec<_> = id.split('-').collect();
    matches!(parts.as_slice(), [day, time, pid] if day.len() == 8 && time.len() == 6 && !pid.is_empty())
        && parts.iter().all(|s| s.bytes().all(|c| c.is_ascii_digit()))
}

fn prune(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut logs: Vec<_> = entries
        .flatten()
        .filter(|e| {
            e.file_type().is_ok_and(|t| t.is_file()) && e.file_name().to_str().is_some_and(own_log)
        })
        .map(|e| e.path())
        .collect();
    logs.sort_unstable();
    for old in logs.iter().rev().skip(KEEP) {
        let _ = fs::remove_file(old);
    }
}

// Never include the panic payload or raw backtrace. A failed unwrap may
// contain credentials, an HTTP body, a local path, or a player's message.
pub(super) fn category(text: &str) -> &'static str {
    for (needle, reason) in [
        ("Entity despawned", "访问已移除的实体 · Entity despawned"),
        ("wgpu", "图形设备异常 · wgpu"),
        ("GPU", "图形设备异常 · GPU"),
        ("index out of bounds", "数组越界"),
        ("overflow", "数值溢出"),
        ("called \x60Option::unwrap()", "缺少预期数据 · Option"),
        ("called \x60Result::unwrap()", "操作失败 · Result"),
        ("assertion", "断言失败"),
    ] {
        if text.contains(needle) {
            return reason;
        }
    }
    "程序内部异常"
}

pub(super) fn symbols(trace: &str) -> String {
    let mut symbols = String::new();
    for name in trace
        .lines()
        .filter_map(|line| {
            let (index, name) = line.trim_start().split_once(": ")?;
            index.parse::<usize>().ok()?;
            if name.contains("swordman::diagnostics") {
                return None;
            }
            let start = [
                "swordman::",
                "online::",
                "game_core::",
                "bevy_ecs::",
                "bevy_render::",
                "wgpu::",
            ]
            .into_iter()
            .find_map(|marker| name.find(marker))?;
            let symbol = name[start..]
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
                .next()?;
            Some(symbol.chars().take(150).collect::<String>())
        })
        .take(96)
    {
        if !symbols.lines().any(|s| s == name) {
            symbols.push_str(&name);
            symbols.push('\n');
        }
    }
    symbols
}

pub(super) fn panic_detail(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload_as_str().unwrap_or("");
    let reason = category(payload);
    let mut detail = format!("Rust panic · {reason}");
    for marker in [
        "swordman::outfit::equip",
        "swordman::outfit::Worn",
        "swordman::outfit::UmbrellaWorn",
        "swordman::outfit::ArcherWorn",
    ] {
        if payload.contains(marker) {
            detail.push_str(&format!("\n关联符号 {marker}"));
        }
    }
    if let Some(loc) = info.location() {
        let file = loc.file().rsplit(['/', '\\']).next().unwrap_or("?");
        detail.push_str(&format!(
            "\n代码位置 {file}:{}:{}",
            loc.line(),
            loc.column()
        ));
    }
    let trace = symbols(&Backtrace::force_capture().to_string());
    if !trace.is_empty() {
        detail.push_str("\n调用栈（已筛选符号）\n");
        detail.push_str(&trace);
    }
    detail
}

#[cfg(test)]
mod tests;
