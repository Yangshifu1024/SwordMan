//! A ticket authorizes exactly one epoch transition. A stale socket cannot
//! renew its lease once another session has acquired the character.
use crate::auth::{self, Accounts, Result, bad, expired, from_cookie};
use axum::{Json, extract::State, http::HeaderMap};
use protocol::{
    ErrorCode,
    world::{Change, Command, Save},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{MySql, MySqlPool, QueryBuilder};

#[derive(Serialize, sqlx::FromRow)]
pub struct Character {
    id: String,
    slot: i16,
    name: String,
    level: i32,
    xp: String,
    gold: String,
    x: i32,
    z: i32,
    revision: String,
    online: bool,
    hosted: bool,
    school: String,
}

pub async fn list(
    State(state): State<Accounts>,
    headers: HeaderMap,
) -> Result<Json<Vec<Character>>> {
    let (user, _) = state.user(&headers, false).await?;
    let rows = sqlx::query_as(
        "SELECT CAST(id AS CHAR) AS id, slot, name, level, CAST(xp AS CHAR) AS xp, CAST(gold AS CHAR) AS gold,
        x, z, CAST(revision AS CHAR) AS revision,
        (controller IS NOT NULL AND lease_until > UTC_TIMESTAMP(6)) AS online,
        COALESCE(hosted_until > UTC_TIMESTAMP(6), 0) AS hosted,
        school
        FROM characters WHERE account=? AND shard=1 ORDER BY slot",
    )
    .bind(user)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Create {
    school: Option<String>,
    slot: i16,
    name: String,
}
pub async fn create(
    State(state): State<Accounts>,
    headers: HeaderMap,
    Json(form): Json<Create>,
) -> Result<Json<Value>> {
    let (user, _) = state.user(&headers, false).await?;
    let school = form.school.as_deref().unwrap_or("Swordsman");
    if !(school == "Embroiderer"
        && game_core::embroiderer_creation_enabled(
            std::env::var("SWORDMAN_EMBROIDERER").as_deref().ok(),
        )
        || school == "Umbrella"
            && game_core::umbrella_creation_enabled(
                std::env::var("SWORDMAN_UMBRELLA").as_deref().ok(),
            )
        || school == "Swordsman"
        || school == "Archer"
            && game_core::archer_creation_enabled(std::env::var("SWORDMAN_ARCHER").as_deref().ok()))
    {
        return Err(bad("该职业暂未开放"));
    }
    if !(1..=6).contains(&form.slot) {
        return Err(bad("请选择有效栏位"));
    }
    let name = game_core::validate_name(&form.name).map_err(bad)?;
    let mut tx = state.db.begin().await?;
    check_session(&mut tx, user, &headers).await?;
    let res = sqlx::query("INSERT INTO characters(account,slot,name,school) VALUES(?,?,?,?)")
        .bind(user)
        .bind(form.slot)
        .bind(name)
        .bind(school)
        .execute(&mut *tx)
        .await?;
    let id = res.last_insert_id() as i64;
    auth::audit(&mut tx, user, "创建角色", user).await?;
    tx.commit().await?;
    Ok(Json(json!({"id":id.to_string()})))
}

async fn check_session(
    tx: &mut sqlx::Transaction<'_, MySql>,
    user: i64,
    headers: &HeaderMap,
) -> Result<()> {
    let valid: Option<i64> = sqlx::query_scalar(
        "SELECT a.id FROM accounts a JOIN sessions s ON s.account=a.id
        WHERE a.id=? AND a.enabled=1 AND a.is_admin=0 AND s.digest=? AND s.expires>UTC_TIMESTAMP(6)
        FOR SHARE",
    )
    .bind(user)
    .bind(from_cookie(headers, false))
    .fetch_optional(&mut **tx)
    .await?;
    if valid.is_none() {
        return Err(expired());
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delete {
    id: String,
    revision: String,
}

pub async fn delete(
    State(state): State<Accounts>,
    headers: HeaderMap,
    Json(form): Json<Delete>,
) -> Result<Json<Value>> {
    let (user, _) = state.user(&headers, false).await?;
    let id = form.id.parse::<i64>().map_err(|_| bad("角色无效"))?;
    let expected = form
        .revision
        .parse::<i64>()
        .map_err(|_| bad("存档修订号无效"))?;
    let mut tx = state.db.begin().await?;
    check_session(&mut tx, user, &headers).await?;

    // 与入场、续租和存档互斥。仅凭栏号无法删除已重建的角色。
    let (revision, active): (i64, bool) = sqlx::query_as(
        "SELECT revision, COALESCE((controller IS NOT NULL AND lease_until > UTC_TIMESTAMP(6))
         OR hosted_until > UTC_TIMESTAMP(6), 0)
         FROM characters WHERE account=? AND id=? AND shard=1 FOR UPDATE",
    )
    .bind(user)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| bad("未找到该角色"))?;
    if active {
        return Err(bad("在线或托管中的角色无法删除，请先下线"));
    }
    if revision != expected {
        return Err(bad("存档已变更，请重新确认角色"));
    }

    let actor = id as u64;
    let ledger: String = sqlx::query_scalar("SELECT ledger FROM economy WHERE shard=1 FOR SHARE")
        .fetch_one(&mut *tx)
        .await?;
    let book: game_core::economy::Book =
        serde_json::from_str(&ledger).map_err(|_| auth::unavailable())?;
    if book
        .lots
        .values()
        .any(|lot| lot.seller == actor || lot.bidder == Some(actor) || lot.recipient == Some(actor))
        || book
            .pending
            .get(&actor)
            .is_some_and(|parcels| !parcels.is_empty())
    {
        return Err(bad("请先完成交易并领取待收物品"));
    }
    let raw: String =
        sqlx::query_scalar("SELECT directory FROM district_community WHERE shard=1 FOR SHARE")
            .fetch_one(&mut *tx)
            .await?;
    let directory: game_core::community::Directory =
        serde_json::from_str(&raw).map_err(|_| auth::unavailable())?;
    if directory.is_leader(actor) {
        return Err(bad("请先移交会长或解散公会"));
    }

    sqlx::query("DELETE FROM entries WHERE actor=?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM characters WHERE id=? AND account=?")
        .bind(id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    auth::audit(&mut tx, user, &format!("删除角色 #{id}"), user).await?;
    tx.commit().await?;
    state.world.forget(actor);
    Ok(Json(json!({"id":form.id})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Select {
    id: String,
    confirm: Option<i32>,
}

pub async fn play(
    State(state): State<Accounts>,
    headers: HeaderMap,
    Json(form): Json<Select>,
) -> Result<Json<Value>> {
    let (user, _) = state.user(&headers, false).await?;
    let id = form.id.parse::<i64>().map_err(|_| bad("角色无效"))?;
    let (epoch, active): (i32, bool) = sqlx::query_as(
        "SELECT epoch, (controller IS NOT NULL AND lease_until>UTC_TIMESTAMP(6))
        FROM characters WHERE id=? AND account=?",
    )
    .bind(id)
    .bind(user)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| bad("未找到该角色"))?;
    let other_hosted: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM characters WHERE account=? AND id<>? AND hosted_until>UTC_TIMESTAMP(6))",
    )
    .bind(user)
    .bind(id)
    .fetch_one(&state.db)
    .await?;
    if other_hosted {
        return Err(bad("请先接管正在托管的角色"));
    }
    if active && form.confirm != Some(epoch) {
        return Ok(Json(json!({"confirm":epoch})));
    }
    let ticket = auth::secret();
    // A range DELETE locks entries_expiry before PRIMARY, the reverse of
    // ticket consumption. Discover stale keys without locks, then delete a
    // bounded batch by primary key, rechecking expiry after any lock wait.
    let mut stale: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT ticket FROM entries WHERE expires<=UTC_TIMESTAMP(6) ORDER BY expires LIMIT 32",
    )
    .fetch_all(&state.db)
    .await?;
    if !stale.is_empty() {
        stale.sort_unstable();
        let mut cleanup = QueryBuilder::<MySql>::new(
            "DELETE e FROM entries AS e FORCE INDEX (PRIMARY) WHERE e.ticket IN (",
        );
        let mut keys = cleanup.separated(",");
        for key in stale {
            keys.push_bind(key);
        }
        cleanup.push(") AND e.expires<=UTC_TIMESTAMP(6)");
        cleanup.build().execute(&state.db).await?;
    }
    sqlx::query(
        "INSERT INTO entries(ticket,session,actor,expected_epoch,expires)
        VALUES(?,?,?,?,DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 30 SECOND))",
    )
    .bind(auth::digest(&ticket))
    .bind(from_cookie(&headers, false))
    .bind(id)
    .bind(epoch)
    .execute(&state.db)
    .await?;
    Ok(Json(json!({"ticket":ticket})))
}

pub struct Lease {
    db: MySqlPool,
    pub actor: i64,
    pub account: i64,
    pub epoch: i32,
    name: String,
    saved: Save,
}
impl Lease {
    pub async fn acquire(
        db: &MySqlPool,
        ticket: &str,
        token: Option<Vec<u8>>,
    ) -> std::result::Result<Self, ErrorCode> {
        let token = token.ok_or(ErrorCode::Expired)?;
        let ticket_hash = auth::digest(ticket);
        let mut tx = db.begin().await.map_err(|_| ErrorCode::Unavailable)?;
        // 1. Look up and lock only a ticket bound to this exact session (do not consume another session's ticket).
        let entry: Option<(i64, i32, i64)> = sqlx::query_as(
            "SELECT e.actor, e.expected_epoch, c.account
            FROM entries e JOIN characters c ON c.id=e.actor
            WHERE e.ticket=? AND e.session=? AND e.expires>UTC_TIMESTAMP(6)
            FOR UPDATE OF e",
        )
        .bind(&ticket_hash)
        .bind(&token)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
        let Some((actor, expected_epoch, account)) = entry else {
            return Err(ErrorCode::Expired);
        };
        // 2. Consume the matched ticket even if a subsequent admission check rejects entry.
        sqlx::query("DELETE FROM entries WHERE ticket=?")
            .bind(&ticket_hash)
            .execute(&mut *tx)
            .await
            .map_err(|_| ErrorCode::Unavailable)?;
        // 3. Validate the session and account state.
        let active_session: Option<i64> = sqlx::query_scalar(
            "SELECT a.id FROM sessions s JOIN accounts a ON s.account=a.id
            WHERE s.digest=? AND s.account=? AND s.expires>UTC_TIMESTAMP(6) AND a.enabled=1 AND a.is_admin=0
            FOR SHARE",
        )
        .bind(&token)
        .bind(account)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
        if active_session.is_none() {
            let _ = tx.commit().await;
            return Err(ErrorCode::Expired);
        }
        // 4. Lock the account's characters in ascending id order (matches renewals & checkpoints).
        #[allow(clippy::type_complexity)]
        let roles: Vec<(i64, i32, String, String, i32, i64, i64, String, bool)> = sqlx::query_as(
            "SELECT id, epoch, name, COALESCE(world_state,''), level, xp, gold, school,
            COALESCE(hosted_until>UTC_TIMESTAMP(6), 0)
            FROM characters WHERE account=? ORDER BY id FOR UPDATE",
        )
        .bind(account)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
        let other_hosted = roles.iter().any(|r| r.0 != actor && r.8);
        let target = roles.into_iter().find(|r| r.0 == actor);
        let Some((_, epoch, name, profile, level, xp, gold, school, _)) = target else {
            let _ = tx.commit().await;
            return Err(ErrorCode::Expired);
        };
        if other_hosted || epoch != expected_epoch {
            let _ = tx.commit().await;
            return Err(ErrorCode::Expired);
        }
        // 5. Advance epoch and grant the 20 s controller lease.
        let updated = sqlx::query(
            "UPDATE characters
            SET epoch=epoch+1, controller=?, hosted_until=NULL,
                lease_until=DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 20 SECOND)
            WHERE id=? AND epoch=?",
        )
        .bind(&token)
        .bind(actor)
        .bind(expected_epoch)
        .execute(&mut *tx)
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
        if updated.rows_affected() != 1 {
            return Err(ErrorCode::Expired);
        }
        tx.commit().await.map_err(|_| ErrorCode::Unavailable)?;
        Ok(Self {
            db: db.clone(),
            actor,
            account,
            epoch: expected_epoch + 1,
            name,
            saved: Save {
                school,
                profile,
                level,
                xp,
                gold,
            },
        })
    }
    pub fn entry(&self) -> Command {
        Command {
            actor: self.actor as u64,
            epoch: self.epoch as u32,
            change: Change::Join {
                name: self.name.clone(),
                saved: self.saved.clone(),
            },
        }
    }
    pub fn welcome(&self) -> protocol::Reply {
        protocol::Reply::Welcome {
            version: protocol::VERSION,
            actor: self.actor.to_string(),
            epoch: self.epoch as u32,
        }
    }
    pub async fn release(self) {
        let _ = sqlx::query(
            "UPDATE characters SET controller=NULL,lease_until=NULL,hosted_until=NULL WHERE id=? AND epoch=?",
        )
        .bind(self.actor)
        .bind(self.epoch)
        .execute(&self.db)
        .await;
    }
}

