//! One database writer per district. Commit the bag, escrow and audit entries
//! together before sending acknowledgements. A failed CAS discards the worker.
//! Round trips run off the simulation thread, one ordered job at a time.
use crate::metrics::elapsed;
use protocol::world::{Save, Settlement, Update};
use sqlx::Connection;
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
    match error {
        sqlx::Error::PoolTimedOut => true,
        sqlx::Error::Database(e) => matches!(e.code().as_deref(), Some("40001" | "40P01")),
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
    /// Synchronous flush, for tests: plan, execute and apply one step.
    #[cfg(test)]
    async fn flush<'a>(
        &mut self,
        db: &sqlx::PgPool,
        frames: impl IntoIterator<Item = &'a Update>,
        force: bool,
        change: &Settlement,
    ) -> Result<Vec<protocol::world::Command>, sqlx::Error> {
        // Only persisted fields matter here; the shared block is not stored.
        let frames: Vec<_> = frames
            .into_iter()
            .map(|f| {
                Arc::new(Update {
                    actor: f.actor,
                    epoch: f.epoch,
                    tick: f.tick,
                    ack: f.ack,
                    saved: f.saved.clone(),
                    durable: f.durable.clone(),
                    block: None,
                    data: f.data.clone(),
                })
            })
            .collect();
        let forced = if force {
            frames.iter().map(|f| f.actor).collect()
        } else {
            BTreeSet::new()
        };
        let Some(plan) = self.plan(
            &frames,
            &forced,
            change.ledger.clone(),
            change.journal.clone(),
            change.required.clone(),
            change.hosted.iter().copied().collect(),
            None,
        ) else {
            return Ok(Vec::new());
        };
        let done = execute(db, &plan).await?;
        Ok(self.apply(&plan, &done))
    }
}

/// How long a definitely rolled-back write keeps retrying before the
/// district stops. Shorter than the lease, so a stalled database never
/// outlives the controllers it writes for.
const RETRY_FOR: std::time::Duration = std::time::Duration::from_secs(15);

