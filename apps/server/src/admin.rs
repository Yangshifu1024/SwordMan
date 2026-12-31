//! 仅由回环监听调用，所有写操作经过预览、风险校验与事务去重。
use crate::{
    auth::{self, Accounts, Result, bad},
    operations,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{MySql, Transaction};
type Tx<'a> = Transaction<'a, MySql>;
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
    id: String,
    school: String,
    gold: String,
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

async fn overview(state: &Accounts, view: Overview) -> Result<Value> {
    let name = server_name();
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
                "SELECT CAST(c.id AS CHAR) AS id,c.school,CAST(c.gold AS CHAR) AS gold,a.username, c.name, c.level, c.slot, CAST(c.revision AS CHAR) AS revision,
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
    Ok(response)
}

pub fn server_name() -> String {
    std::env::var("SWORDMAN_SERVER_NAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "青墨镇一区".into())
}
pub(crate) async fn rows(db: &sqlx::MySqlPool, sql: &str) -> Result<Value> {
    let rows = sqlx::query_scalar::<_, String>(sql).fetch_all(db).await?;
    Ok(Value::Array(
        rows.iter()
            .map(|r| serde_json::from_str(r).map_err(|_| auth::unavailable()))
            .collect::<Result<Vec<_>>>()?,
    ))
}
fn risk(op: &str) -> Result<u8> {
    match op {
        "spawn" | "despawn" | "refresh_mob" => Ok(2),
        "extra_spawn" => Ok(3),
        "kick" | "lift" => Ok(1),
        "create" | "password" | "disable" | "enable" | "adjust" | "restore" | "undo" | "punish" => {
            Ok(2)
        }
        "send" | "pause" | "continue" | "cancel" | "setting" | "shutdown" | "restart"
        | "maintenance" | "open" | "revoke" => Ok(3),
        _ => Err(bad("未知操作")),
    }
}
#[derive(Default)]
pub struct Session {
    pub conn: String,
    pub(crate) preview: Option<(String, Value, Value, std::time::Instant)>,
}
pub async fn dispatch(state: &Accounts, session: &mut Session, v: Value) -> Result<Value> {
    let db = &state.db;
    let key = v["key"].as_str().unwrap_or_default();
    match v["op"].as_str().unwrap_or_default() {
        "hello" => Ok(
            json!({"server":server_name(),"version":env!("CARGO_PKG_VERSION"),"protocol":transport::VERSION,"connection":session.conn,"items":swordman_simulation::Adjustment::item_catalog()}),
        ),
        "overview" => overview(state, crate::form(v["data"].clone())?).await,
        "connections" => {
            let sql = "SELECT CAST(JSON_OBJECT('连接',LEFT(connection_id,10),'开始',opened,'断开',closed) AS CHAR) FROM admin_connections ORDER BY opened DESC LIMIT 200";
            rows(db, sql).await
        }
        "audit" => {
            let sql = "SELECT CAST(JSON_OBJECT('时间',at,'指令',action,'目标',target,'原因',reason,'操作编号',operation_id,'连接',LEFT(connection_id,10)) AS CHAR) FROM admin_operations ORDER BY at DESC LIMIT 200";
            rows(db, sql).await
        }
        "recycle" => {
            let sql = "SELECT CAST(JSON_OBJECT('ID',id,'名号',name,'账号',account,'职业',school,'等级',level,'栏位',slot,'删除时间',deleted_at) AS CHAR) FROM character_recycle WHERE deleted_at>UTC_TIMESTAMP()-INTERVAL 30 DAY ORDER BY deleted_at DESC LIMIT 200";
            rows(db, sql).await
        }
        "punishments" => {
            let sql = "SELECT CAST(JSON_OBJECT('ID',id,'账号',account,'角色',actor,'类型',kind,'原因',reason,'已解除',revoked,'截止',until_at) AS CHAR) FROM punishments ORDER BY id DESC LIMIT 200";
            rows(db, sql).await
        }
        "tasks" => {
            let sql = "SELECT CAST(JSON_OBJECT('ID',t.id,'类型',kind,'标题',title,'状态',status,'范围',scene_scope,'倍率',rates,'周期',repeat_seconds,'开放秒数',active_seconds,'开始',start_at,'结束',end_at,'投递',COUNT(delivered),'阅读',COUNT(seen),'领取',COUNT(claimed)) AS CHAR) FROM operation_tasks t LEFT JOIN mail_recipients m ON t.id=m.task GROUP BY t.id ORDER BY t.id DESC LIMIT 100";
            rows(db, sql).await
        }
        "settings" => {
            let sql = "SELECT CAST(JSON_OBJECT('设置',setting,'当前值',content) AS CHAR) FROM server_settings ORDER BY setting";
            rows(db, sql).await
        }
        "metrics" => {
            let realtime = crate::metrics::snapshot();
            if v["live_only"] == true {
                return Ok(json!({"实时":realtime}));
            }
            let minutes = v["minutes"].as_i64().unwrap_or(60).clamp(1, 43200);
            let offset = v["offset"]
                .as_i64()
                .unwrap_or_default()
                .clamp(0, 43200 - minutes);
            let bucket = minutes.max(60);
            let series = v["metric"].as_str().unwrap_or("");
            let path = format!("$.p95.{}", json!(series));
            let sql=format!("SELECT CAST(JSON_OBJECT(
                    '时间',DATE_FORMAT(MAX(sampled)+INTERVAL 8 HOUR,'%Y-%m-%d %H:%i'),
                    '在线',MAX(online_count),'日活',MAX(CAST(payload->>'$.active' AS UNSIGNED)),
                    '金币',MAX(CAST(payload->>'$.gold' AS UNSIGNED)),
                    '指标',MAX(CAST(JSON_UNQUOTE(JSON_EXTRACT(payload,?)) AS UNSIGNED))) AS CHAR)
                FROM server_metrics WHERE sampled>UTC_TIMESTAMP()-INTERVAL {start} MINUTE
                AND sampled<=UTC_TIMESTAMP()-INTERVAL {offset} MINUTE
                GROUP BY FLOOR(UNIX_TIMESTAMP(sampled)/{bucket}) ORDER BY MAX(sampled) DESC LIMIT 60",
                start=minutes+offset);
            let data: Vec<String> = sqlx::query_scalar(&sql).bind(path).fetch_all(db).await?;
            let history = data
                .iter()
                .map(|s| serde_json::from_str::<Value>(s).map_err(|_| auth::unavailable()))
                .collect::<Result<Vec<_>>>()?;
            Ok(json!({"实时":realtime,"历史":history}))
        }
        "world" => {
            let line = v["line"].as_u64().unwrap_or(1);
            if !(1..=20).contains(&line) {
                return Err(bad("分线编号无效"));
            }
            Ok(Value::Array(state.world.operations.map(line as u16)))
        }
        "detail" => {
            let id = v["target"].as_i64().ok_or_else(|| bad("请选择角色"))?;
            let (name, profile, rev): (String, Option<String>, i64) =
                sqlx::query_as("SELECT name,world_state,revision FROM characters WHERE id=?")
                    .bind(id)
                    .fetch_optional(db)
                    .await?
                    .ok_or_else(|| bad("找不到角色"))?;
            Ok(
                json!({"name":name,"revision":rev,"state":profile.and_then(|s|serde_json::from_str::<Value>(&s).ok())}),
            )
        }
        "result" => {
            let data: Option<String> = sqlx::query_scalar(
                "SELECT CAST(outcome AS CHAR) FROM admin_operations WHERE operation_id=?",
            )
            .bind(key)
            .fetch_optional(db)
            .await?;
            data.and_then(|raw| serde_json::from_str(&raw).ok())
                .ok_or_else(|| bad("尚无提交记录，请稍后核查"))
        }
        "preview" => preview(state, session, v).await,
        "confirm" => confirm(state, session, &v, key).await,
        _ => Err(bad("无效管理请求")),
    }
}

