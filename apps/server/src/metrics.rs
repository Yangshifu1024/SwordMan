//! Bounded rolling timings. Only the authenticated operator view reads these.
//!
//! Hot paths never allocate keys and rarely touch the shared window: worker
//! threads buffer samples locally and merge them opportunistically, so
//! socket, encoder and publisher threads do not contend with the simulation.
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

type Key = &'static str;

#[derive(Clone, Default)]
struct Window {
    samples: BTreeMap<Key, VecDeque<u64>>,
    rates: BTreeMap<Key, u64>,
    since: Option<Instant>,
    last: Option<Instant>,
    ticks: usize,
}
static WINDOW: Mutex<Window> = Mutex::new(Window {
    samples: BTreeMap::new(),
    rates: BTreeMap::new(),
    since: None,
    last: None,
    ticks: 0,
});
impl Window {
    fn add(&mut self, key: Key, x: u64) {
        let q = self.samples.entry(key).or_default();
        if q.len() == 600 {
            q.pop_front();
        }
        q.push_back(x);
    }
    fn rate(&mut self, key: Key, n: u64) {
        *self.rates.entry(key).or_default() += n;
    }
    fn roll_rates(&mut self, now: Instant) {
        let elapsed = now
            .duration_since(*self.since.get_or_insert(now))
            .as_secs_f64();
        if elapsed >= 1.0 {
            self.since = Some(now);
            for (key, n) in std::mem::take(&mut self.rates) {
                self.add(key, (n as f64 / elapsed).round() as u64);
            }
        }
    }
    fn rows(&self) -> Vec<Value> {
        self.samples
            .iter()
            .map(|(k, v)| {
                let mut a: Vec<_> = v.iter().copied().collect();
                a.sort_unstable();
                let p = |pct: usize| a[(a.len() * pct).div_ceil(100) - 1];
                json!({"name":k,"n":a.len(),"p50":p(50),"p95":p(95),"p99":p(99)})
            })
            .collect()
    }
}
/// Intern a bounded set of derived metric names once per thread. Names come
/// from fixed stage labels and line numbers, so the leak is bounded.
fn intern(parts: (u16, &'static str, &'static str)) -> Key {
    thread_local! {
        static NAMES: RefCell<HashMap<(u16, &'static str, &'static str), Key>> =
            RefCell::new(HashMap::new());
    }
    NAMES.with(|names| {
        *names.borrow_mut().entry(parts).or_insert_with(|| {
            let (line, name, unit) = parts;
            let text = if line == 0 {
                format!("{name}{unit}")
            } else {
                format!("{line}线 {name}{unit}")
            };
            Box::leak(text.into_boxed_str())
        })
    })
}

// Samples recorded off the simulation thread. Merged when the buffer fills,
// after a short interval, or whenever the shared lock is free.
struct Local {
    samples: Vec<(Key, u64)>,
    flushed: Instant,
}
const LOCAL_LIMIT: usize = 4096;
fn record(key: Key, x: u64) {
    thread_local! {
        static LOCAL: RefCell<Local> = RefCell::new(Local {
            samples: Vec::with_capacity(256),
            flushed: Instant::now(),
        });
    }
    LOCAL.with(|local| {
        let mut local = local.borrow_mut();
        if local.samples.len() >= LOCAL_LIMIT {
            local.samples.remove(0);
        }
        local.samples.push((key, x));
        if local.samples.len() < 64 && local.flushed.elapsed() < Duration::from_millis(100) {
            return;
        }
        if let Ok(mut w) = WINDOW.try_lock() {
            for (key, x) in local.samples.drain(..) {
                w.add(key, x);
            }
            local.flushed = Instant::now();
        }
    });
}