async fn execute(db: &sqlx::PgPool, plan: &Plan) -> Result<Done, sqlx::Error> {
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
            match sqlx::query_scalar::<_, i64>(
                "UPDATE district_community SET directory=$1,revision=revision+1 \
                 WHERE shard=1 AND revision=$2 RETURNING revision",
            )
            .bind(directory)
            .bind(revision)
            .fetch_one(db)
            .await
            {
                // No connection was acquired, so nothing was executed.
                Err(sqlx::Error::PoolTimedOut) if start.elapsed() < RETRY_FOR => {}
                result => break result?,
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

async fn commit(db: &sqlx::PgPool, plan: &Plan) -> Result<(BTreeSet<u64>, i64), sqlx::Error> {
    let batch = &plan.batch;
    if batch.is_empty() && !plan.guarded {
        return Ok((BTreeSet::new(), plan.revision));
    }
    let start = Instant::now();
    let mut conn = db.acquire().await?;
    elapsed("存档连接获取", start);
    let start = Instant::now();
    if plan.simple {
        let written = sqlx::query_scalar::<_,i64>(
            "WITH active AS MATERIALIZED (
             SELECT c.id, b.profile FROM unnest($1::bigint[],$2::int[],$3::text[]) b(actor,epoch,profile)
             JOIN characters c ON c.id=b.actor AND c.epoch=b.epoch
             JOIN accounts a ON a.id=c.account AND a.enabled
             JOIN sessions s ON s.digest=c.controller AND s.account=c.account
             WHERE c.lease_until>now() AND s.expires>now() AND c.hosted_until IS NULL
             ORDER BY c.id FOR UPDATE OF c)
             UPDATE characters c SET world_state=active.profile, revision=c.revision+1, updated=now()
             FROM active WHERE c.id=active.id RETURNING c.id")
            .bind(batch.iter().map(|p|p.actor as i64).collect::<Vec<_>>())
            .bind(batch.iter().map(|p|p.epoch as i32).collect::<Vec<_>>())
            .bind(batch.iter().map(|p|p.saved.profile.as_str()).collect::<Vec<_>>())
            .fetch_all(&mut *conn).await?.into_iter().map(|id| id as u64).collect();
        elapsed("单语句存档含锁与提交", start);
        return Ok((written, plan.revision));
    }
    // Ordinary loot, combat and pilot checkpoints have no independent
    // ledger fence. Their gold audit can commit in the UPDATE statement.
    // A market mutation still needs explicit rollback on either fence.
    let (mut transaction, direct) = if plan.guarded {
        let tx = conn.begin().await?;
        elapsed("结算开启事务", start);
        (Some(tx), None)
    } else {
        (None, Some(&mut *conn))
    };
    let mut committed = BTreeSet::new();
    if !batch.is_empty() {
        let start = Instant::now();
        let executor = match &mut transaction {
            Some(tx) => &mut **tx,
            None => direct.unwrap(),
        };
        let ids = sqlx::query_scalar::<_,i64>(
    "WITH before AS MATERIALIZED (SELECT id,gold FROM characters WHERE id=ANY($1) ORDER BY id FOR UPDATE), changed AS (
    UPDATE characters c SET world_state=b.profile,level=b.lvl,xp=b.xp,gold=b.gold,
    revision=c.revision+1,updated=now(), hosted_until=CASE WHEN b.host THEN now()+interval '5 seconds' END
    FROM unnest($1::bigint[],$2::int[],$3::text[],$4::int[],$5::bigint[],$6::bigint[],$7::bool[])
    AS b(actor,epoch,profile,lvl,xp,gold,host), accounts a,before old
    WHERE c.id=b.actor AND c.id=old.id AND c.epoch=b.epoch AND c.account=a.id AND a.enabled
    AND c.lease_until>now() AND EXISTS
    (SELECT 1 FROM sessions s WHERE c.controller=s.digest AND s.expires>now())
    RETURNING c.id,old.gold AS prior,c.gold,b.host),
    audit AS (INSERT INTO economy_events(detail)
      SELECT concat(CASE WHEN abs(gold-prior)>=100000 THEN '大额' ELSE '' END,
        CASE WHEN host THEN '托管' ELSE '手动' END,' 角色',id,' 金币 ',prior,' → ',gold,
        ' (',CASE WHEN gold>prior THEN '+' ELSE '' END,gold-prior,')')
      FROM changed WHERE prior<>gold)
    SELECT id FROM changed")
    .bind(batch.iter().map(|p|p.actor as i64).collect::<Vec<_>>())
    .bind(batch.iter().map(|p|p.epoch as i32).collect::<Vec<_>>())
    .bind(batch.iter().map(|p|p.saved.profile.as_str()).collect::<Vec<_>>())
    .bind(batch.iter().map(|p|p.saved.level).collect::<Vec<_>>())
    .bind(batch.iter().map(|p|p.saved.xp).collect::<Vec<_>>())
    .bind(batch.iter().map(|p|p.saved.gold).collect::<Vec<_>>())
    .bind(batch.iter().map(|p|plan.hosted.contains(&p.actor)).collect::<Vec<_>>())
    .fetch_all(executor).await?;
        elapsed(
            if plan.guarded {
                "结算锁定与更新角色"
            } else {
                "角色与金币流水原子提交"
            },
            start,
        );
        committed.extend(ids.into_iter().map(|id| id as u64));
    }
    let mut revision = plan.revision;
    if let Some(mut tx) = transaction {
        if plan.required.iter().any(|id| !committed.contains(id)) {
            return Err(sqlx::Error::RowNotFound);
        }
        let start = Instant::now();
        // A single round trip for escrow and audit. A failed revision fence
        // returns no row, causing the entire wallet transaction to roll back.
        if let Some(book) = &plan.ledger {
            revision = sqlx::query_scalar::<_, i64>(
                "WITH updated AS (
                UPDATE economy SET ledger=$1,revision=revision+1
                WHERE shard=1 AND revision=$2 RETURNING revision
             ), audit AS (
                INSERT INTO economy_events(detail) SELECT unnest($3::text[]) FROM updated
             ) SELECT revision FROM updated",
            )
            .bind(book)
            .bind(plan.revision)
            .bind(&plan.journal)
            .fetch_one(&mut *tx)
            .await?;
        } else {
            insert(&mut tx, &plan.journal).await?;
        }
        elapsed("结算账本与流水", start);
        let start = Instant::now();
        tx.commit().await?;
        elapsed("结算提交", start);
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
    db: sqlx::PgPool,
    runtime: tokio::runtime::Handle,
    staged: Staged<D>,
    inflight: Option<Inflight<D>>,
    tx: std::sync::mpsc::Sender<Finished>,
    rx: std::sync::mpsc::Receiver<Finished>,
}
impl<D> Pipeline<D> {
    pub fn new(writer: Writer, db: sqlx::PgPool, runtime: tokio::runtime::Handle) -> Self {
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
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    notes: &[String],
) -> Result<(), sqlx::Error> {
    if !notes.is_empty() {
        sqlx::query("INSERT INTO economy_events(detail) SELECT unnest($1::text[])")
            .bind(notes)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

#[test]
fn only_hot_state_is_deferred_and_takeover_checks_the_committed_save() {
    let mut writer = Writer::default();
    let saved = Save {
        school: "Swordsman".into(),
        profile: "start".into(),
        gold: 10,
        xp: 1,
        level: 1,
    };
    let last = Checkpoint {
        epoch: 3,
        tick: 3,
        saved: saved.clone(),
        durable: "bag".into(),
    };
    let mut frame = Update {
        actor: 10,
        epoch: 3,
        tick: 6,
        ack: 1,
        saved: saved.clone(),
        durable: "bag".into(),
        block: None,
        data: String::new(),
    };
    frame.saved.profile = "moved".into();
    assert!(!last.due(&frame, false));
    assert!(last.due(&frame, true));
    frame.tick += u64::from(game_core::TICK_HZ);
    assert!(last.due(&frame, false));
    frame.tick = 6;
    frame.saved.gold += 1;
    assert!(last.due(&frame, false));
    frame.saved.gold -= 1;
    frame.durable = "new bag".into();
    assert!(last.due(&frame, false));
    writer.last.insert(10, last);
    let mut resumed = saved.clone();
    writer.resume(&frame, &mut resumed);
    assert_eq!(resumed, saved);
    frame.durable = "bag".into();
    writer.resume(&frame, &mut resumed);
    assert_eq!(resumed, frame.saved);
    let mut stale = saved;
    stale.xp = 9;
    writer.resume(&frame, &mut stale);
    assert_eq!(stale.profile, "start");
}

async fn write_hot(db: sqlx::PgPool, mut rows: Vec<HotRow>) -> Result<Vec<HotRow>, sqlx::Error> {
    let written:BTreeSet<i64>=sqlx::query_scalar(
        "WITH active AS MATERIALIZED (
         SELECT c.id,b.profile FROM unnest($1::bigint[],$2::int[],$3::text[],$4::text[]) b(actor,epoch,profile,prior)
         JOIN characters c ON c.id=b.actor AND c.epoch=b.epoch AND c.world_state=b.prior
         JOIN accounts a ON a.id=c.account AND a.enabled
         JOIN sessions s ON s.digest=c.controller AND s.account=c.account
         WHERE c.lease_until>now() AND s.expires>now()
         ORDER BY c.id FOR UPDATE OF c)
         UPDATE characters c SET world_state=active.profile,revision=c.revision+1,updated=now()
         FROM active WHERE c.id=active.id RETURNING c.id")
        .bind(rows.iter().map(|r|r.id).collect::<Vec<_>>())
        .bind(rows.iter().map(|r|r.epoch).collect::<Vec<_>>())
        .bind(rows.iter().map(|r|r.profile.as_str()).collect::<Vec<_>>())
        .bind(rows.iter().map(|r|r.prior.as_str()).collect::<Vec<_>>())
        .fetch_all(&db).await?.into_iter().collect();
    rows.retain(|r| written.contains(&r.id));
    crate::metrics::written(rows.len(), rows.iter().filter(|r| r.hosted).count());
    Ok(rows)
}

#[test]
fn no_retry_for_ambiguous_commit_or_failed_fence() {
    assert!(retryable(&sqlx::Error::PoolTimedOut));
    assert!(!retryable(&sqlx::Error::RowNotFound));
    assert!(!retryable(&sqlx::Error::Io(
        std::io::ErrorKind::ConnectionReset.into()
    )));
}

#[tokio::test]
#[ignore = "requires SWORDMAN_CHECKPOINT_TEST_URL and PostgreSQL temporary tables"]
async fn gold_audit_and_wallet_fences_are_atomic() -> Result<(), sqlx::Error> {
    // No persistent objects. Restrict every connection, including replacements,
    // to its temporary schema. A lost test connection must fail closed.
    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::query("SET search_path TO pg_temp")
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&std::env::var("SWORDMAN_CHECKPOINT_TEST_URL").unwrap())
        .await?;
    sqlx::raw_sql("
        CREATE TEMP TABLE accounts(id bigint, enabled boolean);
        CREATE TEMP TABLE sessions(digest text, expires timestamptz);
        CREATE TEMP TABLE characters(id bigint, account bigint, epoch int, controller text,
            lease_until timestamptz, world_state text, gold bigint, level int, xp bigint,
            revision bigint, updated timestamptz, hosted_until timestamptz);
        CREATE TEMP TABLE economy(shard int, ledger text, revision bigint);
        CREATE TEMP TABLE economy_events(detail text NOT NULL);
        INSERT INTO accounts VALUES(1,true);
        INSERT INTO sessions VALUES('test',now()+interval '1 hour');
        INSERT INTO characters VALUES(10,1,3,'test',now()+interval '1 hour','initial',10,1,0,0,now(),NULL);
        INSERT INTO economy VALUES(1,'initial',1);
    ").execute(&db).await?;
    let mut writer = Writer::default();
    let mut frame = Update {
        actor: 10,
        epoch: 3,
        tick: 1,
        ack: 1,
        saved: Save {
            school: "Swordsman".into(),
            profile: "earned".into(),
            gold: 15,
            level: 1,
            xp: 0,
        },
        durable: "earned".into(),
        block: None,
        data: String::new(),
    };
    let mut change = Settlement::default();
    writer.flush(&db, [&frame], false, &change).await?;
    let note: String = sqlx::query_scalar("SELECT detail FROM economy_events")
        .fetch_one(&db)
        .await?;
    assert_eq!(note, "手动 角色10 金币 10 → 15 (+5)");
    frame.saved.gold = 5;
    frame.saved.profile = "spent".into();
    frame.tick += 1;
    sqlx::query("ALTER TABLE economy_events ADD CONSTRAINT reject_new CHECK(false) NOT VALID")
        .execute(&db)
        .await?;
    let failure = writer
        .flush(&db, [&frame], false, &change)
        .await
        .err()
        .unwrap();
    assert_eq!(
        failure.as_database_error().unwrap().code().as_deref(),
        Some("23514")
    );
    sqlx::query("ALTER TABLE economy_events DROP CONSTRAINT reject_new")
        .execute(&db)
        .await?;
    change.ledger = Some("spent".into());
    // Missing wallet, then stale ledger version. Both must undo the UPDATE.
    for required in [vec![10, 11], vec![10]] {
        change.required = required;
        assert!(matches!(
            writer.flush(&db, [&frame], false, &change).await,
            Err(sqlx::Error::RowNotFound)
        ));
    }
    let row: (String, i64, i64, String, i64) = sqlx::query_as(
        "SELECT world_state,gold,c.revision,ledger,(SELECT count(*) FROM economy_events)
         FROM characters c CROSS JOIN economy",
    )
    .fetch_one(&db)
    .await?;
    assert_eq!(row, ("earned".into(), 15, 1, "initial".into(), 1));
    assert_eq!(writer.last[&10].saved.gold, 15);
    Ok(())
}
