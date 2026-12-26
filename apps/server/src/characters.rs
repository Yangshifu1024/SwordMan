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
use sqlx::PgPool;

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
        "SELECT id::text,slot,name,level,xp::text,gold::text,x,z,revision::text,
        controller IS NOT NULL AND lease_until>now() AS online,COALESCE(hosted_until>now(),false) hosted,school
        FROM characters WHERE account=$1 AND shard=1 ORDER BY slot",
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
    if !(school == "Umbrella"
        && game_core::umbrella_creation_enabled(std::env::var("SWORDMAN_UMBRELLA").as_deref().ok())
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
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO characters(account,slot,name,school)
        SELECT a.id,$2,$3,$5 FROM accounts a JOIN sessions s ON s.account=a.id
        WHERE a.id=$1 AND a.enabled AND s.digest=$4 AND s.expires>now()
        FOR SHARE OF a,s RETURNING id",
    )
    .bind(user)
    .bind(form.slot)
    .bind(name)
    .bind(from_cookie(&headers, false))
    .bind(school)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(expired)?;
    auth::audit(&mut tx, user, "创建角色", user).await?;
    tx.commit().await?;
    Ok(Json(json!({"id":id.to_string()})))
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
        "SELECT epoch, controller IS NOT NULL AND lease_until>now()
        FROM characters WHERE id=$1 AND account=$2",
    )
    .bind(id)
    .bind(user)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| bad("未找到该角色"))?;
    if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM characters WHERE account=$1 AND id<>$2 AND hosted_until>now())")
        .bind(user).bind(id).fetch_one(&state.db).await? {
        return Err(bad("请先接管正在托管的角色"));
    }
    if active && form.confirm != Some(epoch) {
        return Ok(Json(json!({"confirm":epoch})));
    }
    let ticket = auth::secret();
    sqlx::query("DELETE FROM entries WHERE expires<=now()")
        .execute(&state.db)
        .await?;
    sqlx::query("INSERT INTO entries(ticket,session,actor,expected_epoch) VALUES($1,$2,$3,$4)")
        .bind(auth::digest(&ticket))
        .bind(from_cookie(&headers, false))
        .bind(id)
        .bind(epoch)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({"ticket":ticket})))
}

pub struct Lease {
    db: PgPool,
    pub actor: i64,
    pub account: i64,
    pub epoch: i32,
    name: String,
    saved: Save,
}
impl Lease {
    pub async fn acquire(
        db: &PgPool,
        ticket: &str,
        token: Option<Vec<u8>>,
    ) -> std::result::Result<Self, ErrorCode> {
        let token = token.ok_or(ErrorCode::Expired)?;
        // A single statement consumes the ticket and conditionally transfers
        // control. A second simultaneous join based on the old epoch fails.
        let (actor,epoch,name,profile,level,xp,gold,account,school):(i64,i32,String,String,i32,i64,i64,i64,String) = sqlx::query_as(
            "WITH admission AS (
            DELETE FROM entries WHERE ticket=$1 AND session=$2 AND expires>now() RETURNING *
        ) UPDATE characters c SET epoch=c.epoch+1, controller=s.digest, hosted_until=NULL,
            lease_until=now()+interval '20 seconds'
        FROM admission t JOIN sessions s ON t.session=s.digest JOIN accounts a ON s.account=a.id
        WHERE t.actor=c.id AND c.account=a.id AND c.epoch=t.expected_epoch
          AND NOT EXISTS(SELECT 1 FROM characters x WHERE x.account=c.account AND x.id<>c.id AND x.hosted_until>now())
          AND s.expires>now() AND a.enabled AND NOT a.is_admin RETURNING c.id,c.epoch,c.name,COALESCE(c.world_state,''),c.level,c.xp,c.gold,c.account,c.school",
        )
        .bind(auth::digest(ticket))
        .bind(token)
        .fetch_optional(db)
        .await
        .map_err(|_| ErrorCode::Unavailable)?
        .ok_or(ErrorCode::Expired)?;
        Ok(Self {
            db: db.clone(),
            actor,
            account,
            epoch,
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
            "UPDATE characters SET controller=NULL,lease_until=NULL,hosted_until=NULL WHERE id=$1 AND epoch=$2",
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
    pub fn new(db: PgPool) -> Self {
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
                // Lock in the same order as the checkpoint writer.
                let rows = sqlx::query_as::<_, (i64, i32)>(
                    "WITH active AS MATERIALIZED (
                        SELECT c.id,c.epoch FROM characters c
                        JOIN unnest($1::bigint[],$2::int[]) b(actor,epoch)
                            ON c.id=b.actor AND c.epoch=b.epoch
                        JOIN sessions s ON c.controller=s.digest
                        JOIN accounts a ON a.id=s.account
                        WHERE c.lease_until>now() AND s.expires>now() AND a.enabled
                        ORDER BY c.id FOR UPDATE OF c
                    )
                    UPDATE characters c SET lease_until=now()+interval '20 seconds'
                    FROM active WHERE active.id=c.id AND active.epoch=c.epoch
                    RETURNING c.id,c.epoch",
                )
                .bind(group.iter().map(|r| r.0).collect::<Vec<_>>())
                .bind(group.iter().map(|r| r.1).collect::<Vec<_>>())
                .fetch_all(&db)
                .await
                .map(|v| v.into_iter().collect::<std::collections::BTreeSet<_>>());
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
        rx.await.map_err(|_| ErrorCode::Unavailable)?
    }
}
