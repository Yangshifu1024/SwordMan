use crate::auth::{self, Accounts, Credentials, Result, bad};
use axum::{Json, extract::State, http::HeaderMap, response::Html};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub async fn page() -> Html<&'static str> {
    Html(include_str!("../admin/index.html"))
}

pub async fn add(
    State(state): State<Accounts>,
    headers: HeaderMap,
    Json(c): Json<Credentials>,
) -> Result<Json<Value>> {
    let (admin, _) = state.user(&headers, true).await?;
    let (name, hash) = state.prepare(c).await?;
    let mut tx = state.db.begin().await?;
    let res = sqlx::query("INSERT INTO accounts(username,password_hash) VALUES(?,?)")
        .bind(name)
        .bind(hash)
        .execute(&mut *tx)
        .await?;
    let id = res.last_insert_id() as i64;
    auth::audit(&mut tx, admin, "发放账号", id).await?;
    tx.commit().await?;
    Ok(Json(json!({"id":id.to_string()})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    id: String,
    enabled: bool,
}
pub async fn change(
    State(state): State<Accounts>,
    headers: HeaderMap,
    Json(form): Json<Status>,
) -> Result<Json<Value>> {
    let (admin, _) = state.user(&headers, true).await?;
    let id = form.id.parse::<i64>().map_err(|_| bad("无效账号"))?;
    let mut tx = state.db.begin().await?;
    let changed =
        sqlx::query("UPDATE accounts SET enabled=? WHERE id=? AND enabled<>? AND is_admin=0")
            .bind(form.enabled)
            .bind(id)
            .bind(form.enabled)
            .execute(&mut *tx)
            .await?;
    if changed.rows_affected() != 1 {
        return Err(bad("账号状态已变更，请刷新后重试"));
    }
    if !form.enabled {
        sqlx::query("DELETE FROM sessions WHERE account=?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    auth::audit(
        &mut tx,
        admin,
        if form.enabled {
            "恢复账号"
        } else {
            "停用账号"
        },
        id,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({})))
}

#[derive(Serialize, sqlx::FromRow)]
struct Player {
    id: String,
    username: String,
    enabled: bool,
    created: String,
    login: Option<String>,
    roles: i64,
    online: i64,
}
#[derive(Serialize, sqlx::FromRow)]
struct Role {
    username: String,
    name: String,
    level: i32,
    slot: i16,
    revision: String,
    online: bool,
    updated: String,
}
#[derive(Serialize, sqlx::FromRow)]
struct Event {
    at: String,
    operator: String,
    event: String,
    target: String,
}

pub async fn overview(State(state): State<Accounts>, headers: HeaderMap) -> Result<Json<Value>> {
    let (_, name) = state.user(&headers, true).await?;
    let players = sqlx::query_as::<_, Player>(
        "SELECT CAST(a.id AS CHAR) AS id, a.username, a.enabled,
        DATE_FORMAT(a.created_at, '%Y-%m-%d') AS created,
        DATE_FORMAT(a.last_login, '%Y-%m-%dT%H:%i:%sZ') AS login,
        COUNT(c.id) AS roles,
        CAST(COALESCE(SUM(CASE WHEN c.controller IS NOT NULL AND c.lease_until > UTC_TIMESTAMP(6) THEN 1 ELSE 0 END), 0) AS SIGNED) AS online
        FROM accounts a LEFT JOIN characters c ON c.account = a.id
        WHERE a.is_admin = 0
        GROUP BY a.id, a.username, a.enabled, a.created_at, a.last_login
        ORDER BY a.id DESC",
    )
    .fetch_all(&state.db)
    .await?;
    let roles = sqlx::query_as::<_, Role>(
        "SELECT a.username, c.name, c.level, c.slot, CAST(c.revision AS CHAR) AS revision,
        (c.controller IS NOT NULL AND c.lease_until > UTC_TIMESTAMP(6)) AS online,
        DATE_FORMAT(c.updated, '%Y-%m-%dT%H:%i:%sZ') AS updated
        FROM characters c JOIN accounts a ON c.account = a.id
        ORDER BY c.updated DESC",
    )
    .fetch_all(&state.db)
    .await?;
    let events = sqlx::query_as::<_, Event>(
        "SELECT DATE_FORMAT(t.at, '%Y-%m-%dT%H:%i:%sZ') AS at,
        a.username AS operator, t.event, b.username AS target
        FROM audit t JOIN accounts a ON t.operator = a.id JOIN accounts b ON t.target = b.id
        ORDER BY t.id DESC LIMIT 100",
    )
    .fetch_all(&state.db)
    .await?;
    let ledger = sqlx::query_as::<_, (String, String)>(
        "SELECT DATE_FORMAT(at, '%Y-%m-%dT%H:%i:%sZ'), detail FROM economy_events ORDER BY id DESC LIMIT 500",
    )
    .fetch_all(&state.db)
    .await?;
    let ledger: Vec<_> = ledger
        .into_iter()
        .map(|(at, event)| json!({"at":at,"event":event}))
        .collect();
    let totals: (String, i64, i64, i64) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(gold), 0) AS CHAR),
        CAST(COALESCE(SUM(CASE WHEN hosted_until > UTC_TIMESTAMP(6) THEN 1 ELSE 0 END), 0) AS SIGNED),
        (SELECT COUNT(*) FROM economy_events WHERE at >= DATE_SUB(UTC_TIMESTAMP(6), INTERVAL 24 HOUR) AND detail LIKE '成交%'),
        (SELECT COUNT(*) FROM economy_events WHERE at >= DATE_SUB(UTC_TIMESTAMP(6), INTERVAL 24 HOUR) AND detail LIKE '大额%')
        FROM characters",
    )
    .fetch_one(&state.db)
    .await?;
    Ok(Json(
        json!({"username":name,"performance":crate::metrics::snapshot(),"ledger":ledger,"totals":totals,"players":players,"roles":roles,"events":events}),
    ))
}

pub async fn performance(
    State(state): State<Accounts>,
    headers: HeaderMap,
) -> Result<Json<Vec<Value>>> {
    state.user(&headers, true).await?;
    Ok(Json(crate::metrics::snapshot()))
}
