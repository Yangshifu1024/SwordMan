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

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overview {
    tab: u8,
    page: u32,
    q: String,
    filter: u8,
}

pub async fn overview(
    State(state): State<Accounts>,
    headers: HeaderMap,
    axum::extract::Query(view): axum::extract::Query<Overview>,
) -> Result<Json<Value>> {
    let (_, name) = state.user(&headers, true).await?;
    if view.tab > 4 || view.filter > 2 || view.q.len() > 256 {
        return Err(bad("分页或筛选条件无效"));
    }
    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM accounts WHERE is_admin=0),
        (SELECT COUNT(*) FROM characters),
        (SELECT COUNT(*) FROM characters WHERE controller IS NOT NULL AND lease_until>UTC_TIMESTAMP(6)),
        (SELECT COUNT(*) FROM accounts WHERE is_admin=0 AND enabled=0)",
    ).fetch_one(&state.db).await?;
    let mut response = json!({"username":name, "counts":counts});
    if view.tab <= 1 {
        // 只拼接固定 SQL，搜索词按字面匹配，翻页时沿用相同筛选条件。
        let from = if view.tab == 0 {
            "FROM accounts a WHERE a.is_admin=0
             AND INSTR(CONVERT(a.username USING utf8mb4) COLLATE utf8mb4_0900_ai_ci, ?) > 0 AND (?=0 OR a.enabled=(?=1))"
        } else {
            "FROM characters c JOIN accounts a ON c.account=a.id
             WHERE (INSTR(c.name, ?) > 0 OR INSTR(CONVERT(a.username USING utf8mb4) COLLATE utf8mb4_0900_ai_ci, ?) > 0)
             AND (?=0 OR (c.controller IS NOT NULL AND c.lease_until>UTC_TIMESTAMP(6))=(?=1))"
        };
        let args = || {
            use sqlx::Arguments;
            let mut args = sqlx::mysql::MySqlArguments::default();
            args.add(&view.q).unwrap();
            if view.tab == 1 {
                args.add(&view.q).unwrap();
            }
            args.add(view.filter).unwrap();
            args.add(view.filter).unwrap();
            args
        };
        let total: i64 = if view.q.is_empty() && view.filter == 0 {
            if view.tab == 0 { counts.0 } else { counts.1 }
        } else {
            sqlx::query_scalar_with(&format!("SELECT COUNT(*) {from}"), args())
                .fetch_one(&state.db)
                .await?
        };
        let page = i64::from(view.page).min((total - 1).max(0) / 10);
        let mut args = args();
        sqlx::Arguments::add(&mut args, page * 10).unwrap();
        response["page"] = json!(page);
        response["total"] = json!(total);
        if view.tab == 0 {
            let sql = format!(
                "SELECT CAST(a.id AS CHAR) AS id, a.username, a.enabled,
                DATE_FORMAT(a.created_at, '%Y-%m-%d') AS created,
                DATE_FORMAT(a.last_login, '%Y-%m-%dT%H:%i:%sZ') AS login,
                (SELECT COUNT(*) FROM characters c WHERE c.account=a.id) AS roles,
                (SELECT COUNT(*) FROM characters c WHERE c.account=a.id
                    AND c.controller IS NOT NULL AND c.lease_until>UTC_TIMESTAMP(6)) AS online
                {from} ORDER BY a.id DESC LIMIT 10 OFFSET ?"
            );
            response["players"] = json!(
                sqlx::query_as_with::<_, Player, _>(&sql, args)
                    .fetch_all(&state.db)
                    .await?
            );
        } else {
            let sql = format!(
                "SELECT a.username, c.name, c.level, c.slot, CAST(c.revision AS CHAR) AS revision,
                (c.controller IS NOT NULL AND c.lease_until>UTC_TIMESTAMP(6)) AS online,
                DATE_FORMAT(c.updated, '%Y-%m-%dT%H:%i:%sZ') AS updated
                {from} ORDER BY c.updated DESC, c.id DESC LIMIT 10 OFFSET ?"
            );
            response["roles"] = json!(
                sqlx::query_as_with::<_, Role, _>(&sql, args)
                    .fetch_all(&state.db)
                    .await?
            );
        }
    } else if view.tab == 2 {
        let events = sqlx::query_as::<_, Event>(
            "SELECT DATE_FORMAT(t.at, '%Y-%m-%dT%H:%i:%sZ') AS at,
        a.username AS operator, t.event, b.username AS target
        FROM audit t JOIN accounts a ON t.operator = a.id JOIN accounts b ON t.target = b.id
        ORDER BY t.id DESC LIMIT 100",
        )
        .fetch_all(&state.db)
        .await?;
        response["events"] = json!(events);
    } else if view.tab == 3 {
        let ledger = sqlx::query_as::<_, (String, String)>(
            "SELECT DATE_FORMAT(at, '%Y-%m-%dT%H:%i:%sZ'), detail
            FROM economy_events ORDER BY id DESC LIMIT 500",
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
        response["ledger"] = json!(ledger);
        response["totals"] = json!(totals);
    } else {
        response["performance"] = json!(crate::metrics::snapshot());
    }
    Ok(Json(response))
}

pub async fn performance(
    State(state): State<Accounts>,
    headers: HeaderMap,
) -> Result<Json<Vec<Value>>> {
    state.user(&headers, true).await?;
    Ok(Json(crate::metrics::snapshot()))
}