/// Renewal cadence. The lease (20 s) outlives three missed renewals, so a
/// slow round trip never expires a healthy connection, while a crashed
/// process frees the character within one lease period.
pub const RENEW_EVERY: std::time::Duration = std::time::Duration::from_secs(5);

type Renew = (
    i64,
    i32,
    tokio::sync::oneshot::Sender<std::result::Result<(), ErrorCode>>,
);

/// One bounded request per connected socket. Batch simultaneous heartbeats,
/// verifying each controller independently, without revising game progress.
pub struct Renewals(tokio::sync::mpsc::Sender<Renew>);
impl Renewals {
    pub fn new(db: MySqlPool) -> Self {
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Renew>(2048);
        tokio::spawn(async move {
            let mut group = Vec::new();
            while let Some(first) = rx.recv().await {
                group.push(first);
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                while group.len() < 2048
                    && let Ok(next) = rx.try_recv()
                {
                    group.push(next);
                }
                let rows = renew_batch(&db, &group).await;
                for (id, epoch, reply) in group.drain(..) {
                    let _ = reply.send(match &rows {
                        Ok(set) if set.contains(&(id, epoch)) => Ok(()),
                        Ok(_) => Err(ErrorCode::Expired),
                        Err(_) => Err(ErrorCode::Unavailable),
                    });
                }
            }
        });
        Self(tx)
    }
    pub async fn renew(&self, lease: &Lease) -> std::result::Result<(), ErrorCode> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.0
            .try_send((lease.actor, lease.epoch, tx))
            .map_err(|_| ErrorCode::Unavailable)?;
        tokio::time::timeout(std::time::Duration::from_secs(4), rx)
            .await
            .map_err(|_| ErrorCode::Unavailable)?
            .map_err(|_| ErrorCode::Unavailable)?
    }
}