async fn preview(state: &Accounts, session: &mut Session, v: Value) -> Result<Value> {
    let db = &state.db;

    session.preview = None;
    let action = v["action"].as_str().ok_or_else(|| bad("缺少操作"))?;
    let level = risk(action)?;
    let reason = v["reason"].as_str().unwrap_or_default().trim();
    if reason.chars().count() > 512 || (level >= 2 && reason.is_empty()) {
        return Err(bad("请填写原因，最多 512 字"));
    }
    let mut tx = db.begin().await?;
    let summary = operations::summary(&mut tx, &v).await?;
    tx.rollback().await?;
    let key = auth::secret();
    let reply = json!({"key":key,"risk":level,"summary":summary,"server":server_name()});
    session.preview = Some((key, v, summary, std::time::Instant::now()));
    Ok(reply)
}

async fn confirm(state: &Accounts, session: &mut Session, v: &Value, key: &str) -> Result<Value> {
    let db = &state.db;

    if key.len() != 64 {
        return Err(bad("缺少操作编号"));
    }
    let old: Option<String> = sqlx::query_scalar(
        "SELECT CAST(outcome AS CHAR) FROM admin_operations WHERE operation_id=?",
    )
    .bind(key)
    .fetch_optional(db)
    .await?;
    if let Some(result) = old {
        return serde_json::from_str(&result).map_err(|_| auth::unavailable());
    }
    let (expected, req, before, at) = session.preview.take().ok_or_else(|| bad("请先预览"))?;
    if expected != key || at.elapsed().as_secs() > 120 {
        return Err(bad("预览已失效"));
    }
    let action = req["action"].as_str().ok_or_else(|| bad("缺少操作"))?;
    if risk(action)? == 3 && v["server"] != server_name() {
        return Err(bad("服务器名称不符"));
    }
    let id = req["target"].as_i64().unwrap_or(0);
    if action == "adjust" && before["在线代次"].is_number() {
        return operations::live(state, key, &session.conn, &req, before).await;
    }
    let _guard = if matches!(action, "kick" | "password" | "disable")
        || action == "punish" && matches!(req["data"]["kind"].as_str(), Some("ban" | "host"))
    {
        Some(state.drain(Some(id), None).await?)
    } else if action == "adjust" {
        Some(state.drain(None, Some(id)).await?)
    } else {
        None
    };
    let mut tx = db.begin().await?;
    if operations::summary(&mut tx, &req).await? != before {
        return Err(bad("目标已变化，请重新确认"));
    }
    let reason = req["reason"].as_str().unwrap_or_default();
    sqlx::query("INSERT INTO admin_operations(operation_id,connection_id,action,target,reason,request_hash) VALUES(?,?,?,?,?,?)")
              .bind(key).bind(&session.conn).bind(action).bind(id).bind(reason).bind(auth::digest(&before.to_string())).execute(&mut *tx).await?;
    let result = execute(state, &mut tx, key, action, id, &req).await?;
    if action == "send" && result["digest"] != before["名单校验"] {
        return Err(bad("投递名单已变化，请重新确认"));
    }
    let outcome = json!({"key":key,"action":action,"before":before,"result":result});
    sqlx::query("UPDATE admin_operations SET outcome=? WHERE operation_id=?")
        .bind(outcome.to_string())
        .bind(key)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    if matches!(action, "punish" | "lift" | "setting") {
        let _ = operations::sync_rules(state).await;
    }
    Ok(outcome)
}

