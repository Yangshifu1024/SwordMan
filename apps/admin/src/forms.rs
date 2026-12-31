use serde_json::{Value, json};

pub const PAGES: [&str; 13] = [
    "服务器",
    "数据总览",
    "玩家账号",
    "角色名册",
    "在线玩家",
    "世界地图",
    "经济流水",
    "运营中心",
    "性能监控",
    "操作审计",
    "处罚管理",
    "角色回收站",
    "系统设置",
];
pub const FIELDS: [&str; 7] = [
    "服务器名称",
    "SSH 主机  ·  留空直连本机",
    "SSH 端口",
    "SSH 用户",
    "私钥路径  ·  可使用 Agent",
    "OpenSSH 用户证书  ·  可选",
    "管理端口",
];
pub fn actions(page: usize) -> &'static [(&'static str, &'static str)] {
    match page {
        2 => &[
            ("发放账号", "create"),
            ("重置密码", "password"),
            ("停用", "disable"),
            ("启用", "enable"),
            ("踢下线", "kick"),
            ("处罚", "punish"),
        ],
        3 | 4 => &[
            ("角色详情", "detail"),
            ("增减金币", "gold"),
            ("增加经验", "xp"),
            ("调整等级", "level"),
            ("增减物品", "item"),
            ("武器强化", "enhance"),
            ("洗点", "respec"),
            ("改名", "rename"),
            ("重置任务", "reset_quests"),
            ("传送回城", "recall"),
        ],
        5 => &[
            ("生成无奖副本", "spawn"),
            ("追加有奖场次", "extra_spawn"),
            ("清理目标", "despawn"),
            ("刷新目标", "refresh_mob"),
        ],
        7 => &[
            ("发邮件", "mail"),
            ("发补偿", "reward"),
            ("发布公告", "notice"),
            ("新建活动", "activity"),
            ("每日奖励", "daily"),
            ("暂停", "pause"),
            ("继续或重试", "continue"),
            ("取消任务", "cancel"),
            ("撤回未领", "revoke"),
        ],
        9 => &[("撤销角色变更", "undo")],
        10 => &[("解除处罚", "lift")],
        11 => &[("恢复角色", "restore")],
        12 => &[
            ("设置参数", "setting"),
            ("进入维护", "maintenance"),
            ("开放服务", "open"),
            ("重启", "restart"),
            ("停服", "shutdown"),
        ],
        _ => &[],
    }
}
pub fn labels(action: &str) -> &'static [&'static str] {
    match action {
        "create" | "password" => &["账号", "密码（12～128 字）"],
        "item" => &["物品代码（Sand / Cake / Fang 等）", "数量，负数回收"],
        "gold" => &["金币变动，负数扣除"],
        "xp" => &["增加经验"],
        "enhance" => &["强化等级 0～100"],
        "level" => &["角色等级 1～200"],
        "rename" => &["新名号"],
        "restore" => &["新名号（可选）", "空栏 1～6（可选）"],
        "punish" => &[
            "ban / mute / mute_频道 / trade / host",
            "秒数，0 永久",
            "角色 ID（可选）",
        ],
        "setting" => &[
            "设置 login / registration / xp / gold / drop / school",
            "值 true / false / 倍率 / 职业开关对象",
        ],
        "maintenance" | "restart" | "shutdown" => &["倒计时秒数"],
        "undo" => &["原操作编号"],
        "spawn" | "extra_spawn" | "despawn" | "refresh_mob" => &["目标分线"],
        "activity" => &[
            "活动名称",
            "活动说明",
            "请按所选范围填写编号",
            "经验倍率 1～10",
            "金币倍率 1～10",
            "物品倍率 1～10",
            "延迟秒数",
            "总有效期秒数",
            "场景 field 野外 / trial 秘境 / boss 首领",
            "循环周期秒数，0 不重复",
            "每轮开放秒数",
        ],
        "notice" | "daily" | "mail" | "reward" => &[
            "标题",
            "正文",
            "请按所选范围填写编号",
            "金币",
            "经验",
            "物品代码",
            "数量",
            "延迟秒数",
            "有效期秒数",
        ],
        _ => &[],
    }
}
/// UTF-8 单列 ID 文件。整份验证，跳过空白，错误行不能静默丢失。
pub fn actor_list(source: &str) -> Result<Vec<i64>, String> {
    let mut ids = std::collections::BTreeSet::new();
    for part in source
        .trim_start_matches('\u{feff}')
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '，'))
    {
        if part.is_empty() {
            continue;
        }
        let id = part
            .trim_matches('"')
            .parse::<i64>()
            .ok()
            .filter(|v| *v > 0)
            .ok_or("名单仅支持正整数角色 ID")?;
        ids.insert(id);
        if ids.len() > 5000 {
            return Err("单次最多导入 5000 个角色 ID".into());
        }
    }
    if ids.is_empty() {
        return Err("请填写发放范围或导入角色 ID".into());
    }
    Ok(ids.into_iter().collect())
}
pub fn import_list(path: &std::path::Path) -> Result<Vec<i64>, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 128 * 1024)
    {
        return Err("请选择 128 KiB 以内的 UTF-8 文本".into());
    }
    let mut content = String::new();
    file.take(128 * 1024 + 1)
        .read_to_string(&mut content)
        .map_err(|_| "读取名单失败，请使用 UTF-8 文本")?;
    if content.len() > 128 * 1024 {
        return Err("名单超出大小限制".into());
    }
    actor_list(&content)
}
pub fn request(
    action: &str,
    target: &str,
    fields: &[String],
    reason: &str,
) -> Result<Value, String> {
    let val = |i: usize| fields.get(i).map(|s| s.trim()).unwrap_or("");
    let number = |i: usize, default: i64| {
        if val(i).is_empty() {
            Ok(default)
        } else {
            val(i).parse().map_err(|_| "请输入整数")
        }
    };
    let mut op = action;
    let data = match action {
        "create" | "password" => json!({"username":val(0),"password":fields[1]}),
        "gold" | "xp" | "level" | "enhance" => {
            op = "adjust";
            let field = if action == "xp" { "experience" } else { action };
            json!({(field):val(0).parse::<i64>().map_err(|_|"请填写数值")?})
        }
        "respec" | "reset_quests" | "recall" => {
            op = "adjust";
            json!({(action):true})
        }
        "rename" => {
            op = "adjust";
            json!({"rename":val(0)})
        }
        "item" => {
            op = "adjust";
            json!({"items":[[val(0),number(1,0)?]]})
        }
        "spawn" | "extra_spawn" | "despawn" | "refresh_mob" => json!({"line":number(0,0)?}),
        "undo" => json!({"key":val(0)}),
        "restore" => {
            let mut v = json!({});
            if !val(0).is_empty() {
                v["name"] = val(0).into()
            }
            if !val(1).is_empty() {
                v["slot"] = number(1, 0)?.into()
            }
            v
        }
        "punish" => {
            let mut v = json!({"kind":val(0),"seconds":number(1,0)?});
            if !val(2).is_empty() {
                v["actor"] = number(2, 0)?.into()
            }
            v
        }
        "setting" => {
            json!({"key":val(0),"value":serde_json::from_str::<Value>(val(1)).map_err(|_|"设置值格式错误")?})
        }
        "maintenance" | "restart" | "shutdown" => json!({"delay":number(0,60)?}),
        "mail" | "reward" | "notice" | "activity" | "daily" => {
            op = "send";
            let audience = if val(2) == "all" {
                json!({"all":true})
            } else if let Some(id) = val(2).strip_prefix("account:") {
                json!({"account":id.parse::<i64>().map_err(|_|"账号编号错误")?})
            } else if val(2).starts_with('{') {
                serde_json::from_str(val(2)).map_err(|_| "筛选条件错误")?
            } else {
                json!({"actors":actor_list(val(2))?})
            };
            if action == "activity" {
                json!({"kind":action,"title":val(0),"body":val(1),"audience":audience,"rates":[number(3,1)?,number(4,1)?,number(5,1)?],"delay":number(6,0)?,"duration":number(7,3600)?,"scope":if val(8).is_empty(){"field"}else{val(8)},"period":number(9,0)?,"active":number(10,0)?})
            } else {
                let items = if val(5).is_empty() {
                    json!([])
                } else {
                    json!([[val(5), number(6, 1)?]])
                };
                json!({"kind":action,"title":val(0),"body":val(1),"audience":audience,"reward":{"gold":number(3,0)?,"experience":number(4,0)?,"items":items},"delay":number(7,0)?,"duration":number(8,0)?})
            }
        }
        _ => json!({}),
    };
    let target = if matches!(
        op,
        "send" | "create" | "setting" | "maintenance" | "open" | "restart" | "shutdown" | "undo"
    ) {
        0
    } else {
        target
            .parse::<i64>()
            .map_err(|_| "请先选中一行或填写目标 ID")?
    };
    Ok(json!({"op":"preview","action":op,"target":target,"data":data,"reason":reason}))
}

