//! One authoritative district, owned by the simulation thread.
use crate::{ack_trace, operations::LiveEdit};
use protocol::{
    ErrorCode,
    world::{Change, Command, Update},
};
use std::{
    collections::BTreeMap,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tokio::sync::watch;

// Dropping the sender wakes the socket only after its final checkpoint.
type Snapshot = Option<Arc<Update>>;
type Sender = watch::Sender<Snapshot>;
struct Output {
    tx: Sender,
    _done: tokio::sync::oneshot::Sender<()>,
    owner: u64,
    graceful: Arc<AtomicBool>,
    // Last committed simulation frame, even while the publisher is busy.
    latest: Snapshot,
    sent_tick: u64,
    withheld_since: Option<u64>,
}
struct Batch {
    queued: Instant,
    entries: Vec<(Sender, Arc<Update>)>,
}
fn publisher() -> io::Result<mpsc::SyncSender<Batch>> {
    // A few batches of slack: a step may publish independent frames before
    // its flush and the remainder after it. Never block the simulation.
    let (tx, rx) = mpsc::sync_channel::<Batch>(4);
    std::thread::Builder::new()
        .name("publish".into())
        .spawn(move || {
            for batch in rx {
                crate::metrics::elapsed("发布排队", batch.queued);
                let start = Instant::now();
                let retired: Vec<_> = batch
                    .entries
                    .into_iter()
                    .map(|(tx, frame)| tx.send_replace(Some(frame)))
                    .collect();
                crate::metrics::elapsed("通知连接", start);
                let start = Instant::now();
                drop(retired);
                crate::metrics::elapsed("释放旧帧", start);
            }
        })?;
    Ok(tx)
}
type Event = (Command, Option<Output>, Instant);
struct MobCommand {
    line: u16,
    id: u64,
    action: String,
    reply: tokio::sync::oneshot::Sender<Result<(), String>>,
}
struct District {
    mobs: mpsc::SyncSender<MobCommand>,
    edits: mpsc::SyncSender<LiveEdit>,
    deleted: mpsc::Sender<u64>,
    tx: mpsc::SyncSender<Event>,
    thread: std::thread::JoinHandle<()>,
    recovering: Arc<AtomicBool>,
}
pub type Notices = tokio::sync::broadcast::Sender<(Arc<[i64]>, Arc<str>)>;
impl Default for Host {
    fn default() -> Self {
        Self {
            district: Default::default(),
            reserve: Default::default(),
            operations: Default::default(),
            notices: tokio::sync::broadcast::channel(64).0,
        }
    }
}
pub struct Host {
    pub notices: Notices,
    pub operations: swordman_simulation::Operations,
    district: Mutex<Option<District>>,
    reserve: Arc<swordman_simulation::LineReserve>,
}
pub struct Seat {
    actor: u64,
    epoch: u32,
    tx: mpsc::SyncSender<Event>,
    finished: tokio::sync::oneshot::Receiver<()>,
    graceful: Arc<AtomicBool>,
    pub rx: watch::Receiver<Option<Arc<Update>>>,
}
impl Host {
    pub async fn manage_mob(&self, line: u16, id: u64, action: &str) -> crate::auth::Result<()> {
        let (reply, result) = tokio::sync::oneshot::channel();
        self.district
            .lock()
            .map_err(|_| crate::auth::unavailable())?
            .as_ref()
            .ok_or_else(|| crate::auth::bad("当前分线没有玩家"))?
            .mobs
            .try_send(MobCommand {
                line,
                id,
                action: action.to_string(),
                reply,
            })
            .map_err(|_| crate::auth::bad("模拟繁忙，请稍后重试"))?;
        tokio::time::timeout(Duration::from_secs(2), result)
            .await
            .map_err(|_| crate::auth::bad("分线未就绪"))?
            .map_err(|_| crate::auth::unavailable())?
            .map_err(crate::auth::bad)
    }
    pub fn queue_edit(&self, task: LiveEdit) -> crate::auth::Result<()> {
        self.district
            .lock()
            .map_err(|_| crate::auth::unavailable())?
            .as_ref()
            .ok_or_else(|| crate::auth::bad("角色已下线"))?
            .edits
            .try_send(task)
            .map_err(|_| crate::auth::bad("模拟繁忙，请稍后重试"))
    }
    pub fn prepare(&self) {
        self.reserve.prepare();
    }

    // 无人入场时没有线程。恢复期间不能只看数据库连通性。
    pub fn healthy(&self) -> bool {
        self.district.lock().is_ok_and(|host| {
            host.as_ref()
                .is_none_or(|d| !d.recovering.load(Ordering::Acquire) && !d.thread.is_finished())
        })
    }

    pub fn forget(&self, actor: u64) {
        if let Ok(host) = self.district.lock()
            && let Some(district) = host.as_ref()
        {
            let _ = district.deleted.send(actor);
        }
    }

    pub fn join(&self, cmd: Command, owner: u64, db: sqlx::MySqlPool) -> Result<Seat, ErrorCode> {
        let mut host = self.district.lock().map_err(|_| ErrorCode::Unavailable)?;
        let (output, rx) = watch::channel(None);
        let (done, finished) = tokio::sync::oneshot::channel();
        let graceful = Arc::new(AtomicBool::new(false));
        let actor = cmd.actor;
        let epoch = cmd.epoch;
        let mut event = (
            cmd,
            Some(Output {
                tx: output,
                _done: done,
                owner,
                graceful: graceful.clone(),
                latest: None,
                sent_tick: 0,
                withheld_since: None,
            }),
            Instant::now(),
        );
        if let Some(district) = host.as_ref() {
            if district.recovering.load(Ordering::Acquire) && !district.thread.is_finished() {
                return Err(ErrorCode::Unavailable);
            }
            match district.tx.try_send(event) {
                Ok(()) => {
                    return Ok(Seat {
                        actor,
                        epoch,
                        tx: district.tx.clone(),
                        finished,
                        graceful,
                        rx,
                    });
                }
                Err(mpsc::TrySendError::Full(_)) => return Err(ErrorCode::Unavailable),
                Err(mpsc::TrySendError::Disconnected(e)) => event = e,
            }
        }
        let (tx, events) = mpsc::sync_channel(8192);
        let (deleted, removals) = mpsc::channel();
        let (edits, requests) = mpsc::sync_channel(32);
        let (mobs, world_commands) = mpsc::sync_channel(16);
        tx.try_send(event).map_err(|_| ErrorCode::Unavailable)?;
        let runtime = tokio::runtime::Handle::current();
        let reserve = self.reserve.clone();
        let operations = self.operations.clone();
        let recovering = Arc::new(AtomicBool::new(false));
        let status = recovering.clone();
        let thread = std::thread::Builder::new()
            .name("simulation".into())
            .spawn(move || {
                // 完整存档失败时，旧连接、待发布帧和未提交世界一并销毁。
                // 只重载已落库状态，不重放失败指令。重载本身失败则停止，
                // 等待下一次入场创建新线程，避免持续故障时循环重试。
                while let Err(err) = exchange(
                    &events,
                    (&removals, &requests, &world_commands),
                    &db,
                    &runtime,
                    reserve.clone(),
                    &status,
                    &operations,
                ) {
                    eprintln!("world stopped: {err}");
                    if status.swap(true, Ordering::AcqRel) {
                        return;
                    }
                    for _ in events.try_iter().take(8192) {}
                    std::thread::sleep(Duration::from_millis(250));
                }
            })
            .map_err(|_| ErrorCode::Unavailable)?;
        *host = Some(District {
            mobs,
            edits,
            deleted,
            tx: tx.clone(),
            thread,
            recovering,
        });
        Ok(Seat {
            actor,
            epoch,
            tx,
            finished,
            graceful,
            rx,
        })
    }
    pub fn close(&self) -> Option<std::thread::JoinHandle<()>> {
        self.district
            .lock()
            .ok()
            .and_then(|mut host| host.take())
            .map(|district| district.thread)
    }
}
impl Seat {
    pub fn mark_client_close(&self) {
        self.graceful.store(true, Ordering::Release);
    }
    pub async fn drain(self) {
        drop(self.rx);
        let _ = self.finished.await;
    }
    pub fn send(&self, change: Change) -> Result<(), ErrorCode> {
        self.tx
            .try_send((
                Command {
                    actor: self.actor,
                    epoch: self.epoch,
                    change,
                },
                None,
                Instant::now(),
            ))
            .map_err(|_| ErrorCode::Unavailable)
    }
}

fn exchange(
    events: &mpsc::Receiver<Event>,
    (removals, requests, world_commands): (
        &mpsc::Receiver<u64>,
        &mpsc::Receiver<LiveEdit>,
        &mpsc::Receiver<MobCommand>,
    ),
    db: &sqlx::MySqlPool,
    runtime: &tokio::runtime::Handle,
    reserve: Arc<swordman_simulation::LineReserve>,
    recovering: &AtomicBool,
    operations: &swordman_simulation::Operations,
) -> io::Result<()> {
    // Only the host can access MySQL. Never expose a changed roster
    // until the district revision has committed.
    let (revision, raw): (i64, String) = runtime
        .block_on(
            sqlx::query_as("SELECT revision,directory FROM district_community WHERE shard=1")
                .fetch_one(db),
        )
        .map_err(io::Error::other)?;
    let mut directory: game_core::community::Directory = serde_json::from_str(&raw)?;
    let names: Vec<(i64, String)> = runtime
        .block_on(sqlx::query_as("SELECT id,name FROM characters WHERE shard=1").fetch_all(db))
        .map_err(io::Error::other)?;
    // 角色表是身份的唯一来源。服务重启也能补上删除已提交而社交清理未落盘的情况。
    let live: BTreeMap<_, _> = names.into_iter().map(|(i, n)| (i as u64, n)).collect();
    let stale: Vec<_> = directory
        .names
        .keys()
        .filter(|id| !live.contains_key(id))
        .copied()
        .collect();
    directory.names = live;
    let mut writer = crate::checkpoints::Writer::default();
    let (version, ledger): (i64, String) = runtime
        .block_on(sqlx::query_as("SELECT revision,ledger FROM economy WHERE shard=1").fetch_one(db))
        .map_err(io::Error::other)?;
    writer.revision = version;
    writer.directory = revision;
    let mut persist = crate::checkpoints::Pipeline::new(writer, db.clone(), runtime.clone());
    let mut pending = false;
    let mut sim = swordman_simulation::SimulationHost::new(directory, ledger)?;
    sim.use_reserve(reserve);
    sim.set_operations(operations.clone());
    for id in stale {
        sim.forget_character(id);
    }
    let mut seats = BTreeMap::<u64, (u32, Output)>::new();

    let publish_tx = publisher()?;
    recovering.store(false, Ordering::Release);
    let mut next = Instant::now();
    let period = Duration::from_secs_f64(1. / game_core::TICK_HZ as f64);
    let mut revoke = Vec::new();
    let mut tick = 0u64;
    let mut backlog = std::collections::VecDeque::new();
    loop {
        let mut commands = std::mem::take(&mut revoke);
        // The seat owns its latest snapshot independently of socket delivery.
        // Leave the simulation at once, but keep each departing seat (and so
        // its lease) until its final state has committed.
        for (actor, (epoch, sink)) in seats.extract_if(.., |_, (_, sink)| sink.tx.is_closed()) {
            let change = if sink.graceful.load(Ordering::Acquire) {
                Change::Leave
            } else {
                Change::Disconnect
            };
            let latest = sink.latest.clone();
            persist.depart(actor, epoch, latest, sink);
            commands.push(Command {
                actor,
                epoch,
                change,
            });
        }
        let first = if seats.is_empty() && commands.is_empty() && persist.idle() {
            operations.clear_map();
            match events.recv_timeout(if pending {
                Duration::from_secs(1)
            } else {
                Duration::from_secs(3600)
            }) {
                Ok(event) => {
                    next = Instant::now();
                    Some(event)
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    next = Instant::now();
                    None
                }
                Err(_) => return Ok(()),
            }
        } else {
            None
        };
        let step = crate::metrics::Step::begin(next);
        let mut active = seats.len();
        let mut oldest = 0;
        let mut owners = vec![];
        for (mut cmd, sink, queued) in first.into_iter().chain(events.try_iter()).take(4096) {
            oldest = oldest.max(queued.elapsed().as_micros() as u64);
            if let Some(sink) = sink {
                if seats.get(&cmd.actor).is_some_and(|(e, _)| *e >= cmd.epoch) {
                    continue;
                }
                if !seats.contains_key(&cmd.actor) {
                    if active >= 2000 {
                        continue;
                    }
                    active += 1;
                }
                // A takeover can acquire the lease between position checkpoints.
                // Carry over only a movement-only change based on the very same
                // committed save. Never transfer a rejected economic mutation.
                if let Change::Join { saved, .. } = &mut cmd.change
                    && let Some((_, previous)) = seats.get(&cmd.actor)
                    && let Some(frame) = previous.latest.as_ref()
                {
                    persist.writer.resume(frame, saved);
                }
                owners.push((cmd.actor, sink.owner));
                seats.insert(cmd.actor, (cmd.epoch, sink));
            }
            commands.push(cmd);
        }
        // 仅由模拟线程修改社交和交易快照，保持现有检查点的修订顺序。
        for id in removals.try_iter() {
            sim.forget_character(id);
        }
        for cmd in world_commands.try_iter().take(4) {
            if !cmd.reply.is_closed() {
                let _ = cmd
                    .reply
                    .send(sim.manage_mob(cmd.line, cmd.id, &cmd.action));
            }
        }
        backlog.extend(requests.try_iter());
        // 单步最多一次管理变更。模拟线程是在线角色的唯一写入者。
        if let Some(task) = backlog.pop_front()
            && !task.reply.is_closed()
        {
            let actor = task.actor;
            if seats
                .get(&actor)
                .is_none_or(|(epoch, _)| *epoch != task.epoch)
            {
                let _ = task.reply.send(Err(crate::auth::bad("角色已下线或被接管")));
            } else if commands
                .iter()
                .any(|cmd| cmd.actor == actor && !matches!(cmd.change, Change::Keys(_)))
            {
                backlog.push_back(task);
            } else {
                match sim.apply_adjustment(actor, task.epoch, &task.edit, &task.saved) {
                    Ok(true) => persist.stage_edit(task),
                    Ok(false) => backlog.push_back(task),
                    Err(e) => {
                        let _ = task.reply.send(Err(crate::auth::bad(e)));
                    }
                }
            }
        }
        let batch = commands.len();
        tick += 1;
        let simulation = Instant::now();
        ack_trace::inputs(&commands, tick, simulation);
        let (updates, changed, settlement) = sim.advance(commands, owners)?;
        pending = settlement.pending;
        let updates: Vec<Arc<Update>> = updates.into_iter().map(Arc::new).collect();
        // Storage never blocks the step. Frames that depend on uncommitted
        // writes are held and published when their job commits.
        let db_start = Instant::now();
        let (now, done) = persist.step(&updates, &settlement, changed)?;
        let publish_start = Instant::now();
        if ack_trace::enabled() {
            eprintln!(
                "ack_step {tick} {} {} {} {} {} {}",
                ack_trace::us(simulation),
                ack_trace::us(db_start),
                ack_trace::us(publish_start),
                updates.len(),
                now.len(),
                u8::from(settlement.ledger.is_some())
            );
        }
        revoke.extend(done.revoke);
        let superseded = publish(&publish_tx, &mut seats, done.frames)?;
        if !superseded.is_empty() {
            sim.force_snapshots(superseded);
        }
        let released_now: std::collections::BTreeSet<u64> = now.iter().map(|f| f.actor).collect();
        let superseded = publish(&publish_tx, &mut seats, now)?;
        if !superseded.is_empty() {
            sim.force_snapshots(superseded);
        }
        if updates.len() > released_now.len() {
            let mut projected_entries = Vec::new();
            for live in &updates {
                if released_now.contains(&live.actor) {
                    continue;
                }
                let Some((epoch, sink)) = seats.get_mut(&live.actor) else {
                    continue;
                };
                if *epoch != live.epoch {
                    continue;
                }
                let Some(since) = sink.withheld_since else {
                    sink.withheld_since = Some(live.tick);
                    continue;
                };
                if live.tick > since
                    && live.tick > sink.sent_tick
                    && let Some(committed) = sink.latest.as_ref()
                    && let Some(projected) =
                        swordman_simulation::SimulationHost::project_motion_frame(committed, live)
                {
                    sink.sent_tick = live.tick;
                    projected_entries.push((sink.tx.clone(), Arc::new(projected)));
                }
            }
            send_batch(&publish_tx, projected_entries)?;
        }
        drop(done.released);
        drop(updates);
        step.finish(
            tick,
            &settlement.timings,
            db_start,
            publish_start,
            batch,
            oldest,
        );
        next += period;
        // Recover brief scheduling delays with the same fixed steps.
        // Bound the backlog so a long suspension cannot fast-forward a fight.
        if next.elapsed() > Duration::from_millis(250) {
            next = Instant::now();
        }
        while let Some(done) = persist.wait(next)? {
            revoke.extend(done.revoke);
            let superseded = publish(&publish_tx, &mut seats, done.frames)?;
            if !superseded.is_empty() {
                sim.force_snapshots(superseded);
            }
            drop(done.released);
        }
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

fn publish(
    tx: &mpsc::SyncSender<Batch>,
    seats: &mut BTreeMap<u64, (u32, Output)>,
    frames: Vec<Arc<Update>>,
) -> io::Result<Vec<u64>> {
    let mut entries = Vec::with_capacity(frames.len());
    let mut superseded = Vec::new();
    for frame in frames {
        if let Some((epoch, sink)) = seats.get_mut(&frame.actor)
            && *epoch == frame.epoch
            // A committed job may finish after a newer frame went out.
            && sink.latest.as_ref().is_none_or(|l| l.tick < frame.tick)
        {
            if ack_trace::enabled() && sink.latest.as_ref().is_none_or(|f| f.ack != frame.ack) {
                eprintln!(
                    "ack_publish {} {} {} {} {}",
                    frame.actor,
                    frame.epoch,
                    frame.ack,
                    frame.tick,
                    ack_trace::us(Instant::now())
                );
            }
            sink.latest = Some(frame.clone());
            sink.withheld_since = None;
            if sink.sent_tick < frame.tick {
                sink.sent_tick = frame.tick;
                entries.push((sink.tx.clone(), frame));
            } else {
                superseded.push(frame.actor);
            }
        }
    }
    send_batch(tx, entries)?;
    Ok(superseded)
}

fn send_batch(tx: &mpsc::SyncSender<Batch>, entries: Vec<(Sender, Arc<Update>)>) -> io::Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    match tx.try_send(Batch {
        queued: Instant::now(),
        entries,
    }) {
        Ok(()) => Ok(()),
        // The publisher is far behind. Wait, preserving frame order: an older
        // frame must never replace a newer one in a seat.
        Err(mpsc::TrySendError::Full(batch)) => {
            let start = Instant::now();
            let sent = tx.send(batch);
            crate::metrics::elapsed("发布线程满载等待", start);
            sent.map_err(|_| io::Error::other("publisher stopped"))
        }
        Err(mpsc::TrySendError::Disconnected(_)) => Err(io::Error::other("publisher stopped")),
    }
}