async fn renew_batch(
    db: &MySqlPool,
    group: &[Renew],
) -> std::result::Result<std::collections::BTreeSet<(i64, i32)>, sqlx::Error> {
    let mut ids: Vec<i64> = group.iter().map(|r| r.0).collect();
    ids.sort_unstable();
    ids.dedup();
    let requested: std::collections::BTreeSet<(i64, i32)> =
        group.iter().map(|r| (r.0, r.1)).collect();
    let mut tx = db.begin().await?;
    // Lock in the same ascending id order as the checkpoint writer.
    let mut select = QueryBuilder::<MySql>::new(
        "SELECT c.id, c.epoch,
        CASE WHEN s.expires < DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 6 HOUR) THEN s.digest END
        FROM characters c
        JOIN sessions s ON c.controller=s.digest
        JOIN accounts a ON a.id=s.account
        WHERE c.id IN (",
    );
    {
        let mut sep = select.separated(", ");
        for id in &ids {
            sep.push_bind(*id);
        }
    }
    select.push(
        ") AND c.lease_until>UTC_TIMESTAMP(6) AND s.expires>UTC_TIMESTAMP(6) AND a.enabled=1
        ORDER BY c.id FOR UPDATE OF c",
    );
    let active: Vec<(i64, i32, Option<Vec<u8>>)> =
        select.build_query_as().fetch_all(&mut *tx).await?;
    let mut matched = std::collections::BTreeSet::new();
    let mut refresh_sessions = Vec::new();
    for (id, epoch, expiring_session) in active {
        if requested.contains(&(id, epoch)) {
            matched.insert((id, epoch));
            if let Some(digest) = expiring_session {
                refresh_sessions.push(digest);
            }
        }
    }
    if !matched.is_empty() {
        let mut update = QueryBuilder::<MySql>::new(
            "UPDATE characters SET lease_until=DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 20 SECOND) WHERE id IN (",
        );
        {
            let mut sep = update.separated(", ");
            for &(id, _) in &matched {
                sep.push_bind(id);
            }
        }
        update.push(")");
        update.build().execute(&mut *tx).await?;
    }
    tx.commit().await?;
    if !refresh_sessions.is_empty() {
        refresh_sessions.sort_unstable();
        refresh_sessions.dedup();
        let mut extend = QueryBuilder::<MySql>::new(
            "UPDATE sessions SET expires=DATE_ADD(UTC_TIMESTAMP(6), INTERVAL 12 HOUR) WHERE digest IN (",
        );
        {
            let mut sep = extend.separated(", ");
            for digest in &refresh_sessions {
                sep.push_bind(digest);
            }
        }
        extend.push(") AND expires>UTC_TIMESTAMP(6)");
        if let Err(e) = extend.build().execute(db).await {
            eprintln!("会话滑动续期失败，稍后重试 {e}");
        }
    }
    Ok(matched)
}

#[cfg(test)]
mod tests;