async fn execute(
    state: &Accounts,
    tx: &mut Tx<'_>,
    key: &str,
    action: &str,
    id: i64,
    req: &Value,
) -> Result<Value> {
    let data = &req["data"];
    match action {
        "create" | "password" => {
            let (name, hash) = state.prepare(crate::form(data.clone())?).await?;
            if action == "create" {
                let res = sqlx::query("INSERT INTO accounts(username,password_hash) VALUES(?,?)")
                    .bind(name)
                    .bind(hash)
                    .execute(&mut **tx)
                    .await?;
                return Ok(json!({"id":res.last_insert_id()}));
            }
            let res=sqlx::query("UPDATE accounts SET password_hash=?,failures=0,retry_after=NULL WHERE id=? AND username=? AND is_admin=0").bind(hash).bind(id).bind(name).execute(&mut **tx).await?;
            if res.rows_affected() != 1 {
                return Err(bad("账号不匹配"));
            }
            revoke(tx, id).await?;
        }
        "kick" | "disable" | "enable" => {
            if action != "kick" {
                let enabled = action == "enable";
                let res = sqlx::query(
                    "UPDATE accounts SET enabled=? WHERE id=? AND enabled<>? AND is_admin=0",
                )
                .bind(enabled)
                .bind(id)
                .bind(enabled)
                .execute(&mut **tx)
                .await?;
                if res.rows_affected() != 1 {
                    return Err(bad("账号状态已变更"));
                }
            }
            if action != "enable" {
                revoke(tx, id).await?
            }
        }
        "punish" => {
            let kind = data["kind"].as_str().ok_or_else(|| bad("请指定处罚类型"))?;
            if !matches!(
                kind,
                "ban"
                    | "mute"
                    | "trade"
                    | "host"
                    | "mute_world"
                    | "mute_team"
                    | "mute_near"
                    | "mute_private"
                    | "mute_guild"
            ) {
                return Err(bad("无效处罚类型"));
            }
            let actor = data["actor"].as_i64();
            if let Some(a) = actor {
                let found: Option<i64> =
                    sqlx::query_scalar("SELECT id FROM characters WHERE account=? AND id=?")
                        .bind(id)
                        .bind(a)
                        .fetch_optional(&mut **tx)
                        .await?;
                if found.is_none() || kind == "ban" {
                    return Err(bad("角色不匹配或封禁仅适用账号"));
                }
            }
            let seconds = data["seconds"].as_u64().unwrap_or_default();
            if seconds > 315360000 {
                return Err(bad("期限超过十年"));
            }
            sqlx::query("INSERT INTO punishments(account,actor,kind,reason,until_at) VALUES(?,?,?,?,IF(?=0,NULL,TIMESTAMPADD(SECOND,?,UTC_TIMESTAMP())))")
                .bind(id).bind(actor).bind(kind).bind(req["reason"].as_str()).bind(seconds).bind(seconds).execute(&mut **tx).await?;
            if kind == "ban" || kind == "host" {
                revoke(tx, id).await?
            }
        }
        "lift" => {
            let res = sqlx::query("UPDATE punishments SET revoked=1 WHERE id=? AND revoked=0")
                .bind(id)
                .execute(&mut **tx)
                .await?;
            if res.rows_affected() == 0 {
                return Err(bad("处罚不存在或已解除"));
            }
        }
        "spawn" | "extra_spawn" | "despawn" | "refresh_mob" => {
            let line = data["line"]
                .as_u64()
                .filter(|n| (1..=20).contains(n))
                .ok_or_else(|| bad("分线编号无效"))?;
            if id <= 0 {
                return Err(bad("目标编号无效"));
            }
            state
                .world
                .manage_mob(line as u16, id as u64, action)
                .await?;
        }
        "adjust" => return operations::adjust(tx, id, Some(key), crate::form(data.clone())?).await,
        "undo" => return operations::undo(tx, key, data).await,
        "restore" => return operations::restore(tx, id, data).await,
        _ => return operations::operate(tx, action, id, data).await,
    }
    Ok(json!({"target":id,"success":true}))
}
async fn revoke(tx: &mut Tx<'_>, id: i64) -> Result<()> {
    sqlx::query(
        "DELETE s FROM sessions s JOIN accounts a ON s.account=a.id WHERE a.id=? AND a.is_admin=0",
    )
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
