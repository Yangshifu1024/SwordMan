//! One database writer per district. Commit the bag, escrow and audit entries
//! together before sending acknowledgements. A failed CAS discards the worker.
//! Round trips run off the simulation thread, one ordered job at a time.
use crate::metrics::elapsed;
use protocol::world::{Save, Settlement, Update};
use sqlx::{Connection, MySql, MySqlPool, QueryBuilder};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

struct Checkpoint {
    epoch: u32,
    saved: Save,
    durable: String,
    tick: u64,
}

impl Checkpoint {
    fn same_gameplay(&self, frame: &Update) -> bool {
        self.epoch == frame.epoch
            && !self.durable.is_empty()
            && self.durable == frame.durable
            && self.saved.gold == frame.saved.gold
            && self.saved.xp == frame.saved.xp
            && self.saved.level == frame.saved.level
    }

    fn due(&self, frame: &Update, force: bool) -> bool {
        self.epoch != frame.epoch
            || (self.saved != frame.saved
                && (force
                    || !self.same_gameplay(frame)
                    || frame.tick.abs_diff(self.tick) >= u64::from(game_core::TICK_HZ)))
    }
}

struct HotRow {
    id: i64,
    epoch: i32,
    tick: u64,
    profile: String,
    prior: String,
    hosted: bool,
}

fn retryable(error: &sqlx::Error) -> bool {
    // Only retry when the transaction was definitely rolled back or
    // no connection was acquired. A lost commit response is ambiguous.
    // MySQL InnoDB deadlock (1213) rolls back the entire transaction with SQLSTATE 40001.
    match error {
        sqlx::Error::PoolTimedOut => true,
        sqlx::Error::Database(e) => matches!(e.code().as_deref(), Some("40001")),
        _ => false,
    }
}

/// Committed checkpoint state of the district. Only the simulation thread
/// reads or changes it; database round trips run on `Pipeline` jobs.
#[derive(Default)]
pub struct Writer {
    pub revision: i64,
    /// Revision of the district directory row (`district_community`).
    pub directory: i64,
    last: BTreeMap<u64, Checkpoint>,
    hosted: BTreeSet<u64>,
}

/// Owned writes for one job, computed on the simulation thread against the
/// committed state and executed off it.
struct Plan {
    batch: Vec<Arc<Update>>,
    /// Movement-only rows: one statement, no wallet or hosting changes.
    simple: bool,
    /// Ledger, journal or required wallets: one explicit transaction.
    guarded: bool,
    ledger: Option<String>,
    journal: Vec<String>,
    required: Vec<u64>,
    hosted: BTreeSet<u64>,
    revision: i64,
    directory: Option<(String, i64)>,
}
struct Done {
    committed: BTreeSet<u64>,
    revision: i64,
    directory: Option<i64>,
}

