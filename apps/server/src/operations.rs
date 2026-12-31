//! 运营写入使用与命令回执相同的事务。附件与角色进度同时提交，重试以角色 ID 去重。
use crate::auth::{self, Accounts, Result, bad};
use protocol::world::Save;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{MySql, QueryBuilder, Transaction};
use std::{sync::Arc, time::Duration};
use swordman_simulation::{Adjustment, adjust_saved};
use tokio::sync::watch;
type Tx<'a> = Transaction<'a, MySql>;

pub async fn allowed(state: &Accounts, op: &str, body: &Value) -> Result<()> {
    let rows:Vec<(String,String)>=sqlx::query_as("SELECT setting,CAST(content AS CHAR) FROM server_settings WHERE setting IN ('maintenance','registration','login','school')")
        .fetch_all(&state.db).await?;
    for (k, s) in rows {
        if k == "maintenance" && s == "true" {
            return Err(bad("服务器正在维护"));
        }
        if k == "registration" && op == "register" && s == "false" {
            return Err(bad("注册暂未开放"));
        }
        if k == "login" && op != "create" && s == "false" {
            return Err(bad("登录暂未开放"));
        }
        if k == "school"
            && op == "create"
            && serde_json::from_str::<Value>(&s).unwrap_or_default()
                [body["school"].as_str().unwrap_or("Swordsman")]
                == false
        {
            return Err(bad("该职业暂未开放"));
        }
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Actor {
    id: i64,
    name: String,
    school: String,
    level: i32,
    xp: i64,
    gold: i64,
    profile: String,
    revision: i64,
    active: bool,
    epoch: i32,
}
impl Actor {
    async fn load(tx: &mut Tx<'_>, id: i64) -> Result<Self> {
        sqlx::query_as("SELECT id,name,school,level,xp,gold,epoch,COALESCE(world_state,'') AS profile,revision,
        COALESCE((controller IS NOT NULL AND lease_until>UTC_TIMESTAMP(6)) OR hosted_until>UTC_TIMESTAMP(6),0) AS active
        FROM characters WHERE id=? FOR UPDATE").bind(id).fetch_optional(&mut **tx).await?.ok_or_else(||bad("未找到角色"))
    }
    fn saved(&self) -> Save {
        Save {
            school: self.school.clone(),
            level: self.level,
            xp: self.xp,
            gold: self.gold,
            profile: self.profile.clone(),
        }
    }
    async fn store(
        &self,
        tx: &mut Tx<'_>,
        key: Option<&str>,
        name: &str,
        next: &Save,
    ) -> Result<Value> {
        if self.active {
            return Err(bad("该角色正在游戏或托管中，请先安全下线"));
        }
        if let Some(key) = key {
            let old = json!({"name":self.name,"save":self.saved()});
            sqlx::query("INSERT INTO admin_snapshots(operation_id,actor,old_state,new_revision) VALUES(?,?,?,?)")
                .bind(key).bind(self.id).bind(old.to_string()).bind(self.revision+1).execute(&mut **tx).await?;
        }
        sqlx::query("DELETE FROM entries WHERE actor=?")
            .bind(self.id)
            .execute(&mut **tx)
            .await?;
        sqlx::query("UPDATE characters SET name=?,level=?,xp=?,gold=?,world_state=?,epoch=epoch+1,revision=revision+1,updated=UTC_TIMESTAMP(6) WHERE id=?")
            .bind(name).bind(next.level).bind(next.xp).bind(next.gold).bind(if next.profile.is_empty(){None}else{Some(&next.profile)}).bind(self.id).execute(&mut **tx).await?;
        sqlx::query("INSERT INTO economy_events(detail) VALUES(?)")
            .bind(format!(
                "{} 角色 #{} 金币 {:+}，余额 {}",
                if key.is_some() {
                    "管理调整"
                } else {
                    "领取附件"
                },
                self.id,
                next.gold - self.gold,
                next.gold
            ))
            .execute(&mut **tx)
            .await?;
        Ok(
            json!({"id":self.id,"name":name,"level":next.level,"gold":next.gold,"revision":self.revision+1}),
        )
    }
}
pub async fn adjust(
    tx: &mut Tx<'_>,
    id: i64,
    key: Option<&str>,
    edit: Adjustment,
) -> Result<Value> {
    let actor = Actor::load(tx, id).await?;
    let mut next = actor.saved();
    let name = adjust_saved(id as u64, &actor.name, &mut next, &edit).map_err(bad)?;
    actor.store(tx, key, &name, &next).await
}
pub async fn undo(tx: &mut Tx<'_>, key: &str, data: &Value) -> Result<Value> {
    let prior = data["key"].as_str().ok_or_else(|| bad("需要原操作编号"))?;
    let (id,old,expected):(i64,String,i64)=sqlx::query_as("SELECT actor,CAST(old_state AS CHAR),new_revision FROM admin_snapshots WHERE operation_id=? AND reverted=0 FOR UPDATE").bind(prior).fetch_optional(&mut **tx).await?.ok_or_else(||bad("无可撤销记录"))?;
    let actor = Actor::load(tx, id).await?;
    if actor.revision != expected {
        return Err(bad("角色已有后续变化，请人工核查"));
    }
    let old: Value = serde_json::from_str(&old).map_err(|_| auth::unavailable())?;
    let result = actor
        .store(
            tx,
            Some(key),
            old["name"].as_str().ok_or_else(auth::unavailable)?,
            &crate::form(old["save"].clone())?,
        )
        .await?;
    sqlx::query("UPDATE admin_snapshots SET reverted=1 WHERE operation_id=?")
        .bind(prior)
        .execute(&mut **tx)
        .await?;
    Ok(result)
}
pub async fn restore(tx: &mut Tx<'_>, id: i64, data: &Value) -> Result<Value> {
    let (name,slot):(String,i16)=sqlx::query_as("SELECT name,slot FROM character_recycle WHERE id=? AND deleted_at>UTC_TIMESTAMP(6)-INTERVAL 30 DAY FOR UPDATE")
        .bind(id).fetch_optional(&mut **tx).await?.ok_or_else(||bad("该记录已过期或已恢复"))?;
    let new_name = game_core::validate_name(data["name"].as_str().unwrap_or(&name)).map_err(bad)?;
    let slot = data["slot"].as_i64().unwrap_or(slot.into());
    if !(1..=6).contains(&slot) {
        return Err(bad("请选择空栏"));
    }
    sqlx::query("INSERT INTO characters(id,account,slot,name,school,level,xp,gold,x,z,revision,epoch,world_state)
        SELECT id,account,?,?,school,level,xp,gold,x,z,revision+1,epoch+1,
        IF(world_state IS NULL OR world_state='',NULL,JSON_SET(world_state,'$.profile.name',?)) FROM character_recycle WHERE id=?")
        .bind(slot).bind(&new_name).bind(&new_name).bind(id).execute(&mut **tx).await?;
    sqlx::query("DELETE FROM character_recycle WHERE id=?")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(json!({"id":id,"name":new_name,"slot":slot}))
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Audience {
    actor: Option<i64>,
    account: Option<i64>,
    actors: Vec<i64>,
    school: Option<String>,
    min_level: Option<i32>,
    max_level: Option<i32>,
    registered_from: Option<i64>,
    registered_before: Option<i64>,
    all: bool,
}
impl Audience {
    fn query<'a>(&'a self, sql: &mut QueryBuilder<'a, MySql>) -> Result<()> {
        sql.push(" FROM characters c JOIN accounts a ON c.account=a.id WHERE a.is_admin=0");
        let mut filters = 0;
        for (clause, value) in [
            (" AND c.id=", self.actor),
            (" AND c.account=", self.account),
            (" AND c.level>=", self.min_level.map(i64::from)),
            (" AND c.level<=", self.max_level.map(i64::from)),
            (" AND UNIX_TIMESTAMP(a.created_at)>=", self.registered_from),
            (" AND UNIX_TIMESTAMP(a.created_at)<", self.registered_before),
        ] {
            if let Some(n) = value {
                sql.push(clause).push_bind(n);
                filters += 1;
            }
        }
        if let Some(s) = &self.school {
            sql.push(" AND c.school=").push_bind(s);
            filters += 1;
        }
        if !self.actors.is_empty() {
            sql.push(" AND c.id IN (");
            let mut ids = sql.separated(",");
            for id in &self.actors {
                ids.push_bind(id);
            }
            sql.push(")");
            filters += 1;
        }
        if (filters == 0) != self.all {
            return Err(bad("指定筛选条件或明确全服发放"));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Task {
    kind: String,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    reward: Adjustment,
    audience: Audience,
    #[serde(default)]
    delay: u32,
    #[serde(default)]
    duration: u32,
    #[serde(default)]
    rates: Option<[u32; 3]>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    period: u32,
    #[serde(default)]
    active: u32,
}
impl Task {
    fn from(data: &Value) -> Result<Self> {
        let task: Self = crate::form(data.clone())?;
        if !matches!(
            task.kind.as_str(),
            "mail" | "notice" | "reward" | "activity" | "daily"
        ) || task.title.trim().is_empty()
            || task.title.chars().count() > 128
            || task.body.len() > 8192
            || task.delay > 31536000
            || task.duration > 31536000
        {
            return Err(bad("任务类型、内容或期限无效"));
        }
        if let Some(rates) = task.rates
            && (task.kind != "activity" || rates.iter().any(|n| !(1..=10).contains(n)))
        {
            return Err(bad("活动倍率范围为 1～10"));
        }
        if task.kind == "activity" {
            if task.rates.is_none()
                || !matches!(
                    task.scope.as_deref(),
                    None | Some("field" | "trial" | "boss")
                )
            {
                return Err(bad("请指定倍率，场景可选 field、trial 或 boss"));
            }
            if (task.period == 0) != (task.active == 0)
                || task.period > 31536000
                || task.active > task.period
            {
                return Err(bad("周期与每轮开放时间须同时设置，开放时间不能超过周期"));
            }
        } else if task.scope.is_some() || task.period != 0 || task.active != 0 {
            return Err(bad("仅倍率活动支持场景和周期"));
        }
        task.reward.validate_reward().map_err(bad)?;
        Ok(task)
    }
}
fn audience_digest(ids: Vec<i64>) -> String {
    let mut digest = Sha256::new();
    for id in ids {
        digest.update(id.to_be_bytes());
    }
    format!("{:x}", digest.finalize())
}

pub async fn summary(tx: &mut Tx<'_>, request: &Value) -> Result<Value> {
    let action = request["action"].as_str().unwrap_or_default();
    let data = &request["data"];
    let id = request["target"].as_i64().unwrap_or(0);
    let change = if matches!(action, "create" | "password") {
        let c: auth::Credentials = crate::form(data.clone())?;
        auth::validate_credentials(&c)?;
        json!({"username":c.username})
    } else {
        data.clone()
    };
    let mut preview = json!({"操作":action,"目标":id,"内容":change});
    if action == "send" {
        let t = Task::from(data)?;
        let mut q = QueryBuilder::new("SELECT c.id");
        t.audience.query(&mut q)?;
        q.push(" ORDER BY c.id");
        let ids: Vec<i64> = q.build_query_scalar().fetch_all(&mut **tx).await?;
        let n = ids.len() as i64;
        let ids = audience_digest(ids);
        if n == 0 {
            return Err(bad("没有符合条件的角色"));
        }
        preview["角色数"] = n.into();
        preview["名单校验"] = ids.into();
        preview["金币总量"] = (i128::from(n) * i128::from(t.reward.gold))
            .to_string()
            .into();
        preview["经验总量"] = (i128::from(n) * i128::from(t.reward.experience))
            .to_string()
            .into();
        preview["物品总量"] = json!(
            t.reward
                .items
                .iter()
                .map(|(item, c)| (item.name(), i64::from(*c) * n))
                .collect::<Vec<_>>()
        );
    }
    if matches!(action, "pause" | "continue" | "cancel" | "revoke") {
        let entry:Option<String>=sqlx::query_scalar("SELECT CAST(JSON_OBJECT('标题',title,'状态',status,'未领取',(SELECT COUNT(*) FROM mail_recipients WHERE task=t.id AND claimed IS NULL AND removed=0)) AS CHAR) FROM operation_tasks t WHERE t.id=? FOR UPDATE")
            .bind(id).fetch_optional(&mut **tx).await?;
        preview["任务"] = serde_json::from_str(&entry.ok_or_else(|| bad("找不到任务"))?)
            .map_err(|_| auth::unavailable())?;
    }
    if matches!(action, "maintenance" | "restart" | "shutdown" | "open") {
        let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM characters WHERE controller IS NOT NULL AND lease_until>UTC_TIMESTAMP(6)").fetch_one(&mut **tx).await?;
        preview["在线角色"] = count.into();
    }
    if action == "setting" {
        let name = data["key"].as_str().ok_or_else(|| bad("未选择设置"))?;
        let old: Option<String> = sqlx::query_scalar(
            "SELECT CAST(content AS CHAR) FROM server_settings WHERE setting=? FOR UPDATE",
        )
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?;
        preview["当前值"] = old
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or(Value::Null);
    }
    if action == "restore" {
        let old:Option<String>=sqlx::query_scalar("SELECT CAST(JSON_OBJECT('原名',name,'账号',account,'原栏位',slot,'等级',level,'金币',gold) AS CHAR) FROM character_recycle WHERE id=? AND deleted_at>UTC_TIMESTAMP(6)-INTERVAL 30 DAY FOR UPDATE")
            .bind(id).fetch_optional(&mut **tx).await?;
        preview["待恢复角色"] =
            serde_json::from_str(&old.ok_or_else(|| bad("角色已恢复或已过期"))?)
                .map_err(|_| auth::unavailable())?;
    }
    if action == "adjust" {
        let actor = Actor::load(tx, id).await?;
        let mut next = actor.saved();
        let name = adjust_saved(
            id as u64,
            &actor.name,
            &mut next,
            &crate::form(data.clone())?,
        )
        .map_err(bad)?;
        let edit: Adjustment = crate::form(data.clone())?;
        if actor.active && !edit.requires_logout() {
            preview["在线代次"] = actor.epoch.into();
            preview["执行方式"] = json!("权威模拟调整，托管将先结束，成长调整等待脱战");
        } else {
            preview["执行方式"] = json!("离线调整，在线时先安全下线并落盘，修订号变化请重新预览");
        }
        let revision = if actor.active && !edit.requires_logout() {
            0
        } else {
            actor.revision
        };
        preview["原值"] = json!([actor.name, actor.level, actor.gold, actor.xp, revision]);
        if !actor.profile.is_empty() {
            let full: Value =
                serde_json::from_str(&actor.profile).map_err(|_| bad("存档无法解析"))?;
            let profile = &full["profile"];
            preview["资产校验"] = json!(format!(
                "{:x}",
                Sha256::digest(json!([profile["progress"], profile["bag"]]).to_string())
            ));
        }
        preview["新值"] = json!([name, next.level, next.gold]);
    }
    if matches!(
        action,
        "password" | "kick" | "enable" | "disable" | "punish"
    ) {
        let (name, enabled): (String, bool) = sqlx::query_as(
            "SELECT username,enabled FROM accounts WHERE id=? AND is_admin=0 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| bad("未找到玩家账号"))?;
        if action == "password"
            && data["username"]
                .as_str()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
                != name
        {
            return Err(bad("账号与目标 ID 不匹配"));
        }
        preview["账号"] = json!([name, enabled]);
    }
    Ok(preview)
}

pub async fn operate(tx: &mut Tx<'_>, action: &str, id: i64, data: &Value) -> Result<Value> {
    match action {
        "send" => {
            let t = Task::from(data)?;
            let duration = if t.duration == 0 { 2592000 } else { t.duration };
            let res=sqlx::query("INSERT INTO operation_tasks(kind,title,body,reward,audience,start_at,end_at,status)
                VALUES(?,?,?,?,?,TIMESTAMPADD(SECOND,?,UTC_TIMESTAMP()),TIMESTAMPADD(SECOND,?,UTC_TIMESTAMP()),'pending')")
                .bind(&t.kind).bind(&t.title).bind(&t.body).bind(json!(t.reward).to_string()).bind(json!(t.audience).to_string()).bind(t.delay).bind(t.delay+duration).execute(&mut **tx).await?;
            let task = res.last_insert_id();
            if let Some(rates) = t.rates {
                sqlx::query("UPDATE operation_tasks SET rates=?,scene_scope=?,repeat_seconds=?,active_seconds=? WHERE id=?")
                    .bind(json!(rates).to_string())
                    .bind(t.scope.as_deref().unwrap_or("field")).bind(t.period).bind(t.active)
                    .bind(task)
                    .execute(&mut **tx)
                    .await?;
            }
            if t.kind == "daily" {
                sqlx::query("UPDATE operation_tasks SET recurring=1 WHERE id=?")
                    .bind(task)
                    .execute(&mut **tx)
                    .await?;
            }
            let mut q = QueryBuilder::new("INSERT INTO mail_recipients(task,actor) SELECT ");
            q.push_bind(task).push(",c.id");
            t.audience.query(&mut q)?;
            let n = q.build().execute(&mut **tx).await?.rows_affected();
            let ids =
                sqlx::query_scalar("SELECT actor FROM mail_recipients WHERE task=? ORDER BY actor")
                    .bind(task)
                    .fetch_all(&mut **tx)
                    .await?;
            Ok(json!({"task":task,"recipients":n,"digest":audience_digest(ids)}))
        }
        "pause" | "continue" | "cancel" | "revoke" => {
            let sql = match action {
                "pause" => {
                    "UPDATE operation_tasks SET status='paused' WHERE id=? AND end_at>UTC_TIMESTAMP() AND (status IN ('pending','running') OR (status='done' AND kind IN ('daily','activity')))"
                }
                "continue" => {
                    "UPDATE operation_tasks SET status='pending' WHERE id=? AND status IN ('paused','failed')"
                }
                "cancel" => {
                    "UPDATE operation_tasks SET status='cancelled' WHERE id=? AND (status IN ('pending','running','paused','failed') OR (status='done' AND kind IN ('daily','activity')))"
                }
                _ => {
                    "UPDATE mail_recipients m JOIN operation_tasks t ON m.task=t.id SET m.removed=1 WHERE (t.id=? OR t.source_task=?) AND m.claimed IS NULL AND m.removed=0"
                }
            };
            let mut query = sqlx::query(sql).bind(id);
            if action == "revoke" {
                query = query.bind(id);
            }
            let n = query.execute(&mut **tx).await?.rows_affected();
            if n == 0 {
                return Err(bad("当前任务状态不允许该操作"));
            }
            Ok(json!({"affected":n}))
        }
        "setting" => {
            let k = data["key"].as_str().ok_or_else(|| bad("未选择设置"))?;
            let v = &data["value"];
            if !match k {
                "registration" | "login" => v.is_boolean(),
                "school" => v
                    .as_object()
                    .is_some_and(|m| m.values().all(Value::is_boolean)),
                "xp" | "gold" | "drop" => v.as_u64().is_some_and(|x| (1..=10).contains(&x)),
                _ => false,
            } {
                return Err(bad("不支持的设置或取值"));
            }
            set(tx, k, v).await?;
            Ok(json!({"setting":k,"value":v}))
        }
        "maintenance" | "restart" | "shutdown" | "open" => {
            if action == "open" {
                set(tx, "maintenance", &json!(false)).await?;
                sqlx::query("DELETE FROM server_settings WHERE setting='stop'")
                    .execute(&mut **tx)
                    .await?;
            } else {
                let delay = data["delay"].as_u64().unwrap_or(60);
                if delay > 86400 {
                    return Err(bad("倒计时不能超过一天"));
                }
                let now: i64 = sqlx::query_scalar("SELECT CAST(UNIX_TIMESTAMP() AS SIGNED)")
                    .fetch_one(&mut **tx)
                    .await?;
                set(tx, "stop", &json!({"action":action,"at":now+delay as i64})).await?;
            }
            Ok(json!({"action":action}))
        }
        _ => Err(bad("不支持的操作")),
    }
}
async fn set(tx: &mut Tx<'_>, name: &str, v: &Value) -> Result<()> {
    sqlx::query("INSERT INTO server_settings(setting,content) VALUES(?,?) ON DUPLICATE KEY UPDATE content=?")
        .bind(name).bind(v.to_string()).bind(v.to_string()).execute(&mut **tx).await?;
    Ok(())
}

/// 登录时为已入选的每个角色单独投递，跨北京时间零点在线的玩家在下次查信时补齐。
pub async fn daily(tx: &mut Tx<'_>, account: i64) -> Result<()> {
    sqlx::query("INSERT INTO operation_tasks(kind,title,body,reward,audience,start_at,end_at,status,source_task,reward_day)
          SELECT 'reward',t.title,t.body,t.reward,t.audience,UTC_TIMESTAMP(),LEAST(t.end_at,DATE(UTC_TIMESTAMP()+INTERVAL 8 HOUR)+INTERVAL 16 HOUR),'done',t.id,DATE(UTC_TIMESTAMP()+INTERVAL 8 HOUR)
          FROM operation_tasks t JOIN mail_recipients m ON t.id=m.task JOIN characters c ON c.id=m.actor WHERE c.account=? AND m.removed=0 AND t.recurring=1 AND t.status IN ('running','done') AND t.start_at<=UTC_TIMESTAMP() AND t.end_at>UTC_TIMESTAMP()
          ON DUPLICATE KEY UPDATE source_task=t.id").bind(account).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO mail_recipients(task,actor,delivered)
          SELECT t.id,m.actor,UTC_TIMESTAMP(6) FROM operation_tasks t JOIN mail_recipients m ON t.source_task=m.task JOIN operation_tasks source ON source.id=t.source_task
          JOIN characters c ON c.id=m.actor WHERE c.account=? AND m.removed=0 AND source.status IN ('running','done') AND t.reward_day=DATE(UTC_TIMESTAMP()+INTERVAL 8 HOUR) AND t.end_at>UTC_TIMESTAMP()
          ON DUPLICATE KEY UPDATE actor=m.actor").bind(account).execute(&mut **tx).await?;
    Ok(())
}

pub async fn claim_all(state: &Accounts, token: &[u8], data: Value) -> Result<Value> {
    let (account, _) = state.user(token).await?;
    let actor = data["actor"].as_i64().ok_or_else(|| bad("请选择角色"))?;
    let tasks:Vec<i64>=sqlx::query_scalar("SELECT task FROM mail_recipients m JOIN operation_tasks t ON t.id=m.task JOIN characters c ON m.actor=c.id
      WHERE m.actor=? AND c.account=? AND m.delivered IS NOT NULL AND m.claimed IS NULL AND m.removed=0 AND t.recurring=0 AND t.end_at>UTC_TIMESTAMP() ORDER BY task")
      .bind(actor).bind(account).fetch_all(&state.db).await?;
    for task in &tasks {
        player(state, token, "claim", json!({"actor":actor,"task":task})).await?;
    }
    Ok(json!({"processed":tasks.len()}))
}
pub async fn player(state: &Accounts, token: &[u8], op: &str, data: Value) -> Result<Value> {
    let (user, _) = state.user(token).await?;
    let actor = data["actor"].as_i64().ok_or_else(|| bad("请选择角色"))?;
    let mut tx = state.db.begin().await?;
    let valid: Option<i64> =
        sqlx::query_scalar("SELECT id FROM characters WHERE id=? AND account=? FOR UPDATE")
            .bind(actor)
            .bind(user)
            .fetch_optional(&mut *tx)
            .await?;
    if valid.is_none() {
        return Err(bad("请选择自己的角色"));
    }
    if op == "inbox" {
        daily(&mut tx, user).await?;
    }
    let task = data["task"].as_i64().unwrap_or(0);
    if op == "inbox" || op == "activities" {
        let rows:Vec<String>=sqlx::query_scalar("SELECT CAST(JSON_OBJECT('id',t.id,'kind',kind,'title',title,'body',body,'reward',reward,'rates',rates,'scope',scene_scope,'period',repeat_seconds,'active',active_seconds,'expires',end_at,'claimed',m.claimed,'read',m.seen) AS CHAR)
            FROM mail_recipients m JOIN operation_tasks t ON m.task=t.id WHERE m.actor=? AND delivered IS NOT NULL AND removed=0 AND t.end_at>UTC_TIMESTAMP() AND t.recurring=0
            AND (?=0 OR t.id<?) AND (?='inbox' OR kind='activity') ORDER BY t.id DESC LIMIT 30")
            .bind(actor).bind(task).bind(task).bind(op).fetch_all(&mut *tx).await?;
        tx.commit().await?;
        return Ok(json!(
            rows.into_iter()
                .filter_map(|s| serde_json::from_str::<Value>(&s).ok())
                .collect::<Vec<_>>()
        ));
    }
    let (raw,claimed):(String,bool)=sqlx::query_as("SELECT CAST(t.reward AS CHAR),m.claimed IS NOT NULL FROM mail_recipients m JOIN operation_tasks t ON t.id=m.task
        WHERE m.task=? AND m.actor=? AND delivered IS NOT NULL AND removed=0 AND t.recurring=0 AND end_at>UTC_TIMESTAMP() FOR UPDATE")
        .bind(task).bind(actor).fetch_optional(&mut *tx).await?.ok_or_else(||bad("邮件不存在或已过期"))?;
    let reward: Adjustment = serde_json::from_str(&raw).map_err(|_| auth::unavailable())?;
    reward.validate_reward().map_err(bad)?;
    if op == "discard" && !claimed && reward.has_reward() {
        return Err(bad("请先领取附件"));
    }
    if op == "claim" && !claimed && reward.has_reward() {
        adjust(&mut tx, actor, None, reward).await?;
    }
    sqlx::query("UPDATE mail_recipients SET seen=COALESCE(seen,UTC_TIMESTAMP(6)),claimed=IF(?,COALESCE(claimed,UTC_TIMESTAMP(6)),claimed),removed=? WHERE actor=? AND task=?")
        .bind(op=="claim").bind(op=="discard").bind(actor).bind(task).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(json!({"task":task,"success":true}))
}

pub async fn scheduler(
    state: Accounts,
    mut closing: watch::Receiver<bool>,
    stop: Arc<watch::Sender<bool>>,
    restart: Arc<std::sync::atomic::AtomicBool>,
) {
    let mut counter = 0;
    let mut machine = crate::metrics::Machine::default();
    loop {
        tokio::select! {
            _=closing.changed()=>break,
            _=tokio::time::sleep(Duration::from_secs(1))=>()
        }
        machine.sample(&state.db);
        match step(&state, counter, &restart).await {
            Ok(true) => {
                let _ = stop.send(true);
                break;
            }
            Ok(false) => (),
            Err(e) => eprintln!("运营调度失败 {}", e.1),
        }
        counter = (counter + 1) % 3600;
    }
}
type Notice = (Arc<[i64]>, Arc<str>);
async fn deliver(tx: &mut Tx<'_>, id: i64) -> Result<Option<Notice>> {
    let mut notice = None;
    let actors:Vec<i64>=sqlx::query_scalar("SELECT actor FROM mail_recipients WHERE task=? AND delivered IS NULL AND removed=0 ORDER BY actor LIMIT 500 FOR UPDATE").bind(id).fetch_all(&mut **tx).await?;
    if !actors.is_empty() {
        let message:String=sqlx::query_scalar("SELECT IF(kind='notice',CONCAT(title,'  ',LEFT(body,160)),CONCAT('新邮件 · ',title,'  请在角色名册按 M 查收')) FROM operation_tasks WHERE id=?").bind(id).fetch_one(&mut **tx).await?;
        notice = Some((actors.into(), message.into()));
    }
    let updated=sqlx::query("UPDATE mail_recipients SET delivered=UTC_TIMESTAMP(6) WHERE task=? AND delivered IS NULL AND removed=0 ORDER BY actor LIMIT 500")
            .bind(id).execute(&mut **tx).await?.rows_affected();
    sqlx::query("UPDATE operation_tasks SET status=? WHERE id=?")
        .bind(if updated < 500 { "done" } else { "running" })
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(notice)
}

async fn step(
    state: &Accounts,
    tick: u32,
    restart: &std::sync::atomic::AtomicBool,
) -> Result<bool> {
    let mut tx = state.db.begin().await?;
    let action:Option<String>=sqlx::query_scalar("SELECT CAST(content->>'$.action' AS CHAR) FROM server_settings WHERE setting='stop' AND CAST(content->>'$.at' AS SIGNED)<=UNIX_TIMESTAMP() FOR UPDATE").fetch_optional(&mut *tx).await?;
    if let Some(a) = action {
        sqlx::query("DELETE FROM server_settings WHERE setting='stop'")
            .execute(&mut *tx)
            .await?;
        if a != "restart" {
            set(&mut tx, "maintenance", &json!(true)).await?
        }
        tx.commit().await?;
        if a == "maintenance" {
            state.disconnect(None);
        }
        restart.store(a == "restart", std::sync::atomic::Ordering::Release);
        return Ok(a != "maintenance");
    }
    let task:Option<i64>=sqlx::query_scalar("SELECT id FROM operation_tasks WHERE status IN ('pending','running') AND start_at<=UTC_TIMESTAMP() AND end_at>UTC_TIMESTAMP() ORDER BY start_at,id LIMIT 1 FOR UPDATE")
        .fetch_optional(&mut *tx).await?;
    if let Some(id) = task {
        match deliver(&mut tx, id).await {
            Ok(notice) => {
                tx.commit().await?;
                if let Some(message) = notice {
                    let _ = state.world.notices.send(message);
                }
            }
            Err(e) => {
                // 整批在同一事务中，重试只会选取尚未投递的角色。
                tx.rollback().await?;
                sqlx::query("UPDATE operation_tasks SET status='failed' WHERE id=? AND status IN ('pending','running')")
                    .bind(id).execute(&state.db).await?;
                eprintln!("投递任务 {id} 暂停，等待重试 {}", e.1);
            }
        }
    } else {
        tx.commit().await?;
    }
    sync_rules(state).await?;
    if tick.is_multiple_of(60) {
        let metrics = crate::metrics::snapshot();
        let values: serde_json::Map<String, Value> = metrics
            .iter()
            .filter_map(|v| Some((v["name"].as_str()?.to_owned(), v["p95"].clone())))
            .collect();
        sqlx::query("INSERT IGNORE INTO server_metrics(sampled,online_count,payload)
          SELECT FROM_UNIXTIME(FLOOR(UNIX_TIMESTAMP()/60)*60),COUNT(IF(controller IS NOT NULL AND lease_until>UTC_TIMESTAMP(6),1,NULL)),
             JSON_OBJECT('p95',CAST(? AS JSON),'gold',COALESCE(SUM(gold),0),
             'active',(SELECT COUNT(*) FROM accounts WHERE is_admin=0 AND last_login>=DATE(UTC_TIMESTAMP()+INTERVAL 8 HOUR)-INTERVAL 8 HOUR))
          FROM characters").bind(Value::Object(values).to_string()).execute(&state.db).await?;
    }
    if tick == 0 {
        for query in [
            "UPDATE operation_tasks SET status='expired' WHERE end_at<=UTC_TIMESTAMP() AND status NOT IN ('expired','cancelled') LIMIT 1000",
            "DELETE FROM admin_connections WHERE opened<UTC_TIMESTAMP()-INTERVAL 90 DAY LIMIT 1000",
            "DELETE FROM character_recycle WHERE deleted_at<UTC_TIMESTAMP()-INTERVAL 30 DAY LIMIT 500",
            "DELETE FROM server_metrics WHERE sampled<UTC_TIMESTAMP()-INTERVAL 30 DAY LIMIT 1500",
            "DELETE FROM mail_recipients WHERE task IN (SELECT id FROM operation_tasks WHERE end_at<UTC_TIMESTAMP()) LIMIT 2000",
        ] {
            sqlx::query(query).execute(&state.db).await?;
        }
    }
    Ok(false)
}

pub async fn sync_rules(state: &Accounts) -> Result<()> {
    let mut rules = swordman_simulation::Rules::default();
    let settings:Vec<(String,i64)>=sqlx::query_as("SELECT setting,CAST(content AS SIGNED) FROM server_settings WHERE setting IN ('xp','gold','drop')").fetch_all(&state.db).await?;
    for (key, value) in settings {
        let idx = match key.as_str() {
            "xp" => 0,
            "gold" => 1,
            _ => 2,
        };
        rules.base[idx] = value as u32;
    }
    let campaign:Vec<(i64,String,String)>=sqlx::query_as("SELECT c.id,CAST(t.rates AS CHAR),t.scene_scope FROM operation_tasks t JOIN mail_recipients m ON m.task=t.id JOIN characters c ON c.id=m.actor
        WHERE t.rates IS NOT NULL AND t.status IN ('running','done') AND t.start_at<=UTC_TIMESTAMP() AND t.end_at>UTC_TIMESTAMP()
        AND (t.repeat_seconds=0 OR MOD(TIMESTAMPDIFF(SECOND,t.start_at,UTC_TIMESTAMP()),NULLIF(t.repeat_seconds,0))<t.active_seconds)
        AND m.removed=0 AND (c.controller IS NOT NULL OR c.hosted_until>UTC_TIMESTAMP())")
        .fetch_all(&state.db).await?;
    for (actor, data, scope) in campaign {
        let bonus: [u32; 3] = serde_json::from_str(&data).map_err(|_| auth::unavailable())?;
        let table = match scope.as_str() {
            "boss" => &mut rules.bosses,
            "trial" => &mut rules.trials,
            _ => &mut rules.bonuses,
        };
        let rates = table.entry(actor as u64).or_default();
        for (n, v) in rates.iter_mut().zip(bonus) {
            *n = (*n).max(v);
        }
    }
    let limits:Vec<(i64,Option<i64>,String,String)>=sqlx::query_as("SELECT account,actor,kind,CONCAT('操作受限 · ',reason,' · ',IFNULL(CONCAT(TIMESTAMPDIFF(SECOND,UTC_TIMESTAMP(),until_at),' 秒后解除'),'永久')) FROM punishments
        WHERE revoked=0 AND (until_at IS NULL OR until_at>UTC_TIMESTAMP())").fetch_all(&state.db).await?;
    for (account, actor, kind, message) in limits {
        rules.limits.entry(account as u64).or_default().push((
            actor.map(|v| v as u64),
            kind,
            message,
        ));
    }
    state.world.operations.update(rules);
    let countdown:Option<i64>=sqlx::query_scalar("SELECT CAST(content->>'$.at' AS SIGNED)-CAST(UNIX_TIMESTAMP() AS SIGNED) FROM server_settings WHERE setting='stop'").fetch_optional(&state.db).await?;
    if let Some(n) = countdown
        && (n % 60 == 0 || matches!(n, 30 | 10 | 1..=5))
    {
        let _ = state.world.notices.send((
            Arc::from([]),
            format!("服务器将在 {n} 秒后暂停服务，请及时下线").into(),
        ));
    }
    Ok(())
}

/// 仅由管理连接构造。回执随角色钱包和经济流水使用同一数据库事务。
pub struct LiveEdit {
    pub actor: u64,
    pub epoch: u32,
    pub saved: Save,
    pub edit: Adjustment,
    pub reply: tokio::sync::oneshot::Sender<Result<Value>>,
    key: String,
    connection: String,
    reason: String,
    pub outcome: Value,
}
impl LiveEdit {
    pub async fn record(&self, tx: &mut Tx<'_>) -> std::result::Result<(), sqlx::Error> {
        // 检查点可能合并了同帧的拾取或任务。仅在变化可完全归因于本次操作时允许撤销。
        let (name, revision, profile): (String, i64, String) =
            sqlx::query_as("SELECT name,revision,world_state FROM characters WHERE id=?")
                .bind(self.actor)
                .fetch_one(&mut **tx)
                .await?;
        let mut expected = self.saved.clone();
        if adjust_saved(self.actor, &name, &mut expected, &self.edit).is_ok()
            && let (Ok(saved), Ok(mut current), Ok(after)) = (
                serde_json::from_str::<Value>(&self.saved.profile),
                serde_json::from_str::<Value>(&profile),
                serde_json::from_str::<Value>(&expected.profile),
            )
            && ["bag", "progress"]
                .iter()
                .all(|k| current["profile"][*k] == after["profile"][*k])
        {
            for k in ["bag", "progress"] {
                current["profile"][k] = saved["profile"][k].clone();
            }
            let mut prior = self.saved.clone();
            prior.profile = current.to_string();
            let old = json!({"name":name,"save":prior});
            sqlx::query("INSERT INTO admin_snapshots(operation_id,actor,old_state,new_revision) VALUES(?,?,?,?)")
                .bind(&self.key).bind(self.actor).bind(old.to_string()).bind(revision).execute(&mut **tx).await?;
        }
        sqlx::query("INSERT INTO admin_operations(operation_id,connection_id,action,target,reason,request_hash,outcome) VALUES(?,?,'adjust',?,?,?,?)")
            .bind(&self.key).bind(&self.connection).bind(self.actor).bind(&self.reason)
            .bind(auth::digest(&self.outcome["before"].to_string())).bind(self.outcome.to_string()).execute(&mut **tx).await?;
        Ok(())
    }
}
pub async fn live(
    state: &Accounts,
    key: &str,
    connection: &str,
    request: &Value,
    before: Value,
) -> Result<Value> {
    let actor = request["target"].as_i64().ok_or_else(|| bad("目标无效"))?;
    let mut tx = state.db.begin().await?;
    if summary(&mut tx, request).await? != before {
        return Err(bad("角色状态已变化，请重新确认"));
    }
    let role = Actor::load(&mut tx, actor).await?;
    tx.rollback().await?;
    let (reply, result) = tokio::sync::oneshot::channel();
    let task = LiveEdit {
        actor: actor as u64,
        epoch: role.epoch as u32,
        saved: role.saved(),
        edit: crate::form(request["data"].clone())?,
        reply,
        key: key.to_owned(),
        connection: connection.to_owned(),
        reason: request["reason"].as_str().unwrap_or_default().into(),
        outcome: json!({"key":key,"action":"adjust","before":before,"result":{"id":actor,"online":true}}),
    };
    state.world.queue_edit(task)?;
    tokio::time::timeout(Duration::from_secs(8), result)
        .await
        .map_err(|_| bad(format!("等待脱战或落盘超时，核对操作编号 {key}")))?
        .map_err(|_| auth::unavailable())?
}