static HOST: Mutex<Vec<Value>> = Mutex::new(Vec::new());
pub fn snapshot() -> Vec<Value> {
    let w = WINDOW.lock().unwrap().clone();
    let mut rows = HOST.lock().unwrap().clone();
    if w.last.is_some_and(|t| t.elapsed().as_secs() < 5) {
        rows.extend(w.rows());
    }
    for (event, counter) in DisconnectEvent::ALL.iter().zip(&DISCONNECT_EVENTS) {
        let n = counter.load(Ordering::Relaxed);
        if n > 0 {
            rows.push(json!({
                "name": event.metric_name(),
                "n": n,
                "p50": n,
                "p95": n,
                "p99": n,
            }));
        }
    }
    rows
}

#[derive(Default)]
pub struct Machine {
    #[cfg(target_os = "linux")]
    previous: Option<(Instant, [u64; 5])>,
    samples: Window,
}
impl Machine {
    // 只由秒级调度器调用，文件与数据库采样均不进入模拟热路径。
    pub fn sample(&mut self, db: &sqlx::MySqlPool) {
        self.samples.add("账号池连接", u64::from(db.size()));
        self.samples.add("账号池空闲", db.num_idle() as u64);
        #[cfg(target_os = "linux")]
        self.linux();
        *HOST.lock().unwrap() = self.samples.rows();
    }
    #[cfg(target_os = "linux")]
    fn sample_cpu(&mut self, total: u64, idle: u64, steal: u64) {
        if total == 0 {
            return;
        }
        let busy = total.saturating_sub(idle).saturating_sub(steal);
        self.samples.add("主机 CPU %", 100 * busy / total);
        self.samples
            .add("宿主机抢占 CPU %", 100 * steal.min(total) / total);
    }

