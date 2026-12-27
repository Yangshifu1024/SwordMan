//! The game owns the write end of a private pipe. A separate, GPU-free copy
//! of this executable sees EOF even if the game cannot run its panic hook.
mod report;
mod window;

use bevy::{
    log::{
        BoxedLayer, tracing,
        tracing_subscriber::{Layer, Registry, layer::Context},
    },
    prelude::*,
};
use report::{Journal, Record};
use std::{
    env,
    io::{self, BufRead, Write},
    panic,
    process::{ChildStdin, Command, Stdio},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

const WATCH: &str = "--diagnostic-watch";
static SINK: OnceLock<Mutex<Sink>> = OnceLock::new();
static PANICKED: AtomicBool = AtomicBool::new(false);

struct Sink {
    start: Instant,
    pipe: Option<ChildStdin>,
    journal: Journal,
}

fn observer() -> io::Result<ChildStdin> {
    let mut process = Command::new(env::current_exe()?)
        .arg(WATCH)
        .stdin(Stdio::piped())
        .spawn()?;
    // Never wait here. The observer lives until the game closes its pipe.
    process
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("missing diagnostic pipe"))
}

fn send(record: Record) {
    let Some(sink) = SINK.get() else { return };
    // A panic hook can run while this same thread is already reporting.
    let mut sink = if matches!(record, Record::Panic(_)) {
        let Ok(sink) = sink.try_lock() else { return };
        sink
    } else {
        let Ok(sink) = sink.lock() else { return };
        sink
    };
    let ms = sink.start.elapsed().as_millis() as u64;
    let fatal = matches!(record, Record::Panic(_) | Record::Exit(1..));
    if !sink.journal.push(ms, &record) {
        return;
    }
    if let Some(pipe) = &mut sink.pipe
        && let Ok(mut line) = serde_json::to_vec(&(ms, record))
    {
        line.push(b'\n');
        if pipe.write_all(&line).is_ok() {
            return;
        }
        sink.pipe = None;
    }
    // A policy may forbid starting an additional process. Preserve the
    // same restricted report in that case, without starting a renderer.
    if fatal {
        sink.journal.save();
    }
}

pub(crate) fn step(label: &'static str) {
    if SINK.get().is_some() {
        send(Record::Step(label.to_owned()));
    }
}

pub(crate) fn entering(progress: &crate::progression::Progress) {
    if SINK.get().is_some() {
        send(Record::Step(format!(
            "同步角色 · {} Lv.{} · 外观 {} · 强化光效 {}",
            progress.school.definition().name,
            progress.level,
            progress.look(),
            progress.glow()
        )));
    }
}

pub(crate) fn graphics(adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>) {
    if let Some(info) = adapter
        && SINK.get().is_some()
    {
        send(Record::Graphics(format!(
            "{:?} {:?} {:04x}:{:04x}",
            info.backend, info.device_type, info.vendor, info.device
        )));
    }
}

pub(crate) fn scene(
    actor: Single<
        (&crate::progression::Progress, &crate::town::Visit),
        With<crate::character::LocalPlayer>,
    >,
    mut last: Local<Option<(crate::character::School, u16, crate::scene::Scene)>>,
) {
    if SINK.get().is_none() {
        return;
    }
    let (progress, visit) = *actor;
    let key = (progress.school, progress.level, visit.scene);
    if *last != Some(key) {
        *last = Some(key);
        send(Record::Step(format!(
            "已入场 · {} Lv.{} · {}",
            progress.school.definition().name,
            progress.level,
            visit.scene.label()
        )));
    }
}

fn read_session(reader: impl BufRead) -> Option<Journal> {
    let mut log = Journal::default();
    for line in reader.lines().map_while(std::result::Result::ok) {
        let Ok((ms, record)) = serde_json::from_str::<(u64, Record)>(&line) else {
            break;
        };
        log.push(ms, &record);
        match record {
            Record::Exit(0) => return None,
            Record::Panic(_) => {
                log.save();
            }
            Record::Exit(_) => break,
            _ => {}
        }
    }
    log.started().then_some(log)
}

fn watch(reader: impl BufRead) {
    if let Some(mut log) = read_session(reader) {
        let path = log.save();
        if let Err(err) = window::show(log, path) {
            eprintln!("无法显示诊断窗口 · {err}");
        }
    }
}

pub(crate) fn run(game: fn() -> AppExit) -> AppExit {
    let first = env::args().nth(1);
    if first.as_deref() == Some(WATCH) {
        watch(io::stdin().lock());
        return AppExit::Success;
    }
    // Scripted capture, CI and profiling consume their own stderr and exit
    // codes. Do not launch a dialog or touch real user data for these runs.
    let mode = match first.as_deref() {
        None | Some("--launcher") => "启动器",
        Some("--offline") => "单机",
        Some("--online") if !env::args().any(|s| s == "--measure-online") => "联网",
        Some("tour" | "--tour") => "地图巡览",
        Some("--practice" | "--battle") => "演武",
        #[cfg(debug_assertions)]
        Some("--diagnostics-preview") => "诊断预览",
        _ => return game(),
    };
    SINK.get_or_init(|| {
        Mutex::new(Sink {
            start: Instant::now(),
            pipe: observer().ok(),
            journal: Journal::default(),
        })
    });
    send(Record::Start(mode.into()));
    let original = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if !PANICKED.swap(true, Ordering::Relaxed) {
            send(Record::Panic(report::panic_detail(info)));
        }
        original(info);
    }));
    #[cfg(debug_assertions)]
    if mode == "诊断预览" {
        step("验证诊断窗口");
        panic!("diagnostics preview");
    }
    let result = game();
    send(Record::Exit(match result {
        AppExit::Success => 0,
        AppExit::Error(code) => code.get(),
    }));
    result
}

struct Warnings;

impl Layer<Registry> for Warnings {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, Registry>) {
        let meta = event.metadata();
        if *meta.level() <= tracing::Level::WARN {
            // Never format arbitrary fields. They may contain account data,
            // chat, local paths, or full network requests.
            let source = meta.module_path().unwrap_or("external");
            send(Record::Warning(format!(
                "{} {}:{}",
                meta.level(),
                source,
                meta.line().unwrap_or(0)
            )));
        }
    }
}

pub(crate) fn plugins() -> bevy::app::PluginGroupBuilder {
    let plugins = DefaultPlugins.build();
    if SINK.get().is_none() {
        return plugins;
    }
    // Bevy's default panic hook consumes ECS errors with an embedded
    // backtrace and skips the previous hook. Keep ours outermost instead.
    plugins
        .disable::<bevy::app::PanicHandlerPlugin>()
        .set(bevy::log::LogPlugin {
            custom_layer: |_| Some(Box::new(Warnings) as BoxedLayer),
            ..default()
        })
}

#[cfg(test)]
mod tests;