impl Writer {
    pub fn resume(&self, frame: &Update, saved: &mut Save) {
        if let Some(previous) = self.last.get(&frame.actor)
            && previous.saved == *saved
            && previous.same_gameplay(frame)
        {
            saved.profile.clone_from(&frame.saved.profile);
        }
    }
    /// Actors whose frames must wait for this step's writes to commit, or
    /// `None` when every frame must wait. Mirrors the decisions in `plan`:
    /// coalesced position checkpoints never block publication, and economic
    /// or hosting barriers conservatively hold the whole step.
    pub fn barrier(&self, frames: &[&Update], change: &Settlement) -> Option<BTreeSet<u64>> {
        let hosted: BTreeSet<_> = change.hosted.iter().copied().collect();
        if change.ledger.is_some()
            || !change.journal.is_empty()
            || !change.required.is_empty()
            || self.hosted != hosted
        {
            return None;
        }
        Some(
            frames
                .iter()
                .filter(|f| {
                    self.last
                        .get(&f.actor)
                        .is_none_or(|last| !last.same_gameplay(f) && last.due(f, false))
                })
                .map(|f| f.actor)
                .collect(),
        )
    }
    /// Only coalescible position state changed since the committed save.
    fn hot<'a>(
        &self,
        frames: impl IntoIterator<Item = &'a Update>,
        hosted: &BTreeSet<u64>,
    ) -> bool {
        self.hosted == *hosted
            && frames.into_iter().all(|f| {
                self.last
                    .get(&f.actor)
                    .is_some_and(|last| last.same_gameplay(f))
            })
    }
    fn hot_rows<'a>(
        &self,
        frames: impl IntoIterator<Item = &'a Update>,
        hosted: &BTreeSet<u64>,
    ) -> Vec<HotRow> {
        frames
            .into_iter()
            .filter(|f| self.last[&f.actor].due(f, false))
            .map(|f| HotRow {
                id: f.actor as i64,
                epoch: f.epoch as i32,
                tick: f.tick,
                profile: f.saved.profile.clone(),
                prior: self.last[&f.actor].saved.profile.clone(),
                hosted: hosted.contains(&f.actor),
            })
            .collect()
    }
    fn apply_hot(&mut self, rows: Vec<HotRow>) {
        for row in rows {
            if let Some(last) = self.last.get_mut(&(row.id as u64))
                && last.epoch == row.epoch as u32
            {
                last.saved.profile = row.profile;
                last.tick = row.tick;
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn plan<'a>(
        &self,
        frames: impl IntoIterator<Item = &'a Arc<Update>>,
        force: &BTreeSet<u64>,
        ledger: Option<String>,
        journal: Vec<String>,
        required: Vec<u64>,
        hosted: BTreeSet<u64>,
        directory: Option<String>,
    ) -> Option<Plan> {
        let batch = frames
            .into_iter()
            .filter(|f| {
                required.contains(&f.actor)
                    || self.hosted.contains(&f.actor) != hosted.contains(&f.actor)
                    || (ledger.is_some() && hosted.contains(&f.actor))
                    || self
                        .last
                        .get(&f.actor)
                        .is_none_or(|last| last.due(f, force.contains(&f.actor)))
            })
            .cloned()
            .collect::<Vec<_>>();
        let guarded = ledger.is_some() || !journal.is_empty() || !required.is_empty();
        if batch.is_empty() && !guarded && directory.is_none() {
            return None;
        }
        // Non-economic checkpoints need only one atomic statement. Lock in
        // renewal order, keep the session fence and never rewrite balances.
        let simple = !batch.is_empty()
            && !guarded
            && self.hosted == hosted
            && batch.iter().all(|f| {
                !hosted.contains(&f.actor)
                    && self.last.get(&f.actor).is_some_and(|last| {
                        last.epoch == f.epoch
                            && last.saved.level == f.saved.level
                            && last.saved.gold == f.saved.gold
                            && last.saved.xp == f.saved.xp
                    })
            });
        Some(Plan {
            batch,
            simple,
            guarded,
            ledger,
            journal,
            required,
            hosted,
            revision: self.revision,
            directory: directory.map(|d| (d, self.directory)),
        })
    }
    /// Record a committed job. Returns revocations for hosted characters
    /// whose row no longer accepts this controller.
    fn apply(&mut self, plan: &Plan, done: &Done) -> Vec<protocol::world::Command> {
        if let Some(revision) = done.directory {
            self.directory = revision;
        }
        if plan.batch.is_empty() && !plan.guarded {
            return Vec::new();
        }
        if plan.simple {
            crate::metrics::written(done.committed.len(), 0);
            for f in &plan.batch {
                if done.committed.contains(&f.actor) {
                    let last = self.last.get_mut(&f.actor).unwrap();
                    last.tick = f.tick;
                    last.saved.profile.clone_from(&f.saved.profile);
                    last.durable.clone_from(&f.durable);
                }
            }
            return Vec::new();
        }
        self.revision = done.revision;
        crate::metrics::written(
            done.committed.len(),
            done.committed.intersection(&plan.hosted).count(),
        );
        let mut revoke = Vec::new();
        for f in &plan.batch {
            if done.committed.contains(&f.actor) {
                self.last.insert(
                    f.actor,
                    Checkpoint {
                        epoch: f.epoch,
                        saved: f.saved.clone(),
                        durable: f.durable.clone(),
                        tick: f.tick,
                    },
                );
            } else if plan.hosted.contains(&f.actor) {
                revoke.push(protocol::world::Command {
                    actor: f.actor,
                    epoch: f.epoch,
                    change: protocol::world::Change::Revoke,
                });
            }
        }
        self.hosted.clone_from(&plan.hosted);
        revoke
    }
    pub fn forget(&mut self, id: u64) {
        self.last.remove(&id);
    }
}

/// How long a definitely rolled-back write keeps retrying before the
/// district stops. Shorter than the lease, so a stalled database never
/// outlives the controllers it writes for.
const RETRY_FOR: std::time::Duration = std::time::Duration::from_secs(15);

async fn execute(db: &MySqlPool, plan: &Plan) -> Result<Done, sqlx::Error> {
    let start = Instant::now();
    let mut attempt = 0u32;
    let (committed, revision) = loop {
        match commit(db, plan).await {
            Err(e) if retryable(&e) && start.elapsed() < RETRY_FOR => {
                if attempt < 3 || attempt.is_power_of_two() {
                    eprintln!("checkpoint retry {}: {e}", attempt + 1);
                }
                let backoff = 5u64 << attempt.min(8);
                tokio::time::sleep(std::time::Duration::from_millis(backoff.min(1000))).await;
                attempt += 1;
            }
            result => break result?,
        }
    };
    // Never expose a changed roster until the district revision has committed.
    let directory = match &plan.directory {
        Some((directory, revision)) => Some(loop {
            match sqlx::query(
                "UPDATE district_community SET directory=?, revision=revision+1 \
                 WHERE shard=1 AND revision=?",
            )
            .bind(directory)
            .bind(revision)
            .execute(db)
            .await
            {
                // No connection was acquired, so nothing was executed.
                Err(sqlx::Error::PoolTimedOut) if start.elapsed() < RETRY_FOR => {}
                Ok(res) if res.rows_affected() == 1 => break revision + 1,
                Ok(_) => return Err(sqlx::Error::RowNotFound),
                Err(e) => return Err(e),
            }
        }),
        None => None,
    };
    Ok(Done {
        committed,
        revision,
        directory,
    })
}

async fn commit(db: &MySqlPool, plan: &Plan) -> Result<(BTreeSet<u64>, i64), sqlx::Error> {
    let batch = &plan.batch;
    if batch.is_empty() && !plan.guarded {
        return Ok((BTreeSet::new(), plan.revision));
    }
    let start = Instant::now();
    let mut conn = db.acquire().await?;
    elapsed("存档连接获取", start);
    let start = Instant::now();
    let mut tx = conn.begin().await?;
    if plan.simple {
        let mut by_id = BTreeMap::<i64, &Update>::new();
        for f in batch {
            by_id.insert(f.actor as i64, f.as_ref());
        }
        let mut select = QueryBuilder::<MySql>::new(
            "SELECT c.id, c.epoch FROM characters c
             JOIN accounts a ON a.id=c.account AND a.enabled=1
             JOIN sessions s ON s.digest=c.controller AND s.account=c.account
             WHERE c.id IN (",
        );
        {
            let mut sep = select.separated(", ");
            for id in by_id.keys() {
                sep.push_bind(*id);
            }
        }
        select.push(
            ") AND c.lease_until>UTC_TIMESTAMP(6) AND s.expires>UTC_TIMESTAMP(6) AND c.hosted_until IS NULL
             ORDER BY c.id FOR UPDATE OF c",
        );
        let active: Vec<(i64, i32)> = select.build_query_as().fetch_all(&mut *tx).await?;
        let matched: Vec<&Update> = active
            .into_iter()
            .filter_map(|(id, epoch)| {
                let f = by_id.get(&id)?;
                (f.epoch as i32 == epoch).then_some(*f)
            })
            .collect();
        let mut written = BTreeSet::new();
        if !matched.is_empty() {
            let mut update =
                QueryBuilder::<MySql>::new("UPDATE characters SET world_state = CASE id");
            for f in &matched {
                update
                    .push(" WHEN ")
                    .push_bind(f.actor as i64)
                    .push(" THEN ")
                    .push_bind(f.saved.profile.as_str());
            }
            update.push(" END, revision=revision+1, updated=UTC_TIMESTAMP(6) WHERE id IN (");
            {
                let mut sep = update.separated(", ");
                for f in &matched {
                    sep.push_bind(f.actor as i64);
                }
            }
            update.push(")");
            update.build().execute(&mut *tx).await?;
            written.extend(matched.iter().map(|f| f.actor));
        }
        tx.commit().await?;
        elapsed("单语句存档含锁与提交", start);
        return Ok((written, plan.revision));
    }
    if plan.guarded {
        elapsed("结算开启事务", start);
    }
    let mut committed = BTreeSet::new();
    if !batch.is_empty() {
        let start = Instant::now();
        let mut by_id = BTreeMap::<i64, (&Update, bool)>::new();
        for f in batch {
            by_id.insert(f.actor as i64, (f.as_ref(), plan.hosted.contains(&f.actor)));
        }
        let mut select = QueryBuilder::<MySql>::new(
            "SELECT c.id, c.epoch, c.gold FROM characters c
             JOIN accounts a ON a.id=c.account AND a.enabled=1
             JOIN sessions s ON s.digest=c.controller AND s.account=c.account
             WHERE c.id IN (",
        );
        {
            let mut sep = select.separated(", ");
            for id in by_id.keys() {
                sep.push_bind(*id);
            }
        }
        select.push(
            ") AND c.lease_until>UTC_TIMESTAMP(6) AND s.expires>UTC_TIMESTAMP(6)
             ORDER BY c.id FOR UPDATE OF c",
        );
        let active: Vec<(i64, i32, i64)> = select.build_query_as().fetch_all(&mut *tx).await?;
        let matched: Vec<(&Update, i64, bool)> = active
            .into_iter()
            .filter_map(|(id, epoch, prior)| {
                let &(f, host) = by_id.get(&id)?;
                (f.epoch as i32 == epoch).then_some((f, prior, host))
            })
            .collect();
        if !matched.is_empty() {
            let mut update =
                QueryBuilder::<MySql>::new("UPDATE characters SET world_state = CASE id");
            for &(f, _, _) in &matched {
                update
                    .push(" WHEN ")
                    .push_bind(f.actor as i64)
                    .push(" THEN ")
                    .push_bind(f.saved.profile.as_str());
            }
            update.push(" END, level = CASE id");
            for &(f, _, _) in &matched {
                update
                    .push(" WHEN ")
                    .push_bind(f.actor as i64)
                    .push(" THEN ")
                    .push_bind(f.saved.level);
            }
            update.push(" END, xp = CASE id");
            for &(f, _, _) in &matched {
                update
                    .push(" WHEN ")
                    .push_bind(f.actor as i64)
                    .push(" THEN ")
                    .push_bind(f.saved.xp);
            }
            update.push(" END, gold = CASE id");
            for &(f, _, _) in &matched {
                update
                    .push(" WHEN ")
                    .push_bind(f.actor as i64)
                    .push(" THEN ")
                    .push_bind(f.saved.gold);
            }
            update.push(" END, hosted_until = CASE id");
            for &(f, _, host) in &matched {
                update
                    .push(" WHEN ")
                    .push_bind(f.actor as i64)
                    .push(" THEN ");
                if host {
                    update.push("DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 5 SECOND)");
                } else {
                    update.push("NULL");
                }
            }
            update.push(" END, revision=revision+1, updated=UTC_TIMESTAMP(6) WHERE id IN (");
            {
                let mut sep = update.separated(", ");
                for &(f, _, _) in &matched {
                    sep.push_bind(f.actor as i64);
                }
            }
            update.push(")");
            update.build().execute(&mut *tx).await?;
            let gold_notes: Vec<String> = matched
                .iter()
                .filter_map(|&(f, prior, host)| {
                    if prior == f.saved.gold {
                        return None;
                    }
                    let delta = f.saved.gold - prior;
                    Some(format!(
                        "{}{} 角色{} 金币 {} → {} ({}{})",
                        if delta.abs() >= 100_000 { "大额" } else { "" },
                        if host { "托管" } else { "手动" },
                        f.actor,
                        prior,
                        f.saved.gold,
                        if delta > 0 { "+" } else { "" },
                        delta
                    ))
                })
                .collect();
            insert(&mut tx, &gold_notes).await?;
            committed.extend(matched.iter().map(|&(f, _, _)| f.actor));
        }
        elapsed(
            if plan.guarded {
                "结算锁定与更新角色"
            } else {
                "角色与金币流水原子提交"
            },
            start,
        );
    }
    let mut revision = plan.revision;
    if plan.guarded {
        if plan.required.iter().any(|id| !committed.contains(id)) {
            return Err(sqlx::Error::RowNotFound);
        }
        let start = Instant::now();
        // A failed revision fence returns zero updated rows, rolling back the whole transaction.
        if let Some(book) = &plan.ledger {
            let res = sqlx::query(
                "UPDATE economy SET ledger=?, revision=revision+1 WHERE shard=1 AND revision=?",
            )
            .bind(book)
            .bind(plan.revision)
            .execute(&mut *tx)
            .await?;
            if res.rows_affected() != 1 {
                return Err(sqlx::Error::RowNotFound);
            }
            revision = plan.revision + 1;
        }
        insert(&mut tx, &plan.journal).await?;
        elapsed("结算账本与流水", start);
    }
    let commit_start = Instant::now();
    tx.commit().await?;
    if plan.guarded {
        elapsed("结算提交", commit_start);
    }
    Ok((committed, revision))
}

/// Writes merged across steps while an earlier job is in flight. The latest
/// frame per actor carries the cumulative state; journals concatenate in
/// order and the newest ledger, roster and hosted set win.
struct Staged<D> {
    frames: BTreeMap<u64, Arc<Update>>,
    force: BTreeSet<u64>,
    ledger: Option<String>,
    journal: Vec<String>,
    required: BTreeSet<u64>,
    hosted: Option<BTreeSet<u64>>,
    directory: Option<String>,
    /// Actors whose frames wait for these writes.
    dirty: BTreeSet<u64>,
    /// Every frame waits (economy, hosting or roster barrier).
    global: bool,
    departures: Vec<(u64, u32, D)>,
}
impl<D> Default for Staged<D> {
    fn default() -> Self {
        Self {
            frames: BTreeMap::new(),
            force: BTreeSet::new(),
            ledger: None,
            journal: Vec::new(),
            required: BTreeSet::new(),
            hosted: None,
            directory: None,
            dirty: BTreeSet::new(),
            global: false,
            departures: Vec::new(),
        }
    }
}
impl<D> Staged<D> {
    fn is_empty(&self) -> bool {
        self.frames.is_empty()
            && self.departures.is_empty()
            && self.ledger.is_none()
            && self.journal.is_empty()
            && self.required.is_empty()
            && self.directory.is_none()
    }
}

struct Inflight<D> {
    frames: Vec<Arc<Update>>,
    dirty: BTreeSet<u64>,
    global: bool,
    departures: Vec<(u64, u32, D)>,
    started: Instant,
}
enum Finished {
    Hot(Result<Vec<HotRow>, sqlx::Error>),
    Full(Box<Plan>, Result<Done, sqlx::Error>),
}

/// The result of a committed job: frames that may now be published, hosted
/// revocations for the next step, and departed seats whose final state is
/// durable (dropping them releases the lease).
pub struct Completion<D> {
    pub frames: Vec<Arc<Update>>,
    pub revoke: Vec<protocol::world::Command>,
    pub released: Vec<D>,
}
impl<D> Default for Completion<D> {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            revoke: Vec::new(),
            released: Vec::new(),
        }
    }
}
impl<D> Completion<D> {
    fn extend(&mut self, other: Self) {
        self.frames.extend(other.frames);
        self.revoke.extend(other.revoke);
        self.released.extend(other.released);
    }
}

/// One ordered database job at a time, off the simulation thread. The
/// simulation keeps stepping while storage is slow; frames that depend on
/// uncommitted writes are held until their job commits, and later writes
/// are merged into the next job. A definitely rolled-back write is retried;
/// an ambiguous or fenced failure stops the district as before.
pub struct Pipeline<D> {
    pub writer: Writer,
    db: MySqlPool,
    runtime: tokio::runtime::Handle,
    staged: Staged<D>,
    inflight: Option<Inflight<D>>,
    tx: std::sync::mpsc::Sender<Finished>,
    rx: std::sync::mpsc::Receiver<Finished>,
}
impl<D> Pipeline<D> {
    pub fn new(writer: Writer, db: MySqlPool, runtime: tokio::runtime::Handle) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            writer,
            db,
            runtime,
            staged: Staged::default(),
            inflight: None,
            tx,
            rx,
        }
    }
    pub fn idle(&self) -> bool {
        self.inflight.is_none() && self.staged.is_empty()
    }
    /// Persist a departing seat's newest known state, then release it.
    pub fn depart(&mut self, actor: u64, epoch: u32, latest: Option<Arc<Update>>, seat: D) {
        let newest = [
            self.staged.frames.get(&actor).cloned(),
            self.inflight
                .iter()
                .flat_map(|job| job.frames.iter())
                .filter(|f| f.actor == actor)
                .max_by_key(|f| f.tick)
                .cloned(),
            latest,
        ]
        .into_iter()
        .flatten()
        .filter(|f| f.epoch == epoch)
        .max_by_key(|f| f.tick);
        if let Some(frame) = newest {
            self.staged.frames.insert(actor, frame);
            self.staged.force.insert(actor);
        }
        self.staged.departures.push((actor, epoch, seat));
    }
    /// Stage one step. Returns the frames publishable now and the result of
    /// any job that finished since the previous step.
    pub fn step(
        &mut self,
        frames: &[Arc<Update>],
        change: &Settlement,
        directory: Option<String>,
    ) -> std::io::Result<(Vec<Arc<Update>>, Completion<D>)> {
        let mut done = Completion::default();
        if let Ok(finished) = self.rx.try_recv() {
            done.extend(self.finish(finished)?);
        }
        let hosted: BTreeSet<u64> = change.hosted.iter().copied().collect();
        let economic =
            change.ledger.is_some() || !change.journal.is_empty() || !change.required.is_empty();
        let hot = self.staged.is_empty()
            && !economic
            && directory.is_none()
            && self.writer.hot(frames.iter().map(AsRef::as_ref), &hosted);
        if !hot {
            let refs: Vec<&Update> = frames.iter().map(AsRef::as_ref).collect();
            match directory
                .is_none()
                .then(|| self.writer.barrier(&refs, change))
                .flatten()
            {
                Some(held) => self.staged.dirty.extend(held),
                None => self.staged.global = true,
            }
            let staged = &mut self.staged;
            staged
                .frames
                .extend(frames.iter().map(|f| (f.actor, f.clone())));
            if change.ledger.is_some() {
                staged.ledger.clone_from(&change.ledger);
            }
            staged.journal.extend(change.journal.iter().cloned());
            staged.required.extend(change.required.iter().copied());
            staged.hosted = Some(hosted.clone());
            if directory.is_some() {
                staged.directory = directory;
            }
        }
        if self.inflight.is_none() {
            if !self.staged.is_empty() {
                done.extend(self.launch());
            } else if hot {
                let rows = self
                    .writer
                    .hot_rows(frames.iter().map(AsRef::as_ref), &hosted);
                if !rows.is_empty() {
                    let (db, tx) = (self.db.clone(), self.tx.clone());
                    self.runtime.spawn(async move {
                        let _ = tx.send(Finished::Hot(write_hot(db, rows).await));
                    });
                    self.inflight = Some(Inflight {
                        frames: Vec::new(),
                        dirty: BTreeSet::new(),
                        global: false,
                        departures: Vec::new(),
                        started: Instant::now(),
                    });
                }
            }
        }
        let all = self.staged.global || self.inflight.as_ref().is_some_and(|j| j.global);
        let now = if all {
            Vec::new()
        } else {
            frames
                .iter()
                .filter(|f| {
                    !self.staged.dirty.contains(&f.actor)
                        && !self
                            .inflight
                            .as_ref()
                            .is_some_and(|j| j.dirty.contains(&f.actor))
                })
                .cloned()
                .collect()
        };
        Ok((now, done))
    }
    /// Wait until `until` for the in-flight job. Returns its completion, if
    /// any; a merged follow-up job is started at once.
    pub fn wait(&mut self, until: Instant) -> std::io::Result<Option<Completion<D>>> {
        if self.inflight.is_none() {
            return Ok(None);
        }
        let finished = match self
            .rx
            .recv_timeout(until.saturating_duration_since(Instant::now()))
        {
            Ok(finished) => finished,
            Err(_) => return Ok(None),
        };
        let mut done = self.finish(finished)?;
        if self.inflight.is_none() && !self.staged.is_empty() {
            done.extend(self.launch());
        }
        Ok(Some(done))
    }
    fn launch(&mut self) -> Completion<D> {
        let staged = std::mem::take(&mut self.staged);
        let hosted = staged
            .hosted
            .clone()
            .unwrap_or_else(|| self.writer.hosted.clone());
        let plan = self.writer.plan(
            staged.frames.values(),
            &staged.force,
            staged.ledger,
            staged.journal,
            staged.required.into_iter().collect(),
            hosted,
            staged.directory,
        );
        let job = Inflight {
            frames: staged.frames.into_values().collect(),
            dirty: staged.dirty,
            global: staged.global,
            departures: staged.departures,
            started: Instant::now(),
        };
        match plan {
            None => self.complete(job, Vec::new()),
            Some(plan) => {
                let (db, tx) = (self.db.clone(), self.tx.clone());
                self.runtime.spawn(async move {
                    let result = execute(&db, &plan).await;
                    let _ = tx.send(Finished::Full(Box::new(plan), result));
                });
                self.inflight = Some(job);
                Completion::default()
            }
        }
    }
    fn complete(
        &mut self,
        job: Inflight<D>,
        revoke: Vec<protocol::world::Command>,
    ) -> Completion<D> {
        let mut released = Vec::with_capacity(job.departures.len());
        for (actor, epoch, seat) in job.departures {
            if self
                .writer
                .last
                .get(&actor)
                .is_some_and(|l| l.epoch == epoch)
            {
                self.writer.forget(actor);
            }
            released.push(seat);
        }
        Completion {
            frames: job.frames,
            revoke,
            released,
        }
    }
    fn finish(&mut self, finished: Finished) -> std::io::Result<Completion<D>> {
        let job = self
            .inflight
            .take()
            .ok_or_else(|| std::io::Error::other("no checkpoint job in flight"))?;
        elapsed("存档往返", job.started);
        match finished {
            Finished::Hot(Ok(rows)) => self.writer.apply_hot(rows),
            Finished::Hot(Err(e)) => {
                eprintln!("hot checkpoint failed, retaining previous baseline: {e}")
            }
            Finished::Full(plan, Ok(done)) => {
                let revoke = self.writer.apply(&plan, &done);
                return Ok(self.complete(job, revoke));
            }
            Finished::Full(_, Err(e)) => return Err(std::io::Error::other(e)),
        }
        Ok(self.complete(job, Vec::new()))
    }
}
async fn insert(
    tx: &mut sqlx::Transaction<'_, MySql>,
    notes: &[String],
) -> Result<(), sqlx::Error> {
    if !notes.is_empty() {
        let mut qb = QueryBuilder::<MySql>::new("INSERT INTO economy_events(detail) ");
        qb.push_values(notes, |mut b, note| {
            b.push_bind(note.as_str());
        });
        qb.build().execute(&mut **tx).await?;
    }
    Ok(())
}

