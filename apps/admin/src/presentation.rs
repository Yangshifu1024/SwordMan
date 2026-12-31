//! 管理协议字段只在显示时本地化。原始值用于预览、提交和导出。
use super::*;

pub fn caption(k: &str) -> &str {
    match k {
        "n" => "样本",
        "min_level" => "最低等级",
        "max_level" => "最高等级",
        "registered_from" => "注册起始秒",
        "registered_before" => "注册截止秒",
        "all" => "全服",
        "life" => "气血",
        "inn" => "客栈",
        "region" => "区域",
        "city" => "城市",
        "prestige" => "声望",
        "prestige_xp" => "声望经验",
        "qigong" => "气功",
        "slots" => "背包",
        "active_quests" => "进行中任务",
        "id" => "ID",
        "p50" => "P50",
        "p95" => "P95",
        "p99" => "P99",
        "state" => "角色存档",
        "key" => "操作编号",
        "action" => "操作",
        "before" => "执行前",
        "result" => "执行结果",
        "login" => "上次登录",
        "xp" => "经验",
        "experience" => "经验",
        "items" => "物品",
        "level" => "等级",
        "enhance" => "武器强化",
        "target" => "目标",
        "success" => "成功",
        "recipients" => "收件角色数",
        "affected" => "影响条数",
        "task" => "任务编号",
        "reason" => "原因",
        "delay" => "倒计时（秒）",
        "server" => "服务器",
        "value" => "值",
        "kind" => "类型",
        "title" => "标题",
        "body" => "正文",
        "duration" => "有效秒数",
        "reward" => "奖励",
        "audience" => "收件范围",
        "actors" => "角色名单",
        "account" => "账号编号",
        "rates" => "经验 / 金币 / 物品倍率",
        "scope" => "场景",
        "period" => "循环周期",
        "active" => "每轮开放秒数",
        "seconds" => "持续秒数",
        "actor" => "角色编号",
        "line" => "分线",
        "rename" => "新名号",
        "respec" => "洗点",
        "reset_quests" => "重置任务",
        "recall" => "传送回城",
        "field" => "野外",
        "boss" => "首领",
        "trial" => "秘境",
        _ => title(k),
    }
}
pub fn delivery(op: &str) -> bool {
    matches!(op, "mail" | "notice" | "daily" | "activity" | "reward")
}
pub fn row_id(v: &Value) -> String {
    ["id", "ID", "操作编号", "连接"]
        .iter()
        .find_map(|k| (!v[k].is_null()).then(|| text(&v[k])))
        .unwrap_or_default()
}
pub fn row_name(v: &Value) -> String {
    [
        "name", "名号", "标题", "username", "指令", "设置", "账号", "类型",
    ]
    .iter()
    .find_map(|k| (!v[k].is_null()).then(|| display(k, &v[k])))
    .unwrap_or_default()
}
pub fn label(code: &str) -> &str {
    match code {
        "Town" => "城镇",
        "Field" => "野外",
        "Trial" => "秘境",
        "Boss" => "首领",
        "Umbrella" => "伞客",
        "Archer" => "弓手",
        "Swordsman" => "剑客",
        "Embroiderer" => "绣娘",
        "login" => "允许登录",
        "registration" => "开放注册",
        "school" => "职业开放",
        "xp" => "经验倍率",
        "gold" => "金币倍率",
        "drop" => "掉落倍率",
        "stop" => "服务倒计时",
        "pending" => "待执行",
        "running" => "执行中",
        "done" => "已投递",
        "paused" => "已暂停",
        "failed" => "失败",
        "expired" => "已过期",
        "cancelled" => "已取消",
        "ban" => "封禁",
        "mute" => "全频道禁言",
        "mute_world" => "世界禁言",
        "mute_team" => "队伍禁言",
        "mute_guild" => "公会禁言",
        "mute_private" => "私信禁言",
        "mute_near" => "附近禁言",
        "trade" => "限制交易",
        "host" => "限制托管",
        "adjust" => "调整角色",
        "send" => "运营投递",
        "maintenance" => "维护",
        "field" => "野外",
        "trial" => "秘境",
        "boss" => "首领",
        _ => (2..=12)
            .flat_map(actions)
            .find(|(_, op)| *op == code)
            .map(|a| a.0)
            .unwrap_or(code),
    }
}
pub fn display(k: &str, v: &Value) -> String {
    if let Some(b) = v.as_bool() {
        return match k {
            "online" => {
                if b {
                    "在线"
                } else {
                    "离线"
                }
            }
            "enabled" => {
                if b {
                    "启用"
                } else {
                    "停用"
                }
            }
            _ => {
                if b {
                    "是"
                } else {
                    "否"
                }
            }
        }
        .into();
    }
    if k == "断开" && v.is_null() {
        return "连接中".into();
    }
    if k == "已解除" {
        return if v == 1 { "已解除" } else { "未解除" }.into();
    }
    if k == "截止" && v.is_null() {
        return "永久".into();
    }
    let raw = text(v);
    if matches!(
        k,
        "时间" | "开始" | "结束" | "断开" | "截止" | "删除时间" | "at" | "login" | "updated"
    ) && let Ok(t) =
        chrono::NaiveDateTime::parse_from_str(&raw.replace('T', " "), "%Y-%m-%d %H:%M:%S%.f")
            .or_else(|_| chrono::NaiveDateTime::parse_from_str(&raw, "%Y-%m-%dT%H:%M:%SZ"))
        && let Some(local) = t.checked_add_signed(chrono::Duration::hours(8))
    {
        return local.format("%Y-%m-%d %H:%M:%S").to_string();
    }

    match k {
        "school" | "场景" | "职业" | "类型" | "设置" | "状态" | "范围" | "操作" | "指令"
        | "action" | "kind" | "scope" => label(&raw).to_owned(),
        "X" | "Z" => v.as_f64().map(|x| format!("{x:.1}")).unwrap_or(raw),
        _ => raw,
    }
}
pub fn ledger(row: &mut Value) {
    let Some(event) = row["event"].as_str() else {
        return;
    };
    let Some((source, rest)) = event.split_once(" 金币 ") else {
        return;
    };
    let Some(id) = source
        .rsplit_once('#')
        .or_else(|| source.rsplit_once("角色"))
        .and_then(|(_, id)| id.parse::<i64>().ok())
    else {
        return;
    };
    let (delta, balance) = if let Some((delta, total)) = rest.split_once("，余额 ") {
        (delta, total.parse::<i64>().ok())
    } else if let Some((_, after)) = rest.split_once(" → ")
        && let Some((total, delta)) = after.split_once(" (")
    {
        (delta.trim_end_matches(')'), total.parse::<i64>().ok())
    } else {
        (rest, None)
    };
    let Ok(amount) = delta.parse::<i64>() else {
        return;
    };
    row["角色"] = id.into();
    row["变动"] = amount.into();
    row["余额"] = json!(balance);
    row["方向"] = if amount > 0 {
        "流入"
    } else if amount < 0 {
        "流出"
    } else {
        "无变动"
    }
    .into();
}
pub fn flows(rows: &[Value]) -> [i128; 4] {
    let (mut incoming, mut outgoing) = (0, 0);
    for v in rows
        .iter()
        .filter_map(|r| r["变动"].as_i64())
        .map(i128::from)
    {
        incoming += v.max(0);
        outgoing -= v.min(0);
    }
    [incoming, outgoing, incoming - outgoing, rows.len() as i128]
}
pub fn stop(rows: &[Value]) -> Option<u64> {
    rows.iter().find(|r| r["设置"] == "stop")?["当前值"]["at"].as_u64()
}
pub fn offers(tab: usize, r: &Value) -> Vec<(&'static str, &'static str)> {
    if tab == 5 && r["类型"] == "玩家" {
        return vec![("传送回城", "recall")];
    }
    actions(tab)
        .iter()
        .copied()
        .filter(|(_, op)| match *op {
            "create" | "setting" | "maintenance" | "restart" | "shutdown" | "open" => false,
            "enable" => r["enabled"] == false,
            "disable" => r["enabled"] == true,
            "lift" => r["已解除"] != 1 && r["已解除"] != true,
            "undo" => r["指令"] == "adjust" && !r["操作编号"].is_null(),
            "pause" | "cancel" => {
                matches!(r["状态"].as_str(), Some("running" | "pending"))
                    || (r["状态"] == "done"
                        && matches!(r["类型"].as_str(), Some("activity" | "daily")))
                    || (*op == "cancel" && matches!(r["状态"].as_str(), Some("paused" | "failed")))
            }
            "continue" => matches!(r["状态"].as_str(), Some("failed" | "paused")),
            "revoke" => {
                r["类型"] != "activity"
                    && r["类型"] != "notice"
                    && r["投递"].as_u64() > r["领取"].as_u64()
            }
            op => !delivery(op),
        })
        .collect()
}
pub fn columns(tab: usize, connections: bool) -> &'static [&'static str] {
    match tab {
        1 | 2 => &["username", "id", "enabled", "roles", "online", "login"],
        3 | 4 => &[
            "name", "id", "school", "level", "gold", "online", "username",
        ],
        5 => &["名号", "类型", "气血", "上限", "场景", "X", "Z"],
        6 => &["at", "方向", "角色", "变动", "余额", "event"],
        7 => &["标题", "类型", "状态", "投递", "阅读", "领取", "开始"],
        8 => &["name", "n", "p50", "p95", "p99"],
        9 if connections => &["连接", "开始", "断开"],
        9 => &["时间", "指令", "目标", "原因", "操作编号"],
        10 => &["账号", "角色", "类型", "原因", "截止", "已解除"],
        11 => &["名号", "账号", "职业", "等级", "栏位", "删除时间"],
        _ => &["设置", "当前值"],
    }
}
pub const SCHOOLS: [&str; 4] = ["Swordsman", "Archer", "Umbrella", "Embroiderer"];
pub fn audience(mode: usize, input: &str, conditions: &[String]) -> Result<String, String> {
    match mode {
        0 => {
            forms::actor_list(input)?;
            Ok(input.into())
        }
        1 => Ok(format!(
            "account:{}",
            input
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|id| *id > 0)
                .ok_or("请输入正整数账号 ID")?
        )),
        2 => {
            let mut filter = json!({});
            for (key, v) in [
                "school",
                "min_level",
                "max_level",
                "registered_from",
                "registered_before",
            ]
            .into_iter()
            .zip(conditions)
            {
                let v = v.trim();
                if v.is_empty() {
                    continue;
                }
                filter[key] = match key {
                    "school" => {
                        if !SCHOOLS.contains(&v) {
                            return Err("请点选职业".into());
                        }
                        json!(v)
                    }
                    "min_level" | "max_level" => json!(
                        v.parse::<u32>()
                            .ok()
                            .filter(|n| (1..=200).contains(n))
                            .ok_or("等级范围为 1～200")?
                    ),
                    _ => {
                        let date = chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
                            .map_err(|_| "注册日期格式为 YYYY-MM-DD")?;
                        json!(date.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp() - 28800)
                    }
                }
            }
            if filter == json!({}) {
                return Err("请至少指定一个筛选条件".into());
            }
            if let (Some(a), Some(b)) = (filter["min_level"].as_i64(), filter["max_level"].as_i64())
                && a > b
            {
                return Err("最低等级不能超过最高等级".into());
            }
            if let (Some(a), Some(b)) = (
                filter["registered_from"].as_i64(),
                filter["registered_before"].as_i64(),
            ) && a >= b
            {
                return Err("注册截止日必须晚于起始日".into());
            }
            Ok(filter.to_string())
        }
        3 => Ok("all".into()),
        _ => Err("请选择范围".into()),
    }
}
#[cfg(test)]
mod tests;
