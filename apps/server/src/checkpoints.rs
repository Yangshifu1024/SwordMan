//! One database writer per district. Commit the bag, escrow and audit entries
//! together before sending acknowledgements. A failed CAS discards the worker.
use protocol::world::{Save, Settlement, Update};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct Writer {
    pub revision: i64,
    last: BTreeMap<u64, (u32, Save)>,
    hosted: BTreeSet<u64>,
}
impl Writer {
    pub async fn flush(
        &mut self,
        db: &sqlx::PgPool,
        frames: &[Update],
        change: &Settlement,
    ) -> Result<Vec<protocol::world::Command>, sqlx::Error> {
        let hosted: BTreeSet<_> = change.hosted.iter().copied().collect();
        let batch = frames
            .iter()
            .filter(|f| {
                change.required.contains(&f.actor)
                    || self.hosted.contains(&f.actor) != hosted.contains(&f.actor)
                    || (change.ledger.is_some() && hosted.contains(&f.actor))
                    || self
                        .last
                        .get(&f.actor)
                        .is_none_or(|(epoch, s)| *epoch != f.epoch || *s != f.saved)
            })
            .collect::<Vec<_>>();
        if batch.is_empty() && change.ledger.is_none() {
            return Ok(Vec::new());
        }
        let mut tx = db.begin().await?;
        let mut committed = BTreeSet::new();
        if !batch.is_empty() {
            let rows:Vec<(i64,i64,i64,bool)>=sqlx::query_as(
        "WITH before AS MATERIALIZED (SELECT id,gold FROM characters WHERE id=ANY($1))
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
        let mut revoke = Vec::new();
        for f in batch {
            if committed.contains(&f.actor) {
                self.last.insert(f.actor, (f.epoch, f.saved.clone()));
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
