//! One database writer per district. Commit the bag, escrow and audit entries
//! together before sending acknowledgements. A failed CAS discards the worker.
use protocol::world::{Save, Settlement, Update};
use std::collections::{BTreeMap, BTreeSet};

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

#[derive(Default)]
pub struct Writer {
    pub revision: i64,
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
        let batch = frames
            .into_iter()
            .filter(|f| {
                change.required.contains(&f.actor)
                    || self.hosted.contains(&f.actor) != hosted.contains(&f.actor)
                    || (change.ledger.is_some() && hosted.contains(&f.actor))
                    || self
                        .last
                        .get(&f.actor)
                        .is_none_or(|last| last.due(f, force || hosted.contains(&f.actor)))
            })
            .collect::<Vec<_>>();
        if batch.is_empty()
            && change.ledger.is_none()
            && change.journal.is_empty()
            && change.required.is_empty()
        {
            return Ok(Vec::new());
        }
        // Non-economic checkpoints need only one atomic statement. Lock in
        // renewal order, keep the session fence and never rewrite balances.
        if !batch.is_empty()
            && change.ledger.is_none()
            && change.journal.is_empty()
            && change.required.is_empty()
            && self.hosted == hosted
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
                .fetch_all(db).await?.into_iter().collect();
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
        let mut tx = db.begin().await?;
        let mut committed = BTreeSet::new();
        if !batch.is_empty() {
            let rows:Vec<(i64,i64,i64,bool)>=sqlx::query_as(
        "WITH before AS MATERIALIZED (SELECT id,gold FROM characters WHERE id=ANY($1) ORDER BY id FOR UPDATE)
        UPDATE characters c SET world_state=b.profile,level=b.lvl,xp=b.xp,gold=b.gold,
        revision=c.revision+1,updated=now(), hosted_until=CASE WHEN b.host THEN now()+interval '5 seconds' END
        FROM unnest($1::bigint[],$2::int[],$3::text[],$4::int[],$5::bigint[],$6::bigint[],$7::bool[])
        AS b(actor,epoch,profile,lvl,xp,gold,host), accounts a,before old
        WHERE c.id=b.actor AND c.id=old.id AND c.epoch=b.epoch AND c.account=a.id AND a.enabled
        AND (b.host OR c.hosted_until>now() OR (c.lease_until>now() AND EXISTS
        (SELECT 1 FROM sessions s WHERE c.controller=s.digest AND s.expires>now())))
        RETURNING c.id,old.gold,c.gold,b.host")
        .bind(batch.iter().map(|p|p.actor as i64).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.epoch as i32).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.profile.as_str()).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.level).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.xp).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|p.saved.gold).collect::<Vec<_>>())
        .bind(batch.iter().map(|p|hosted.contains(&p.actor)).collect::<Vec<_>>())
        .fetch_all(&mut *tx).await?;
            let mut notes = change.journal.clone();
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
            insert(&mut tx, &notes).await?;
        } else {
            insert(&mut tx, &change.journal).await?
        }
        if change.required.iter().any(|id| !committed.contains(id)) {
            return Err(sqlx::Error::RowNotFound);
        }
        if let Some(book) = &change.ledger {
            self.revision=sqlx::query_scalar("UPDATE economy SET ledger=$1,revision=revision+1 WHERE shard=1 AND revision=$2 RETURNING revision").bind(book).bind(self.revision).fetch_one(&mut *tx).await?;
        }
        tx.commit().await?;
        crate::metrics::written(committed.len(), committed.intersection(&hosted).count());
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
        self.hosted = hosted;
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
fn only_motion_is_deferred_and_takeover_checks_the_committed_save() {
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