    #[cfg(target_os = "linux")]
    fn linux(&mut self) {
        fn field(path: &str, key: &str) -> Option<u64> {
            let text = std::fs::read_to_string(path).ok()?;
            text.lines()
                .find(|s| s.starts_with(key))?
                .split_whitespace()
                .nth(1)?
                .parse()
                .ok()
        }
        if let Some(rss) = field("/proc/self/status", "VmRSS:") {
            self.samples.add("进程内存 MiB", rss / 1024);
        }
        if let Some(avail) = field("/proc/meminfo", "MemAvailable:") {
            self.samples.add("主机可用内存 MiB", avail / 1024);
        }
        let Ok(stat) = std::fs::read_to_string("/proc/stat") else {
            return;
        };
        let cpu: Vec<u64> = stat
            .lines()
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .skip(1)
            .take(8)
            .filter_map(|v| v.parse().ok())
            .collect();
        if cpu.len() < 5 {
            return;
        }
        // /proc/stat 第八列是 vCPU 被宿主机占用的时间，不能归入服务进程的 CPU 开销。
        let mut sums = [
            cpu.iter().sum(),
            cpu[3] + cpu[4],
            0,
            0,
            cpu.get(7).copied().unwrap_or(0),
        ];
        let Ok(net) = std::fs::read_to_string("/proc/net/dev") else {
            return;
        };
        for line in net.lines().skip(2) {
            let Some((iface, raw)) = line.split_once(':') else {
                continue;
            };
            if iface.trim() == "lo" {
                continue;
            }
            let fields: Vec<u64> = raw
                .split_whitespace()
                .filter_map(|v| v.parse().ok())
                .collect();
            if fields.len() > 8 {
                sums[2] += fields[0];
                sums[3] += fields[8];
            }
        }
        if let Some((at, prior)) = self.previous.replace((Instant::now(), sums)) {
            let delta = |i: usize| sums[i].saturating_sub(prior[i]);
            self.sample_cpu(delta(0), delta(1), delta(4));
            let elapsed = at.elapsed().as_millis().max(1) as u64;
            self.samples
                .add("主机接收 KiB/s", delta(2) * 1000 / 1024 / elapsed);
            self.samples
                .add("主机发送 KiB/s", delta(3) * 1000 / 1024 / elapsed);
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisconnectEvent {
    ClientClose,
    ReadEof,
    ReadTimeout,
    RateLimit,
    ProtocolReject,
    WelcomeFailed,
    ReplyWriteTimeout,
    FrameWriteTimeout,
    SeatClosed,
    EncodeFailed,
    LeaseExpired,
    RenewFailed,
    RenewRetry,
    ServerClosing,
}
impl DisconnectEvent {
    pub const ALL: [Self; 14] = [
        Self::ClientClose,
        Self::ReadEof,
        Self::ReadTimeout,
        Self::RateLimit,
        Self::ProtocolReject,
        Self::WelcomeFailed,
        Self::ReplyWriteTimeout,
        Self::FrameWriteTimeout,
        Self::SeatClosed,
        Self::EncodeFailed,
        Self::LeaseExpired,
        Self::RenewFailed,
        Self::RenewRetry,
        Self::ServerClosing,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::ClientClose => "客户端主动关闭",
            Self::ReadEof => "读流中断",
            Self::ReadTimeout => "读超时",
            Self::RateLimit => "触发限流",
            Self::ProtocolReject => "协议或状态拒绝",
            Self::WelcomeFailed => "首包发送失败",
            Self::ReplyWriteTimeout => "回包发送超时",
            Self::FrameWriteTimeout => "快照发送超时",
            Self::SeatClosed => "席位通道关闭",
            Self::EncodeFailed => "快照编码失败",
            Self::LeaseExpired => "租约失效或被接管",
            Self::RenewFailed => "租约续期连续失败",
            Self::RenewRetry => "租约续期瞬时重试",
            Self::ServerClosing => "服务停机关闭",
        }
    }
    const fn metric_name(self) -> &'static str {
        match self {
            Self::ClientClose => "累计断开 · 客户端主动关闭",
            Self::ReadEof => "累计断开 · 读流中断",
            Self::ReadTimeout => "累计断开 · 读超时",
            Self::RateLimit => "累计断开 · 触发限流",
            Self::ProtocolReject => "累计断开 · 协议或状态拒绝",
            Self::WelcomeFailed => "累计断开 · 首包发送失败",
            Self::ReplyWriteTimeout => "累计断开 · 回包发送超时",
            Self::FrameWriteTimeout => "累计断开 · 快照发送超时",
            Self::SeatClosed => "累计断开 · 席位通道关闭",
            Self::EncodeFailed => "累计断开 · 快照编码失败",
            Self::LeaseExpired => "累计断开 · 租约失效或被接管",
            Self::RenewFailed => "累计断开 · 租约续期连续失败",
            Self::RenewRetry => "累计事件 · 租约续期瞬时重试",
            Self::ServerClosing => "累计断开 · 服务停机关闭",
        }
    }
}
static DISCONNECT_EVENTS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
pub fn disconnect_event(event: DisconnectEvent) {
    let i = DisconnectEvent::ALL
        .iter()
        .position(|e| *e == event)
        .unwrap_or(0);
    DISCONNECT_EVENTS[i].fetch_add(1, Ordering::Relaxed);
}
// Called only after the statement or transaction has committed.
pub fn written(rows: usize, hosted: usize) {
    let mut w = WINDOW.lock().unwrap();
    w.rate("角色存档行/s", rows as u64);
    w.rate("托管存档行/s", hosted as u64);
}
pub fn elapsed(name: &'static str, start: Instant) {
    sample(name, start.elapsed().as_micros() as u64);
}
/// Record a duration in microseconds under `name μs`.
pub fn sample(name: &'static str, us: u64) {
    record(intern((0, name, " μs")), us);
}
// Complete shared block fallbacks by reason, rolled into per-second rates.
static FALLBACKS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
pub fn fallback(reason: protocol::stream::Fallback) {
    let i = protocol::stream::Fallback::ALL
        .iter()
        .position(|r| *r == reason)
        .unwrap_or(0);
    FALLBACKS[i].fetch_add(1, Ordering::Relaxed);
}
pub fn compression(start: Instant) {
    record("单帧编码 μs", start.elapsed().as_micros() as u64);
}
// Linux exports cumulative thread CPU and runnable-but-waiting time in ns.
// Other platforms still report wall-clock stages and missed deadlines.
fn scheduler() -> Option<(u64, u64)> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let row = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let mut fields = row.split_whitespace();
    Some((fields.next()?.parse().ok()?, fields.next()?.parse().ok()?))
}

