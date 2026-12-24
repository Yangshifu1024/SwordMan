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
}

pub async fn list(
    State(state): State<Accounts>,
    headers: HeaderMap,
) -> Result<Json<Vec<Character>>> {
    let (user, _) = state.user(&headers, false).await?;
    let rows = sqlx::query_as(
        "SELECT id::text,slot,name,level,xp::text,gold::text,x,z,revision::text,
        controller IS NOT NULL AND lease_until>now() AS online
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
    slot: i16,
    name: String,
}
pub async fn create(
    State(state): State<Accounts>,
    headers: HeaderMap,
    Json(form): Json<Create>,
) -> Result<Json<Value>> {
    let (user, _) = state.user(&headers, false).await?;
    if !(1..=3).contains(&form.slot) {
        return Err(bad("请选择有效栏位"));
    }
    let name = game_core::validate_name(&form.name).map_err(bad)?;
    let mut tx = state.db.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO characters(account,slot,name)
        SELECT a.id,$2,$3 FROM accounts a JOIN sessions s ON s.account=a.id
        WHERE a.id=$1 AND a.enabled AND s.digest=$4 AND s.expires>now()
        FOR SHARE OF a,s RETURNING id",
    )
    .bind(user)
    .bind(form.slot)
    .bind(name)
    .bind(from_cookie(&headers, false))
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
        let (actor,epoch,name,profile,level,xp,gold):(i64,i32,String,String,i32,i64,i64) = sqlx::query_as(
            "WITH admission AS (
            DELETE FROM entries WHERE ticket=$1 AND session=$2 AND expires>now() RETURNING *
        ) UPDATE characters c SET epoch=c.epoch+1, controller=s.digest,
            lease_until=now()+interval '5 seconds'
        FROM admission t JOIN sessions s ON t.session=s.digest JOIN accounts a ON s.account=a.id
        WHERE t.actor=c.id AND c.account=a.id AND c.epoch=t.expected_epoch
          AND s.expires>now() AND a.enabled AND NOT a.is_admin RETURNING c.id,c.epoch,c.name,COALESCE(c.world_state,''),c.level,c.xp,c.gold",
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
            epoch,
            name,
            saved: Save {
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
    pub async fn checkpoint(&mut self, next: &Save) -> std::result::Result<(), ErrorCode> {
        if self.saved == *next {
            return Ok(());
        }
        let r = sqlx::query(
            "UPDATE characters c SET world_state=$3,level=$4,xp=$5,gold=$6,
            revision=revision+1,updated=now(),lease_until=now()+interval '5 seconds'
            FROM sessions s JOIN accounts a ON s.account=a.id
            WHERE c.id=$1 AND c.epoch=$2 AND c.controller=s.digest AND c.lease_until>now()
            AND s.expires>now() AND a.enabled",
        )
        .bind(self.actor)
        .bind(self.epoch)
        .bind(&next.profile)
        .bind(next.level)
        .bind(next.xp)
        .bind(next.gold)
        .execute(&self.db)
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
        if r.rows_affected() != 1 {
            return Err(ErrorCode::Expired);
        }
        self.saved = next.clone();
        Ok(())
    }
    pub fn welcome(&self) -> protocol::Reply {
        protocol::Reply::Welcome {
            version: protocol::VERSION,
            actor: self.actor.to_string(),
            epoch: self.epoch as u32,
        }
    }
    // Viewing a character must not move it or revise its saved progress.
    pub async fn renew(&self) -> std::result::Result<(), ErrorCode> {
        let result = sqlx::query(
            "UPDATE characters c SET lease_until=now()+interval '5 seconds'
            FROM sessions s JOIN accounts a ON a.id=s.account
            WHERE c.id=$1 AND c.epoch=$2 AND c.controller=s.digest AND c.lease_until>now()
            AND s.expires>now() AND a.enabled",
        )
        .bind(self.actor)
        .bind(self.epoch)
        .execute(&self.db)
        .await
        .map_err(|_| ErrorCode::Unavailable)?;
        if result.rows_affected() != 1 {
            return Err(ErrorCode::Expired);
        }
        Ok(())
    }
    pub async fn release(self) {
        let _ = sqlx::query(
            "UPDATE characters SET controller=NULL,lease_until=NULL WHERE id=$1 AND epoch=$2",
        )
        .bind(self.actor)
        .bind(self.epoch)
        .execute(&self.db)
        .await;
    }
}
