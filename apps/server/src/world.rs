//! One headless instance of the shipped simulation per server. It runs on its
//! own clock, independently of socket readers and PostgreSQL. Only this process
//! owns sessions and credentials. Never forward raw player messages to the pipe.
use protocol::{
    ErrorCode,
    world::{Change, Command, Update},
};
use std::{
    collections::BTreeMap,
    io::{self, BufRead, BufReader, Write},
    process::{Command as Process, Stdio},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use tokio::sync::watch;

type Output = watch::Sender<Option<Arc<Update>>>;
type Event = (Command, Option<Output>);
#[derive(Default)]
pub struct Host(Mutex<Option<mpsc::SyncSender<Event>>>);
pub struct Seat {
    actor: u64,
    epoch: u32,
    tx: mpsc::SyncSender<Event>,
    pub rx: watch::Receiver<Option<Arc<Update>>>,
}
impl Host {
    pub fn join(&self, cmd: Command, db: sqlx::PgPool) -> Result<Seat, ErrorCode> {
        let mut host = self.0.lock().map_err(|_| ErrorCode::Unavailable)?;
        let (output, rx) = watch::channel(None);
        let actor = cmd.actor;
        let epoch = cmd.epoch;
        let mut event = (cmd, Some(output));
        if let Some(tx) = host.as_ref() {
            match tx.try_send(event) {
                Ok(()) => {
                    return Ok(Seat {
                        actor,
                        epoch,
                        tx: tx.clone(),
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
            rx,
        })
    }
}
impl Seat {
    pub fn send(&self, change: Change) -> Result<(), ErrorCode> {
        self.tx
            .try_send((
                Command {
                    actor: self.actor,
                    epoch: self.epoch,
                    change,
                },
                None,
            ))
            .map_err(|_| ErrorCode::Unavailable)
    }
}

fn run(
    events: mpsc::Receiver<Event>,
    db: sqlx::PgPool,
    runtime: tokio::runtime::Handle,
) -> io::Result<()> {
    let path = std::env::var_os("SWORDMAN_WORLD")
        .map(std::path::PathBuf::from)
        .unwrap_or(std::env::current_exe()?.with_file_name(if cfg!(windows) {
            "swordman.exe"
        } else {
            "swordman"
        }));
    let mut child = Process::new(path)
        .arg("--world-worker")
        .env_remove("DATABASE_URL")
        .env_remove("POSTGRES_PASSWORD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = io::BufWriter::with_capacity(262144, child.stdin.take().unwrap());
    let mut output = BufReader::with_capacity(262144, child.stdout.take().unwrap());
    let result = exchange(events, &mut input, &mut output, &db, &runtime);
    drop(input);
    let _ = child.kill();
    let _ = child.wait();
    result
}
fn exchange(
    events: mpsc::Receiver<Event>,
    input: &mut impl Write,
    output: &mut impl BufRead,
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
    serde_json::to_writer(&mut *input, &(directory, ledger))?;
    input.write_all(b"\n")?;
    input.flush()?;
    let mut seats = BTreeMap::<u64, (u32, Output)>::new();
    let mut line = String::new();
    let mut next = Instant::now();
    let period = Duration::from_secs_f64(1. / game_core::TICK_HZ as f64);
    let mut revoke = Vec::new();
    loop {
        let mut commands = std::mem::take(&mut revoke);
        seats.retain(|&actor, (epoch, sink)| {
            if !sink.is_closed() {
                return true;
            }
            writer.forget(actor);
            commands.push(Command {
                actor,
                epoch: *epoch,
                change: Change::Leave,
            });
            false
        });
        let first = if seats.is_empty() && commands.is_empty() && hosted.is_empty() {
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
        // A disconnected pilot still owns its place. Count a takeover once.
        let mut active = seats.len() + hosted.iter().filter(|id| !seats.contains_key(*id)).count();
        for (cmd, sink) in first.into_iter().chain(events.try_iter()).take(4096) {
            if let Some(sink) = sink {
                if seats.get(&cmd.actor).is_some_and(|(e, _)| *e >= cmd.epoch) {
                    continue;
                }
                if !seats.contains_key(&cmd.actor) && !hosted.contains(&cmd.actor) {
                    if active >= 2000 {
                        continue;
                    }
                    active += 1;
                }
                seats.insert(cmd.actor, (cmd.epoch, sink));
            }
            commands.push(cmd);
        }
        let ids: Vec<_> = commands
            .iter()
            .filter(|c| matches!(c.change, Change::Join { .. }))
            .map(|c| c.actor as i64)
            .collect();
        let owners: Vec<(i64, i64)> = if ids.is_empty() {
            vec![]
        } else {
            runtime
                .block_on(
                    sqlx::query_as("SELECT id,account FROM characters WHERE id=ANY($1)")
                        .bind(&ids)
                        .fetch_all(db),
                )
                .map_err(io::Error::other)?
        };
        serde_json::to_writer(&mut *input, &(commands, owners))?;
        input.write_all(b"\n")?;
        input.flush()?;
        line.clear();
        if output.read_line(&mut line)? == 0 {
            return Err(io::Error::other("worker exited"));
        }
        let (mut updates, changed, settlement, blocks): (
            Vec<Update>,
            Option<String>,
            protocol::world::Settlement,
            Vec<String>,
        ) = serde_json::from_str(&line)?;
        for f in &mut updates {
            if let Some((pos, idx)) = f.crowd.take() {
                f.data.insert_str(pos, &blocks[idx]);
            }
        }
        hosted = settlement.hosted.iter().copied().collect();
        pending = settlement.pending;
        revoke = runtime
            .block_on(writer.flush(db, &updates, &settlement))
            .map_err(io::Error::other)?;
        if let Some(directory) = changed {
            revision=runtime.block_on(sqlx::query_scalar("UPDATE district_community SET directory=$1,revision=revision+1 WHERE shard=1 AND revision=$2 RETURNING revision").bind(directory).bind(revision).fetch_one(db)).map_err(io::Error::other)?;
        }
        for state in updates {
            if let Some((epoch, sink)) = seats.get(&state.actor)
                && *epoch == state.epoch
            {
                sink.send_replace(Some(Arc::new(state)));
            }
        }
        next += period;
        if next.elapsed() > period * 5 {
            next = Instant::now();
        }
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}
