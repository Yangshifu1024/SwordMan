//! One database writer per district. Commit the bag, escrow and audit entries
//! together before sending acknowledgements. A failed CAS discards the worker.
use crate::metrics::elapsed;
use protocol::world::{Save, Settlement, Update};
use sqlx::Connection;
use std::collections::{BTreeMap, BTreeSet};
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
type Pending = tokio::task::JoinHandle<Result<Vec<HotRow>, sqlx::Error>>;

fn retryable(error: &sqlx::Error) -> bool {
    // Only retry when the transaction was definitely rolled back or
    // no connection was acquired. A lost commit response is ambiguous.
    match error {
        sqlx::Error::PoolTimedOut => true,
        sqlx::Error::Database(e) => matches!(e.code().as_deref(), Some("40001" | "40P01")),
        _ => false,
    }
}

#[derive(Default)]
pub struct Writer {
    pub revision: i64,
    pending: Option<Pending>,
    last: BTreeMap<u64, Checkpoint>,
    hosted: BTreeSet<u64>,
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
    pub async fn flush<'a>(
        &mut self,
        db: &sqlx::PgPool,
        frames: impl IntoIterator<Item = &'a Update>,
        force: bool,
        change: &Settlement,
    ) -> Result<Vec<protocol::world::Command>, sqlx::Error> {
        let hosted: BTreeSet<_> = change.hosted.iter().copied().collect();
        let frames = frames.into_iter().collect::<Vec<_>>();
        // One in-flight hot batch per district. Coalesce by waiting for the
        // next snapshot instead of queueing copies while storage is busy.
        let hot = !force
            && self.hosted == hosted
            && change.ledger.is_none()
            && change.journal.is_empty()
            && change.required.is_empty()
            && frames.iter().all(|f| {
                self.last
                    .get(&f.actor)
                    .is_some_and(|last| last.same_gameplay(f))
            });
        if let Some(job) = self.pending.as_ref() {
            if hot && !job.is_finished() {
                return Ok(vec![]);
            }
            let start = Instant::now();
            let result = self.pending.take().unwrap().await;
            elapsed("等待后台存档", start);
            match result {
                Ok(Ok(rows)) => {
                    for row in rows {
                        if let Some(last) = self.last.get_mut(&(row.id as u64))
                            && last.epoch == row.epoch as u32
                        {
                            last.saved.profile = row.profile;
                            last.tick = row.tick;
                        }
                    }
                }
                Ok(Err(e)) => eprintln!("hot checkpoint failed, retaining previous baseline: {e}"),
                Err(e) => return Err(sqlx::Error::Protocol(e.to_string())),
            }
        }
        if hot {
            let rows: Vec<_> = frames
                .iter()
                .filter(|f| self.last[&f.actor].due(f, false))
                .map(|f| HotRow {
                    id: f.actor as i64,
                    epoch: f.epoch as i32,
                    tick: f.tick,
                    profile: f.saved.profile.clone(),
                    prior: self.last[&f.actor].saved.profile.clone(),
                    hosted: hosted.contains(&f.actor),
                })
                .collect();
            if !rows.is_empty() {
                self.pending = Some(tokio::spawn(write_hot(db.clone(), rows)));
            }
            return Ok(vec![]);
        }
        // Stop at an economic or disconnect barrier. Never publish an update
        // or release a lease before its dependent writes have committed.
        for attempt in 0..=2 {
            match self.commit(db, &frames, force, change, &hosted).await {
                Err(e) if attempt < 2 && retryable(&e) => {
                    eprintln!("checkpoint retry {}: {e}", attempt + 1);
                    tokio::time::sleep(std::time::Duration::from_millis(5 << attempt)).await;
                }
                result => return result,
            }
        }
        unreachable!()
    }
    async fn commit(
        &mut self,
        db: &sqlx::PgPool,
        frames: &[&Update],
        force: bool,
        change: &Settlement,
        hosted: &BTreeSet<u64>,
    ) -> Result<Vec<protocol::world::Command>, sqlx::Error> {
        let batch = frames
            .iter()
            .copied()
            .filter(|f| {
                change.required.contains(&f.actor)
                    || self.hosted.contains(&f.actor) != hosted.contains(&f.actor)
                    || (change.ledger.is_some() && hosted.contains(&f.actor))
                    || self
                        .last
                        .get(&f.actor)
                        .is_none_or(|last| last.due(f, force))
            })
            .collect::<Vec<_>>();
        if batch.is_empty()
            && change.ledger.is_none()
            && change.journal.is_empty()
            && change.required.is_empty()
        {
            return Ok(Vec::new());
        }
        let start = Instant::now();
        let mut conn = db.acquire().await?;
        elapsed("存档连接获取", start);
        let start = Instant::now();
        // Non-economic checkpoints need only one atomic statement. Lock in
        // renewal order, keep the session fence and never rewrite balances.
        if !batch.is_empty()
            && change.ledger.is_none()
            && change.journal.is_empty()
            && change.required.is_empty()
            && &self.hosted == hosted
            && batch.iter().all(|f| {
                !hosted.contains(&f.actor)
                    && self.last.get(&f.actor).is_some_and(|last| {
                        last.epoch == f.epoch
                            && last.saved.level == f.saved.level
                            && last.saved.gold == f.saved.gold
                            && last.saved.xp == f.saved.xp
                    })
            })
        {
            let written: BTreeSet<i64> = sqlx::query_scalar::<_,i64>(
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
                .fetch_all(&mut *conn).await?.into_iter().collect();
            elapsed("单语句存档含锁与提交", start);
            crate::metrics::written(written.len(), 0);
            for f in batch {
                if written.contains(&(f.actor as i64)) {
                    let last = self.last.get_mut(&f.actor).unwrap();
                    last.tick = f.tick;
                    last.saved.profile.clone_from(&f.saved.profile);
                    last.durable.clone_from(&f.durable);
                }
            }
            return Ok(Vec::new());
        }
        let mut tx = conn.begin().await?;
        elapsed("结算开启事务", start);
        let mut notes = change.journal.clone();
        let mut committed = BTreeSet::new();
        if !batch.is_empty() {
            let start = Instant::now();
            let rows:Vec<(i64,i64,i64,bool)>=sqlx::query_as(
        "WITH before AS MATERIALIZED (SELECT id,gold FROM characters WHERE id=ANY($1) ORDER BY id FOR UPDATE)
        UPDATE characters c SET world_state=b.profile,level=b.lvl,xp=b.xp,gold=b.gold,
        revision=c.revision+1,updated=now(), hosted_until=CASE WHEN b.host THEN now()+interval '5 seconds' END
        FROM unnest($1::bigint[],$2::int[],$3::text[],$4::int[],$5::bigint[],$6::bigint[],$7::bool[])
        AS b(actor,epoch,profile,lvl,xp,gold,host), accounts a,before old
        WHERE c.id=b.actor AND c.id=old.id AND c.epoch=b.epoch AND c.account=a.id AND a.enabled
        AND c.lease_until>now() AND EXISTS
        (SELECT 1 FROM sessions s WHERE c.controller=s.digest AND s.expires>now())
        RETURNING c.id,old.gold,c.gold,b.host")
        .bind(batch.iter().map(|p|p.actor as i64).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.epoch as i32).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.profile.as_str()).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.level).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.xp).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.gold).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|hosted.contains(&p.actor)).collect::<Vec<_>>())
        .fetch_all(&mut *tx).await?;
            elapsed("结算锁定与更新角色", start);
            for (id, before, after, auto) in rows {
                committed.insert(id as u64);
                if before != after {
                    let mode = if auto { "托管" } else { "手动" };
                    let flag = if before.abs_diff(after) >= 100000 {
                        "大额"
                    } else {
                        ""
                    };
                    notes.push(format!(
                        "{flag}{mode} 角色{id} 金币 {before} → {after} ({:+})",
                        after - before
                    ))
                }
            }
        }
        if change.required.iter().any(|id| !committed.contains(id)) {
            return Err(sqlx::Error::RowNotFound);
        }
        let start = Instant::now();
        // A single round trip for escrow and audit. A failed revision fence
        // returns no row, causing the entire wallet transaction to roll back.
        let revision = if let Some(book) = &change.ledger {
            sqlx::query_scalar::<_, i64>(
                "WITH updated AS (
                    UPDATE economy SET ledger=$1,revision=revision+1
                    WHERE shard=1 AND revision=$2 RETURNING revision
                 ), audit AS (
                    INSERT INTO economy_events(detail) SELECT unnest($3::text[]) FROM updated
                 ) SELECT revision FROM updated",
            )
            .bind(book)
            .bind(self.revision)
            .bind(&notes)
            .fetch_one(&mut *tx)
            .await?
        } else {
            insert(&mut tx, &notes).await?;
            self.revision
        };
        elapsed("结算账本与流水", start);
        let start = Instant::now();
        tx.commit().await?;
        self.revision = revision;
        elapsed("结算提交", start);
        crate::metrics::written(committed.len(), committed.intersection(hosted).count());
        let mut revoke = Vec::new();
        for f in batch {
            if committed.contains(&f.actor) {
                self.last.insert(
                    f.actor,
                    Checkpoint {
                        epoch: f.epoch,
                        saved: f.saved.clone(),
                        durable: f.durable.clone(),
                        tick: f.tick,
                    },
                );
            } else if hosted.contains(&f.actor) {
                revoke.push(protocol::world::Command {
                    actor: f.actor,
                    epoch: f.epoch,
                    change: protocol::world::Change::Revoke,
                });
            }
        }
        self.hosted.clone_from(hosted);
        Ok(revoke)
    }
    pub fn forget(&mut self, id: u64) {
        self.last.remove(&id);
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
