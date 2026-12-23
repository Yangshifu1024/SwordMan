//! Isolated measurement build only. The Metal backend registers its own
//! presented callbacks, and the app marks the same First-to-First interval
//! used by capacity.csv. Leave SWORDMAN_METAL_CSV unset to disable recording.
use std::{
    fs::OpenOptions,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Condvar, LazyLock, Mutex, OnceLock},
    time::Duration,
};

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
}

fn host_time() -> f64 {
    // QuartzCore's host time clock is shared with MTLDrawable.presentedTime.
    unsafe { CACurrentMediaTime() }
}

struct Entry {
    surface: usize,
    drawable: usize,
    submitted: f64,
    presented: Option<f64>,
}

#[derive(Default)]
struct State {
    rows: Vec<Entry>,
    pending: usize,
    closed: bool,
}

static OUTPUT: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    let path = std::env::var_os("SWORDMAN_METAL_CSV").filter(|p| !p.is_empty())?;
    let mut args = std::env::args();
    if !args.any(|s| s.starts_with("--capacity="))
        || std::env::args().any(|s| {
            matches!(
                s.as_str(),
                "--capacity-texture" | "--capacity-proof" | "--capacity-sync"
            )
        })
    {
        return None;
    }
    Some(path.into())
});
static EVENTS: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State {
        rows: Vec::with_capacity(8192),
        ..State::default()
    })
});
static READY: Condvar = Condvar::new();
static START: OnceLock<f64> = OnceLock::new();

#[unsafe(no_mangle)]
pub extern "C" fn swordman_probe_submit(surface: usize, drawable_id: usize) -> usize {
    if OUTPUT.is_none() {
        return 0;
    }
    let Ok(mut s) = EVENTS.lock() else { return 0 };
    if s.closed {
        return 0;
    }
    s.rows.push(Entry {
        surface,
        drawable: drawable_id,
        submitted: host_time(),
        presented: None,
    });
    s.pending += 1;
    s.rows.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn swordman_probe_complete(ticket: usize, presented: f64) {
    let Ok(mut s) = EVENTS.lock() else { return };
    let Some(row) = s.rows.get_mut(ticket.wrapping_sub(1)) else {
        return;
    };
    if row.presented.is_none() {
        row.presented = Some(presented);
        s.pending -= 1;
        if s.closed && s.pending == 0 {
            READY.notify_one();
        }
    }
}

/// Call just after capturing Instant::now() in capacity::start. The first
/// frame that *starts* at or beyond WARM is the first measured frame.
pub(super) fn boundary(tick: u64, warm: u64, end: u64) {
    if tick < warm {
        return;
    }
    let Some(path) = OUTPUT.as_deref() else {
        return;
    };
    let start = *START.get_or_init(host_time);
    if tick < end {
        return;
    }
    // Record the bound before waiting. No drain time enters either sample.
    let finish = host_time();
    let mut state = EVENTS.lock().expect("presentation recorder unavailable");
    if state.closed {
        return;
    }
    state.closed = true;
    let (mut state, _) = READY
        .wait_timeout_while(state, Duration::from_secs(2), |s| s.pending != 0)
        .expect("presentation recorder unavailable");
    let rows = std::mem::take(&mut state.rows);
    drop(state);
    export(path, start, finish, &rows).expect("cannot export SWORDMAN_METAL_CSV");
}

fn export(path: &Path, start: f64, end: f64, rows: &[Entry]) -> io::Result<()> {
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut writer = BufWriter::new(file);
    let mut surfaces = Vec::new();
    let pid = std::process::id();
    writeln!(
        writer,
        "pid,surface,drawable_id,submitted_s,presented_s,status,start_s,end_s"
    )?;
    for e in rows {
        // Surface identity is only meaningful within this process. Never
        // persist an address.
        let id = surfaces
            .iter()
            .position(|s| *s == e.surface)
            .unwrap_or_else(|| {
                surfaces.push(e.surface);
                surfaces.len() - 1
            });
        let (time, status) = match e.presented {
            Some(t) if t > 0. && t.is_finite() => (t, "displayed"),
            Some(0.) => (0., "dropped"),
            Some(_) => (0., "invalid"),
            None => (0., "missing"),
        };
        writeln!(
            writer,
            "{pid},{id},{},{:.9},{time:.9},{status},{start:.9},{end:.9}",
            e.drawable, e.submitted
        )?;
    }
    writer.flush()?;
    eprintln!(
        "Metal presentation PID {pid}, {} submissions, {}",
        rows.len(),
        path.display()
    );
    Ok(())
}
