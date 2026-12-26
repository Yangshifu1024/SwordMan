//! 仅用于同机压测。按角色、连接代次和序号与压测端的 CSV 对齐。
//! 时间戳为 Unix 微秒，耗时基于同一单调时钟。日志不包含输入内容、昵称或凭据。
use protocol::world::{Change, Command};
use std::{
    sync::OnceLock,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

struct Clock {
    base: Instant,
    unix_us: u64,
}
static CLOCK: OnceLock<Option<Clock>> = OnceLock::new();

pub fn enabled() -> bool {
    CLOCK
        .get_or_init(|| {
            (std::env::var("SWORDMAN_TRACE_ACK").as_deref() == Ok("1")).then(|| Clock {
                base: Instant::now(),
                unix_us: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_micros() as u64,
            })
        })
        .is_some()
}

pub fn us(t: Instant) -> u64 {
    let Some(Some(clock)) = CLOCK.get() else {
        return 0;
    };
    if t >= clock.base {
        clock.unix_us + t.duration_since(clock.base).as_micros() as u64
    } else {
        clock
            .unix_us
            .saturating_sub(clock.base.duration_since(t).as_micros() as u64)
    }
}

pub fn inputs(commands: &[Command], tick: u64, start: Instant) {
    if !enabled() || commands.is_empty() {
        return;
    }
    use std::fmt::Write;
    let mut line = format!("ack_input {} {tick}", us(start));
    for cmd in commands {
        let sequence = match &cmd.change {
            Change::Keys(i) => i.sequence,
            Change::Operation { sequence, .. } => *sequence,
            _ => continue,
        };
        let _ = write!(line, " {}:{}:{sequence}", cmd.actor, cmd.epoch);
    }
    eprintln!("{line}");
}

/// 与 ack_store 共用任务开始时间。事务期间只采时，结束后一次写出，避免在持锁时写日志。
#[derive(Default)]
pub struct Store(Option<Vec<(&'static str, Instant)>>);

impl Store {
    pub fn start() -> Self {
        Self(enabled().then(|| {
            let mut times = Vec::with_capacity(20);
            times.push(("run", Instant::now()));
            times
        }))
    }

    pub fn mark(&mut self, phase: &'static str) {
        if let Some(times) = &mut self.0 {
            times.push((phase, Instant::now()));
        }
    }

    pub fn finish(mut self, started: Instant, kind: &str, rows: usize, ok: bool) {
        use std::fmt::Write;
        self.mark("done");
        if let Some(times) = self.0 {
            let mut line = format!("tx_trace {} {kind} {rows} {}", us(started), u8::from(ok));
            for (phase, at) in times {
                let _ = write!(line, " {phase}={}", us(at));
            }
            eprintln!("{line}");
        }
    }
}
