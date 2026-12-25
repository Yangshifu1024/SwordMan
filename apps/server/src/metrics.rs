//! Bounded rolling timings. Only the authenticated operator view reads these.
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Mutex,
    time::Instant,
};

#[derive(Default)]
struct Window {
    samples: BTreeMap<String, VecDeque<u64>>,
    last: Option<Instant>,
    ticks: usize,
}
static WINDOW: Mutex<Window> = Mutex::new(Window {
    samples: BTreeMap::new(),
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
    let w = WINDOW.lock().unwrap();
    if w.last.is_some_and(|t| t.elapsed().as_secs() < 5) {
        w.rows()
    } else {
        vec![]
    }
}
pub fn compression(start: Instant) {
    WINDOW
        .lock()
        .unwrap()
        .add("单帧编码 μs".into(), start.elapsed().as_micros() as u64);
}
pub fn tick(lines: &[(u16, [u64; 6])], start: Instant, db: Instant, batch: usize, oldest: u64) {
    let mut w = WINDOW.lock().unwrap();
    if w.last.is_some_and(|t| t.elapsed().as_secs() >= 5) {
        *w = Window::default();
    }
    let now = Instant::now();
    if let Some(last) = w.last {
        w.add(
            "逻辑步间隔 μs".into(),
            now.duration_since(last).as_micros() as u64,
        );
    }
    w.last = Some(now);
    w.add("数据库 μs".into(), db.elapsed().as_micros() as u64);
    w.add("整区单步 μs".into(), start.elapsed().as_micros() as u64);
    if batch != 0 {
        w.add("最早指令等待 μs".into(), oldest);
    }
    w.add("本步指令数".into(), batch as u64);
    for &(id, items) in lines {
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
    w.ticks += 1;
    if w.ticks.is_multiple_of(600) {
        eprintln!("perf {}", Value::Array(w.rows()));
    }
}
