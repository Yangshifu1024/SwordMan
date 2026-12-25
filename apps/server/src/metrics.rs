//! Bounded rolling timings. Only the authenticated operator view reads these.
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Mutex,
    time::Instant,
};

#[derive(Clone, Default)]
struct Window {
    samples: BTreeMap<String, VecDeque<u64>>,
    rates: BTreeMap<String, u64>,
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
    fn add(&mut self, key: String, x: u64) {
        let q = self.samples.entry(key).or_default();
        if q.len() == 600 {
            q.pop_front();
        }
        q.push_back(x);
    }
    fn rate(&mut self, key: String, n: u64) {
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
pub fn snapshot() -> Vec<Value> {
    let w = WINDOW.lock().unwrap().clone();
    if w.last.is_some_and(|t| t.elapsed().as_secs() < 5) {
        w.rows()
    } else {
        vec![]
    }
}
// Called only after the statement or transaction has committed.
pub fn written(rows: usize, hosted: usize) {
    let mut w = WINDOW.lock().unwrap();
    w.rate("角色存档行/s".into(), rows as u64);
    w.rate("托管存档行/s".into(), hosted as u64);
}
pub fn elapsed(name: &str, start: Instant) {
    let us = start.elapsed().as_micros() as u64;
    WINDOW.lock().unwrap().add(format!("{name} μs"), us);
}
pub fn compression(start: Instant) {
    WINDOW
        .lock()
        .unwrap()
        .add("单帧编码 μs".into(), start.elapsed().as_micros() as u64);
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
            w.add(
                "逻辑步间隔 μs".into(),
                now.duration_since(last).as_micros() as u64,
            );
        }
        w.last = Some(now);
        w.add("数据库 μs".into(), write);
        w.add("发布入队 μs".into(), dispatch);
        w.add("开步延迟 μs".into(), self.lag);
        if let Some((cpu, queue)) = usage {
            w.add("逻辑线程 CPU μs".into(), cpu);
            w.add("逻辑线程排队 μs".into(), queue);
        }
        w.add("整区单步 μs".into(), work);
        if batch != 0 {
            w.add("最早指令等待 μs".into(), oldest);
        }
        w.add("本步指令数".into(), batch as u64);
        w.rate("角色存档行/s".into(), 0);
        w.rate("托管存档行/s".into(), 0);
        for &(id, items) in lines {
            w.rate(format!("{id}线 快照批/s"), u64::from(items[1] != 0));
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
                    w.add(format!("{id}线 {name} μs"), n);
                }
            }
        }
        w.roll_rates(now);
        w.ticks += 1;
        let step = w.ticks;
        let report = step.is_multiple_of(600).then(|| w.clone());
        drop(w);
        if work > 1_000_000 / game_core::TICK_HZ as u64 || self.lag >= 50_000 && batch > 0 {
            eprintln!(
                "slow_step {}",
                json!({
                    "step":step, "work_us":work, "lag_us":self.lag, "db_us":write,
                    "publish_us":dispatch, "cpu_us":usage.map(|x|x.0),
                    "queue_us":usage.map(|x|x.1), "batch":batch, "oldest_us":oldest,
                    "simulation_us":lines.iter().map(|x|x.1[0]).sum::<u64>(),
                    "snapshot_us":lines.iter().map(|x|x.1[1]).sum::<u64>(),
                })
            );
        }
        if let Some(report) = report {
            eprintln!("perf {}", Value::Array(report.rows()));
        }
    }
}

#[test]
fn rates_count_committed_rows_and_idle_intervals() {
    use std::time::Duration;
    let mut w = Window::default();
    let now = Instant::now();
    w.roll_rates(now);
    for n in [25, 15] {
        w.rate("rows".into(), n);
    }
    w.roll_rates(now + Duration::from_secs(2));
    w.rate("rows".into(), 0);
    w.roll_rates(now + Duration::from_secs(3));
    assert_eq!(w.samples["rows"], [20, 0]);
}
