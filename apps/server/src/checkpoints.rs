//! Coalesce simultaneous writes without publishing uncommitted rewards.
//! Each lease has at most one pending checkpoint. The bounded queue also
//! prevents a stalled database from accumulating old movement snapshots.
use protocol::{ErrorCode, world::Save};
use sqlx::PgPool;
use std::{sync::OnceLock, time::Duration};
use tokio::sync::{mpsc, oneshot};

type Result = std::result::Result<(), ErrorCode>;
struct Pending {
    actor: i64,
    epoch: i32,
    save: Save,
    result: oneshot::Sender<Result>,
}
#[derive(Default)]
pub(crate) struct Checkpoints(OnceLock<mpsc::Sender<Pending>>);
impl Checkpoints {
    pub async fn write(&self, pool: &PgPool, actor: i64, epoch: i32, save: &Save) -> Result {
        let tx = self.0.get_or_init(|| {
            let (tx, rx) = mpsc::channel(128);
            tokio::spawn(flush(pool.clone(), rx));
            tx
        });
        let (result, wait) = oneshot::channel();
        tx.send(Pending {
            actor,
            epoch,
            save: save.clone(),
            result,
        })
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
        wait.await.map_err(|_| ErrorCode::Unavailable)?
    }
}
async fn flush(db: PgPool, mut rx: mpsc::Receiver<Pending>) {
    let mut batch = Vec::with_capacity(128);
    while let Some(first) = rx.recv().await {
        batch.push(first);
        tokio::time::sleep(Duration::from_millis(1)).await;
        while batch.len() < 128 {
            let Ok(next) = rx.try_recv() else { break };
            batch.push(next);
        }
        // During a takeover both epochs may be present. The epoch predicate
        // keeps the old row out, and RETURNING distinguishes the two waiters.
        let rows = sqlx::query_as::<_, (i64, i32)>(
            "UPDATE characters c SET world_state=b.profile,level=b.lvl,xp=b.xp,gold=b.gold,
 revision=c.revision+1,updated=now(),lease_until=now()+interval '5 seconds'
 FROM unnest($1::bigint[],$2::int[],$3::text[],$4::int[],$5::bigint[],$6::bigint[])
 AS b(actor,epoch,profile,lvl,xp,gold), sessions s JOIN accounts a ON s.account=a.id
 WHERE c.id=b.actor AND c.epoch=b.epoch AND c.controller=s.digest AND c.lease_until>now()
 AND s.expires>now() AND a.enabled RETURNING c.id,c.epoch",
        )
        .bind(batch.iter().map(|p| p.actor).collect::<Vec<_>>())
        .bind(batch.iter().map(|p| p.epoch).collect::<Vec<_>>())
        .bind(
            batch
                .iter()
                .map(|p| p.save.profile.as_str())
                .collect::<Vec<_>>(),
        )
        .bind(batch.iter().map(|p| p.save.level).collect::<Vec<_>>())
        .bind(batch.iter().map(|p| p.save.xp).collect::<Vec<_>>())
        .bind(batch.iter().map(|p| p.save.gold).collect::<Vec<_>>())
        .fetch_all(&db)
        .await;
        for p in batch.drain(..) {
            let status = match &rows {
                Ok(updated) if updated.contains(&(p.actor, p.epoch)) => Ok(()),
                Ok(_) => Err(ErrorCode::Expired),
                Err(_) => Err(ErrorCode::Unavailable),
            };
            let _ = p.result.send(status);
        }
    }
}