pub fn text(v: &Value) -> String {
    if v.is_null() {
        "—".into()
    } else if let Some(s) = v.as_str() {
        s.to_string()
    } else {
        v.to_string()
    }
}
pub fn title(f: &str) -> &str {
    match f {
        "username" => "账号",
        "enabled" => "启用",
        "name" => "名称",
        "online" => "在线",
        "school" => "职业",
        "gold" => "金币",
        "level" => "等级",
        "slot" => "栏位",
        "revision" => "修订",
        "roles" => "角色数",
        "login" => "上次登录",
        "created" => "创建日期",
        "updated" => "最后更新",
        "event" => "事件",
        "at" => "时间",
        "operator" => "操作者",
        "target" => "目标",
        other => other,
    }
}
pub fn csv(rows: &[Value]) -> String {
    let keys = rows
        .iter()
        .filter_map(Value::as_object)
        .flat_map(|o| o.keys())
        .collect::<std::collections::BTreeSet<_>>();
    if keys.is_empty() {
        return String::new();
    };
    let cell = |s: &str| {
        let guard = if s.trim_start().starts_with(['=', '+', '-', '@']) {
            "'"
        } else {
            ""
        };
        format!("\"{guard}{}\"", s.replace('"', "\"\""))
    };
    let mut out = "\u{feff}".to_string()
        + &keys
            .iter()
            .map(|k| cell(title(k)))
            .collect::<Vec<_>>()
            .join(",");
    for row in rows {
        out.push_str("\r\n");
        out.push_str(
            &keys
                .iter()
                .map(|k| cell(&text(&row[*k])))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    out
}

#[cfg(test)]
mod tests;
