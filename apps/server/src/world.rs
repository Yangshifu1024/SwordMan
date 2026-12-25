//! One authoritative district, owned by the simulation thread.
use protocol::{
    ErrorCode,
    world::{Change, Command, Update},
};
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, mpsc},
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
    // Last committed simulation frame, even while the publisher is busy.
    latest: Snapshot,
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
#[derive(Default)]
pub struct Host(Mutex<Option<mpsc::SyncSender<Event>>>);
pub struct Seat {
    actor: u64,
    epoch: u32,
    tx: mpsc::SyncSender<Event>,
    finished: tokio::sync::oneshot::Receiver<()>,
    pub rx: watch::Receiver<Option<Arc<Update>>>,
}
impl Host {
    pub fn join(&self, cmd: Command, owner: u64, db: sqlx::PgPool) -> Result<Seat, ErrorCode> {
        let mut host = self.0.lock().map_err(|_| ErrorCode::Unavailable)?;
        let (output, rx) = watch::channel(None);
        let (done, finished) = tokio::sync::oneshot::channel();
        let actor = cmd.actor;
        let epoch = cmd.epoch;
        let mut event = (
            cmd,
            Some(Output {
                tx: output,
                _done: done,
                owner,
                latest: None,
            }),
            Instant::now(),
        );
        if let Some(tx) = host.as_ref() {
            match tx.try_send(event) {
                Ok(()) => {
                    return Ok(Seat {
                        actor,
                        epoch,
                        tx: tx.clone(),
                        finished,
                        rx,
                    });
                }
                Err(mpsc::TrySendError::Full(_)) => return Err(ErrorCode::Unavailable),
                Err(mpsc::TrySendError::Disconnected(e)) => event = e,
            }
        }
        let (tx, events) = mpsc::sync_channel(8192);
        tx.try_send(event).map_err(|_| ErrorCode::Unavailable)?;
        let runtime = tokio::runtime::Handle::current();
        std::thread::Builder::new()
            .name("simulation".into())
            .spawn(move || {
                if let Err(err) = run(events, db, runtime) {
                    eprintln!("world stopped: {err}");
                }
            })
            .map_err(|_| ErrorCode::Unavailable)?;
        *host = Some(tx.clone());
        Ok(Seat {
            actor,
            epoch,
            tx,
            finished,
            rx,
        })
    }
}
impl Seat {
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

fn run(
    events: mpsc::Receiver<Event>,
    db: sqlx::PgPool,
    runtime: tokio::runtime::Handle,
) -> io::Result<()> {
    exchange(events, &db, &runtime)
}
fn exchange(
    events: mpsc::Receiver<Event>,
    db: &sqlx::PgPool,
    runtime: &tokio::runtime::Handle,
) -> io::Result<()> {
    // Only the host can access PostgreSQL. Never expose a changed roster
    // until the district revision has committed.
    let (mut revision, raw): (i64, String) = runtime
        .block_on(
            sqlx::query_as("SELECT revision,directory FROM district_community WHERE shard=1")
                .fetch_one(db),
        )
        .map_err(io::Error::other)?;
    let mut directory: game_core::community::Directory = serde_json::from_str(&raw)?;
    let names: Vec<(i64, String)> = runtime
        .block_on(sqlx::query_as("SELECT id,name FROM characters WHERE shard=1").fetch_all(db))
        .map_err(io::Error::other)?;
    directory
        .names
        .extend(names.into_iter().map(|(i, n)| (i as u64, n)));
    let mut writer = crate::checkpoints::Writer::default();
    let (version, ledger): (i64, String) = runtime
        .block_on(sqlx::query_as("SELECT revision,ledger FROM economy WHERE shard=1").fetch_one(db))
        .map_err(io::Error::other)?;
    writer.revision = version;
    let mut hosted = std::collections::BTreeSet::<u64>::new();
    let mut pending = false;
    let mut sim = swordman_simulation::SimulationHost::new(directory, ledger)?;
    let mut seats = BTreeMap::<u64, (u32, Output)>::new();

    let publish_tx = publisher()?;
    let mut next = Instant::now();
    let period = Duration::from_secs_f64(1. / game_core::TICK_HZ as f64);
    let mut revoke = Vec::new();
    loop {
        let mut commands = std::mem::take(&mut revoke);
        // The seat owns its latest snapshot independently of socket delivery.
        // Flush all departing players in one transaction before releasing leases.
        let leaving = seats
            .extract_if(.., |_, (_, sink)| sink.tx.is_closed())
            .collect::<Vec<_>>();
        if !leaving.is_empty() {
            let final_states = leaving
                .iter()
                .filter_map(|(_, (_, sink))| sink.latest.clone())
                .collect::<Vec<_>>();
            let unchanged = protocol::world::Settlement {
                hosted: hosted.iter().copied().collect(),
                ..Default::default()
            };
            commands.extend(
                runtime
                    .block_on(writer.flush(
                        db,
                        final_states.iter().map(AsRef::as_ref),
                        true,
                        &unchanged,
                    ))
                    .map_err(io::Error::other)?,
            );
            for (actor, (epoch, _)) in leaving {
                writer.forget(actor);
                commands.push(Command {
                    actor,
                    epoch,
                    change: Change::Leave,
                });
            }
        }
        let first = if seats.is_empty() && commands.is_empty() {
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
                    writer.resume(frame, saved);
                }
                owners.push((cmd.actor, sink.owner));
                seats.insert(cmd.actor, (cmd.epoch, sink));
            }
            commands.push(cmd);
        }
        let batch = commands.len();
        let (updates, changed, settlement) = sim.advance(commands, owners)?;
        hosted = settlement.hosted.iter().copied().collect();
        pending = settlement.pending;
        let updates: Vec<Arc<Update>> = updates.into_iter().map(Arc::new).collect();
        // Frames that do not depend on this step's writes are delivered
        // before the flush. The directory revision is a barrier for all.
        let frames: Vec<&Update> = updates.iter().map(AsRef::as_ref).collect();
        let held = changed
            .is_none()
            .then(|| writer.barrier(&frames, &settlement))
            .flatten();
        let (early, late): (Vec<_>, Vec<_>) = match &held {
            Some(held) => updates
                .iter()
                .cloned()
                .partition(|f| !held.contains(&f.actor)),
            None => (Vec::new(), updates.clone()),
        };
        publish(&publish_tx, &mut seats, early)?;
        let db_start = Instant::now();
        revoke = runtime
            .block_on(writer.flush(db, frames, false, &settlement))
            .map_err(io::Error::other)?;
        if let Some(directory) = changed {
            revision=runtime.block_on(sqlx::query_scalar("UPDATE district_community SET directory=$1,revision=revision+1 WHERE shard=1 AND revision=$2 RETURNING revision").bind(directory).bind(revision).fetch_one(db)).map_err(io::Error::other)?;
        }
        let publish_start = Instant::now();
        publish(&publish_tx, &mut seats, late)?;
        drop(updates);
        step.finish(&settlement.timings, db_start, publish_start, batch, oldest);
        next += period;
        // Recover brief scheduling delays with the same fixed steps.
        // Bound the backlog so a long suspension cannot fast-forward a fight.
        if next.elapsed() > Duration::from_millis(250) {
            next = Instant::now();
        }
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

fn publish(
    tx: &mpsc::SyncSender<Batch>,
    seats: &mut BTreeMap<u64, (u32, Output)>,
    frames: Vec<Arc<Update>>,
) -> io::Result<()> {
    let mut entries = Vec::with_capacity(frames.len());
    for frame in frames {
        if let Some((epoch, sink)) = seats.get_mut(&frame.actor)
            && *epoch == frame.epoch
        {
            sink.latest = Some(frame.clone());
            entries.push((sink.tx.clone(), frame));
        }
    }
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
