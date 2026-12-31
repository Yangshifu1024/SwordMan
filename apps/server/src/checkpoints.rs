//! One database writer per district. Commit the bag, escrow and audit entries
//! together before sending acknowledgements. A failed CAS discards the worker.
//! Round trips run off the simulation thread, one ordered job at a time.
use crate::{ack_trace::Store, metrics::elapsed};
use protocol::world::{Save, Settlement, Update};
use sqlx::{Connection, MySql, MySqlPool, QueryBuilder};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

struct Checkpoint {
    epoch: u32,
    saved: Save,
    durable: Arc<str>,
    tick: u64,
}

impl Checkpoint {
    fn same_gameplay(&self, frame: &Update) -> bool {
        self.epoch == frame.epoch
            && !self.durable.is_empty()
            && (Arc::ptr_eq(&self.durable, &frame.durable) || self.durable == frame.durable)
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
    edits: Vec<crate::operations::LiveEdit>,
    batch: Vec<Arc<Update>>,
    /// Movement-only rows: one statement, no wallet or hosting changes.
    simple: bool,
    /// Ledger, journal or required wallets: one explicit transaction.
    guarded: bool,
    ledger: Option<String>,
    journal: Vec<String>,
    required: BTreeSet<(u64, u32)>,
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
    /// 仅缩小发布等待范围。必写钱包、流水和账本仍共用原事务及版本校验。
    /// 无法确认影响范围时返回 None，让全区等到提交完成。
    fn ledger_barrier(
        change: &Settlement,
        previous: &BTreeSet<u64>,
        hosted: &BTreeSet<u64>,
    ) -> Option<BTreeSet<u64>> {
        let mut held = BTreeSet::new();
        if !change.journal.is_empty() || !change.required.is_empty() {
            if change.ledger.is_none()
                || change.journal.is_empty()
                || change.market_wait.is_empty()
                || !change
                    .required
                    .iter()
                    .all(|(id, _)| change.market_wait.contains(id))
            {
                return None;
            }
            held.extend(&change.market_wait);
        }
        if let Some(scope) = &change.meter_wait {
            if change.ledger.is_none()
                || scope.is_empty()
                || !previous.is_subset(scope)
                || !hosted.is_subset(scope)
            {
                return None;
            }
            held.extend(scope);
        } else if previous != hosted {
            return None;
        }
        if change.ledger.is_some() {
            if held.is_empty() {
                return None;
            }
            // 纯交易随批刷新托管租约时，未变的托管状态无需等待别人的交易。
            // 启停和续扣由 meter_wait 保护，个人进度由 needs_commit 保护。
            held.extend(&change.market_readers);
        }
        Some(held)
    }

    fn needs_commit(&self, frame: &Update) -> bool {
        self.last
            .get(&frame.actor)
            .is_none_or(|last| !last.same_gameplay(frame) && last.due(frame, false))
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
        // 仅在写入器空闲、整步只有可合并状态时调用。大量角色同步进场后可能
        // 在同一步到期，提前一个常规快照间隔写一部分。小批次不增加额外事务。
        let mut due = Vec::new();
        let mut soon = Vec::new();
        for f in frames {
            let last = &self.last[&f.actor];
            if last.due(f, false) {
                due.push(f);
            } else if f.tick.saturating_sub(last.tick) >= u64::from(game_core::TICK_HZ) - 3
                && last.saved != f.saved
            {
                soon.push(f);
            }
        }
        if soon.len() >= 48 {
            // 已到期的行全部保留，不能因均分而推迟。失败时仍以最后一次成功提交为准。
            let advance = soon.len().saturating_sub(due.len()) / 2;
            due.extend(soon.into_iter().take(advance));
        }
        due.into_iter()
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
        required: BTreeSet<(u64, u32)>,
        hosted: BTreeSet<u64>,
        directory: Option<String>,
    ) -> Option<Plan> {
        let batch = frames
            .into_iter()
            .filter(|f| {
                required.contains(&(f.actor, f.epoch))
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
            edits: Vec::new(),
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
                    last.durable = Arc::clone(&f.durable);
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
                        durable: Arc::clone(&f.durable),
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

async fn execute(db: &MySqlPool, plan: &Plan, trace: &mut Store) -> Result<Done, sqlx::Error> {
    let start = Instant::now();
    let mut attempt = 0u32;
    let (committed, revision) = loop {
        match commit(db, plan, trace).await {
            Err(e) if retryable(&e) && start.elapsed() < RETRY_FOR => {
                trace.mark("retry");
                if attempt < 3 || attempt.is_power_of_two() {
                    eprintln!("checkpoint retry {}: {e}", attempt + 1);
                }
                let backoff = 5u64 << attempt.min(8);
                tokio::time::sleep(std::time::Duration::from_millis(backoff.min(1000))).await;
                attempt += 1;
                trace.mark("backoff");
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
                Err(sqlx::Error::PoolTimedOut) if start.elapsed() < RETRY_FOR => {
                    trace.mark("retry")
                }
                Ok(res) if res.rows_affected() == 1 => break revision + 1,
                Ok(_) => return Err(sqlx::Error::RowNotFound),
                Err(e) => return Err(e),
            }
        }),
        None => None,
    };
    if directory.is_some() {
        trace.mark("directory");
    }
    Ok(Done {
        committed,
        revision,
        directory,
    })
}

// 仅用于账户资产、经验、等级和托管状态均不变的普通存档。每行的代次、租约和
// 会话在 UPDATE 本身校验，InnoDB 自动提交成功后才通知模拟线程。经济结算仍走显式事务。
async fn commit_profiles(
    conn: &mut sqlx::MySqlConnection,
    batch: &[Arc<Update>],
    trace: &mut Store,
) -> Result<BTreeSet<u64>, sqlx::Error> {
    let by_id: BTreeMap<i64, &Update> =
        batch.iter().map(|f| (f.actor as i64, f.as_ref())).collect();
    let mut update = QueryBuilder::<MySql>::new(
        "UPDATE characters c
         JOIN accounts a ON a.id=c.account AND a.enabled=1
         JOIN sessions s ON s.digest=c.controller AND s.account=c.account
         SET c.world_state = CASE c.id",
    );
    for (&id, f) in &by_id {
        update
            .push(" WHEN ")
            .push_bind(id)
            .push(" THEN ")
            .push_bind(f.saved.profile.as_str());
    }
    update.push(
        " END, c.revision=c.revision+1, c.updated=UTC_TIMESTAMP(6)
        WHERE c.hosted_until IS NULL AND c.lease_until>UTC_TIMESTAMP(6)
        AND s.expires>UTC_TIMESTAMP(6) AND (c.id,c.epoch) IN ",
    );
    update.push_tuples(by_id.iter(), |mut pair, (&id, f)| {
        pair.push_bind(id).push_bind(f.epoch as i32);
    });
    trace.mark("build_update");
    let count = update.build().execute(&mut *conn).await?.rows_affected();
    trace.mark("commit");
    if count == by_id.len() as u64 {
        return Ok(by_id.keys().map(|&id| id as u64).collect());
    }
    if count == 0 {
        return Ok(BTreeSet::new());
    }
    // MySQL 不返回更新的行号。部分连接失效时，只推进同代次且存档逐字节一致的
    // 在用角色。核对期间被接管的角色留给新连接重载，不能重放已经提交的 UPDATE。
    let mut check = QueryBuilder::<MySql>::new(
        "SELECT c.id, c.epoch, c.world_state FROM characters c
         JOIN accounts a ON a.id=c.account AND a.enabled=1
         JOIN sessions s ON s.digest=c.controller AND s.account=c.account
         WHERE c.hosted_until IS NULL AND c.lease_until>UTC_TIMESTAMP(6)
         AND s.expires>UTC_TIMESTAMP(6) AND c.id IN (",
    );
    let mut ids = check.separated(", ");
    for id in by_id.keys() {
        ids.push_bind(*id);
    }
    check.push(")");
    let active: Vec<(i64, i32, Option<String>)> = check
        .build_query_as()
        .fetch_all(conn)
        .await
        .map_err(|err| sqlx::Error::Protocol(format!("存档提交后核对失败 {err}")))?;
    trace.mark("verify");
    Ok(active
        .into_iter()
        .filter_map(|(id, epoch, profile)| {
            let f = by_id.get(&id)?;
            (epoch == f.epoch as i32 && profile.as_deref() == Some(f.saved.profile.as_str()))
                .then_some(f.actor)
        })
        .collect())
}

async fn commit(
    db: &MySqlPool,
    plan: &Plan,
    trace: &mut Store,
) -> Result<(BTreeSet<u64>, i64), sqlx::Error> {
    let batch = &plan.batch;
    if batch.is_empty() && !plan.guarded {
        return Ok((BTreeSet::new(), plan.revision));
    }
    let start = Instant::now();
    let mut conn = db.acquire().await?;
    trace.mark("acquire");
    elapsed("存档连接获取", start);
    let start = Instant::now();
    if plan.simple {
        let written = commit_profiles(&mut conn, batch, trace).await?;
        elapsed("单语句存档含锁与提交", start);
        return Ok((written, plan.revision));
    }
    let mut tx = conn.begin().await?;
    trace.mark("begin");
    if plan.guarded {
        elapsed("结算开启事务", start);
    }
    // 同一角色可在等待前一笔慢提交时被接管。只认实际通过 SQL 租约校验的原代次。
    let mut missing = plan.required.clone();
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
        trace.mark("build_select");
        let active: Vec<(i64, i32, i64)> = select.build_query_as().fetch_all(&mut *tx).await?;
        trace.mark("select");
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
            trace.mark("build_update");
            update.build().execute(&mut *tx).await?;
            trace.mark("update");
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
            trace.mark("audit");
            for (f, _, _) in matched {
                missing.remove(&(f.actor, f.epoch));
                committed.insert(f.actor);
            }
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
        if !missing.is_empty() {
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
            trace.mark("ledger");
            revision = plan.revision + 1;
        }
        for edit in &plan.edits {
            edit.record(&mut tx).await?;
        }
        insert(&mut tx, &plan.journal).await?;
        trace.mark("journal");
        elapsed("结算账本与流水", start);
    }
    let commit_start = Instant::now();
    tx.commit().await?;
    trace.mark("commit");
    if plan.guarded {
        elapsed("结算提交", commit_start);
    }
    Ok((committed, revision))
}

/// Writes merged across steps while an earlier job is in flight. The latest
/// frame per actor carries the cumulative state; journals concatenate in
/// order and the newest ledger, roster and hosted set win.
struct Staged<D> {
    edits: Vec<crate::operations::LiveEdit>,
    frames: BTreeMap<u64, Arc<Update>>,
    force: BTreeSet<u64>,
    ledger: Option<String>,
    journal: Vec<String>,
    required: BTreeSet<(u64, u32)>,
    hosted: Option<BTreeSet<u64>>,
    directory: Option<String>,
    /// 目录、账本和读取依赖，跨步合并时只增不减。
    dirty: BTreeSet<u64>,
    /// 排队时按旧基线判断的个人存档变更，启动前按最新提交结果重新核实。
    gameplay: BTreeSet<u64>,
    /// Every frame waits (economy, hosting or roster barrier).
    global: bool,
    departures: Vec<(u64, u32, D)>,
}
impl<D> Default for Staged<D> {
    fn default() -> Self {
        Self {
            edits: Vec::new(),
            frames: BTreeMap::new(),
            force: BTreeSet::new(),
            ledger: None,
            journal: Vec::new(),
            required: BTreeSet::new(),
            gameplay: BTreeSet::new(),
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
    /// 在途账本的目标托管集合。只用于判断本步依赖，绝不提前更新 Writer。
    ledger_hosted: Option<BTreeSet<u64>>,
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
    pub fn stage_edit(&mut self, task: crate::operations::LiveEdit) {
        self.staged.required.insert((task.actor, task.epoch));
        self.staged.dirty.insert(task.actor);
        self.staged.journal.push(format!(
            "管理调整 #{} 金币 {:+}",
            task.actor, task.edit.gold
        ));
        self.staged.edits.push(task);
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
        // 交易行可以在挂单提交前被其他玩家刷新。即便本步没有生成该玩家的帧，
        // 也要记住这次读取，直至所有被读到的账本写入提交。
        if !change.market_readers.is_empty() {
            if let Some(job) = &mut self.inflight
                && job.ledger_hosted.is_some()
            {
                job.dirty.extend(&change.market_readers);
            }
            if self.staged.ledger.is_some() {
                self.staged.dirty.extend(&change.market_readers);
            }
        }
        let hosted: BTreeSet<u64> = change.hosted.iter().copied().collect();
        let economic =
            change.ledger.is_some() || !change.journal.is_empty() || !change.required.is_empty();
        let hot = self.staged.is_empty()
            && !economic
            && directory.is_none()
            && self.writer.hot(frames.iter().map(AsRef::as_ref), &hosted);
        if !hot {
            if directory.is_some() {
                match &change.directory_wait {
                    Some(affected) => self.staged.dirty.extend(affected),
                    None => self.staged.global = true,
                }
            }
            // 存档串行，跨步比较要从最近一次已排队的目标状态开始。
            let previous = self
                .staged
                .hosted
                .as_ref()
                .or_else(|| self.inflight.as_ref()?.ledger_hosted.as_ref())
                .unwrap_or(&self.writer.hosted);
            match Writer::ledger_barrier(change, previous, &hosted) {
                Some(held) => self.staged.dirty.extend(held),
                None => self.staged.global = true,
            }
            let staged = &mut self.staged;
            if self.inflight.is_some() {
                staged.gameplay.extend(
                    frames
                        .iter()
                        .filter(|f| self.writer.needs_commit(f))
                        .map(|f| f.actor),
                );
            }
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
                    let started = Instant::now();
                    self.runtime.spawn(async move {
                        let mut trace = Store::start();
                        let count = rows.len();
                        let result = write_hot(db, rows, &mut trace).await;
                        trace.finish(started, "hot", count, result.is_ok());
                        let _ = tx.send(Finished::Hot(result));
                    });
                    self.inflight = Some(Inflight {
                        ledger_hosted: None,
                        frames: Vec::new(),
                        dirty: BTreeSet::new(),
                        global: false,
                        departures: Vec::new(),
                        started,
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
                        && !self.staged.gameplay.contains(&f.actor)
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
            staged.required,
            hosted,
            staged.directory,
        );
        // 前一笔已提交的变更不能让同一批玩家再等一次。反过来，如果最新帧
        // 撤销了前一笔的变更，必须等这次写回，不能沿用排队时的旧判断。
        let mut dirty = staged.dirty;
        if let Some(plan) = &plan {
            dirty.extend(
                plan.batch
                    .iter()
                    .filter(|f| self.writer.needs_commit(f))
                    .map(|f| f.actor),
            );
        }
        let frames = if staged.global {
            staged.frames.into_values().collect()
        } else {
            staged
                .frames
                .into_values()
                .filter(|f| dirty.contains(&f.actor))
                .collect()
        };
        let job = Inflight {
            ledger_hosted: plan
                .as_ref()
                .filter(|p| p.ledger.is_some())
                .map(|p| p.hosted.clone()),
            frames,
            dirty,
            global: staged.global,
            departures: staged.departures,
            started: Instant::now(),
        };
        match plan {
            None => self.complete(job, Vec::new()),
            Some(mut plan) => {
                plan.edits = staged.edits;
                let (db, tx) = (self.db.clone(), self.tx.clone());
                let started = job.started;
                self.runtime.spawn(async move {
                    let mut trace = Store::start();
                    let result = execute(&db, &plan, &mut trace).await;
                    for edit in plan.edits.drain(..) {
                        let response = if result.is_ok() {
                            Ok(edit.outcome)
                        } else {
                            Err(crate::auth::bad("存档结果待核查，请按操作编号查询"))
                        };
                        let _ = edit.reply.send(response);
                    }
                    let kind = if plan.guarded {
                        "guarded"
                    } else if plan.simple {
                        "simple"
                    } else if plan.batch.is_empty() {
                        "directory"
                    } else {
                        "full"
                    };
                    trace.finish(started, kind, plan.batch.len(), result.is_ok());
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
        if crate::ack_trace::enabled() {
            if !job.dirty.is_empty() && !job.global {
                use std::fmt::Write;
                let mut line = format!("ack_gate {}", crate::ack_trace::us(job.started));
                for actor in &job.dirty {
                    let _ = write!(line, " {actor}");
                }
                eprintln!("{line}");
            }
            eprintln!(
                "ack_store {} {} {} {}",
                crate::ack_trace::us(job.started),
                crate::ack_trace::us(Instant::now()),
                u8::from(job.global),
                job.dirty.len()
            );
        }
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

async fn write_hot(
    db: MySqlPool,
    mut rows: Vec<HotRow>,
    trace: &mut Store,
) -> Result<Vec<HotRow>, sqlx::Error> {
    if rows.is_empty() {
        return Ok(rows);
    }
    // 与 Pool::begin 一样将池连接移交事务，同时独立记录连接获取耗时。
    let conn = db.acquire().await?;
    trace.mark("acquire");
    let mut tx = sqlx::Transaction::<MySql>::begin(conn, None).await?;
    trace.mark("begin");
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
    trace.mark("build_select");
    let active: Vec<(i64, i32, Option<String>)> =
        select.build_query_as().fetch_all(&mut *tx).await?;
    trace.mark("select");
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
        trace.mark("build_update");
        update.build().execute(&mut *tx).await?;
        trace.mark("update");
    }
    tx.commit().await?;
    trace.mark("commit");
    rows.retain(|r| written.contains(&r.id));
    crate::metrics::written(rows.len(), rows.iter().filter(|r| r.hosted).count());
    Ok(rows)
}

#[cfg(test)]
mod tests;