async fn write_hot(db: MySqlPool, mut rows: Vec<HotRow>) -> Result<Vec<HotRow>, sqlx::Error> {
    if rows.is_empty() {
        return Ok(rows);
    }
    let mut tx = db.begin().await?;
    let mut by_id = BTreeMap::<i64, &HotRow>::new();
    for r in &rows {
        by_id.insert(r.id, r);
    }
    let mut select = QueryBuilder::<MySql>::new(
        "SELECT c.id, c.epoch, c.world_state FROM characters c
         JOIN accounts a ON a.id=c.account AND a.enabled=1
         JOIN sessions s ON s.digest=c.controller AND s.account=c.account
         WHERE c.id IN (",
    );
    {
        let mut sep = select.separated(", ");
        for id in by_id.keys() {
            sep.push_bind(*id);
        }
    }
    select.push(
        ") AND c.lease_until>UTC_TIMESTAMP(6) AND s.expires>UTC_TIMESTAMP(6)
         ORDER BY c.id FOR UPDATE OF c",
    );
    let active: Vec<(i64, i32, Option<String>)> =
        select.build_query_as().fetch_all(&mut *tx).await?;
    let written: BTreeSet<i64> = active
        .into_iter()
        .filter_map(|(id, epoch, world_state)| {
            let r = by_id.get(&id)?;
            (epoch == r.epoch && world_state.as_deref() == Some(r.prior.as_str())).then_some(id)
        })
        .collect();
    if !written.is_empty() {
        let mut update = QueryBuilder::<MySql>::new("UPDATE characters SET world_state = CASE id");
        for &id in &written {
            let r = by_id[&id];
            update
                .push(" WHEN ")
                .push_bind(id)
                .push(" THEN ")
                .push_bind(r.profile.as_str());
        }
        update.push(" END, revision=revision+1, updated=UTC_TIMESTAMP(6) WHERE id IN (");
        {
            let mut sep = update.separated(", ");
            for &id in &written {
                sep.push_bind(id);
            }
        }
        update.push(")");
        update.build().execute(&mut *tx).await?;
    }
    tx.commit().await?;
    rows.retain(|r| written.contains(&r.id));
    crate::metrics::written(rows.len(), rows.iter().filter(|r| r.hosted).count());
    Ok(rows)
}

#[cfg(test)]
mod tests;