pub struct Step {
    start: Instant,
    lag: u64,
    scheduler: Option<(u64, u64)>,
}
impl Step {
    pub fn begin(deadline: Instant) -> Self {
        let start = Instant::now();
        Self {
            start,
            lag: start.saturating_duration_since(deadline).as_micros() as u64,
            scheduler: scheduler(),
        }
    }
    pub fn finish(
        self,
        tick: u64,
        lines: &[(u16, [u64; 6])],
        db: Instant,
        publish: Instant,
        batch: usize,
        oldest: u64,
    ) {
        let now = Instant::now();
        let work = now.duration_since(self.start).as_micros() as u64;
        let write = publish.duration_since(db).as_micros() as u64;
        let dispatch = now.duration_since(publish).as_micros() as u64;
        let usage = self
            .scheduler
            .zip(scheduler())
            .map(|((a, b), (c, d))| (c.saturating_sub(a) / 1000, d.saturating_sub(b) / 1000));
        let mut w = WINDOW.lock().unwrap();
        if w.last.is_some_and(|t| t.elapsed().as_secs() >= 5) {
            *w = Window::default();
        }

        if let Some(last) = w.last {
            w.add("逻辑步间隔 μs", now.duration_since(last).as_micros() as u64);
        }
        w.last = Some(now);
        w.add("数据库 μs", write);
        w.add("发布入队 μs", dispatch);
        w.add("开步延迟 μs", self.lag);
        if let Some((cpu, queue)) = usage {
            w.add("逻辑线程 CPU μs", cpu);
            w.add("逻辑线程排队 μs", queue);
        }
        w.add("整区单步 μs", work);
        if batch != 0 {
            w.add("最早指令等待 μs", oldest);
        }
        w.add("本步指令数", batch as u64);
        w.rate("角色存档行/s", 0);
        w.rate("托管存档行/s", 0);
        for (reason, n) in protocol::stream::Fallback::ALL.iter().zip(&FALLBACKS) {
            w.rate(
                intern((0, reason.label(), "/s")),
                n.swap(0, Ordering::Relaxed),
            );
        }
        for &(id, items) in lines {
            w.rate(intern((id, "快照批", "/s")), u64::from(items[1] != 0));
            for (name, n) in [
                "模拟",
                "快照",
                "怪物与命中",
                "角色战斗准备",
                "移动碰撞",
                "掉落结算",
            ]
            .into_iter()
            .zip(items)
            {
                if n != 0 || name != "快照" {
                    w.add(intern((id, name, " μs")), n);
                }
            }
        }
        w.roll_rates(now);
        w.ticks += 1;
        let step = w.ticks;
        let report = step.is_multiple_of(600).then(|| w.clone());
        drop(w);
        let slow = work > 1_000_000 / game_core::TICK_HZ as u64 || self.lag >= 50_000 && batch > 0;
        if !slow && !crate::ack_trace::enabled() && report.is_none() {
            return;
        }
        let [simulation, snapshot, ai, combat, movement, loot] =
            std::array::from_fn(|i| lines.iter().map(|x| x.1[i]).sum::<u64>());
        if crate::ack_trace::enabled() {
            eprintln!(
                "ack_work {tick} {} {work} {simulation} {snapshot} {ai} {combat} {movement} {loot} {write} {dispatch} {batch}",
                self.lag
            );
        }
        if slow {
            eprintln!(
                "slow_step {}",
                json!({
                    "step":step, "work_us":work, "lag_us":self.lag, "db_us":write,
                    "publish_us":dispatch, "cpu_us":usage.map(|x|x.0),
                    "queue_us":usage.map(|x|x.1), "batch":batch, "oldest_us":oldest,
                    "tick":tick, "simulation_us":simulation,"snapshot_us":snapshot,
                    "ai_us":ai, "combat_us":combat, "movement_us":movement, "loot_us":loot,
                })
            );
        }
        if let Some(report) = report {
            eprintln!("perf {}", Value::Array(report.rows()));
        }
    }
}

#[cfg(test)]
mod tests;
