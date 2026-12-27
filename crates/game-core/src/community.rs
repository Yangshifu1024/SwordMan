//! Stable character ids own relationships. Clients receive only their own roster.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
type Id = u64;
type Set = BTreeSet<Id>;
#[derive(Clone, Serialize, Deserialize, Debug)]
pub enum Action {
    Request,
    Accept,
    Decline,
    Remove,
    Block,
    Found,
    Apply,
    Approve,
    Deny,
    Promote,
    Transfer,
    Expel,
    Leave,
    Disband,
    Notice,
}
#[derive(Default, Serialize, Deserialize)]
struct Contacts {
    friends: Set,
    incoming: Set,
    blocked: Set,
}
#[derive(Default, Serialize, Deserialize)]
struct Guild {
    leader: Id,
    officers: Set,
    members: Set,
    applicants: Set,
    notice: String,
}
impl Guild {
    fn manages(&self, id: Id) -> bool {
        self.leader == id || self.officers.contains(&id)
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Directory {
    pub names: BTreeMap<Id, String>,
    contacts: BTreeMap<Id, Contacts>,
    guilds: BTreeMap<String, Guild>,
    // 仅作反查，旧目录读入后按需重建，不改变存档格式。
    #[serde(skip)]
    membership: std::sync::OnceLock<BTreeMap<Id, String>>,
}
#[derive(Default, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Roster {
    pub contacts: Vec<(String, String)>,
    pub guild: String,
    pub notice: String,
    pub members: Vec<(String, String)>,
}
impl Roster {
    pub fn empty(&self) -> bool {
        self.contacts.is_empty() && self.guild.is_empty()
    }
}
impl Directory {
    fn guild(&self, id: Id) -> Option<(&String, &Guild)> {
        let index = self.membership.get_or_init(|| {
            let mut by_actor = BTreeMap::new();
            for (name, guild) in &self.guilds {
                for &member in &guild.members {
                    by_actor.entry(member).or_insert_with(|| name.clone());
                }
            }
            by_actor
        });
        self.guilds.get_key_value(index.get(&id)?)
    }
    pub fn is_leader(&self, id: Id) -> bool {
        self.guild(id).is_some_and(|(_, g)| g.leader == id)
    }

    /// 返回上下线可能影响其社交名册的角色集合（自身、同公会成员、申请人所在公会管理及包含该角色的联系人）。
    pub fn watchers(&self, id: Id) -> BTreeSet<Id> {
        let mut set = BTreeSet::new();
        set.insert(id);
        if let Some((_, g)) = self.guild(id) {
            set.extend(&g.members);
        }
        for g in self.guilds.values() {
            if g.applicants.contains(&id) {
                set.insert(g.leader);
                set.extend(&g.officers);
            }
        }
        for (&owner, c) in &self.contacts {
            if c.incoming.contains(&id) || c.friends.contains(&id) || c.blocked.contains(&id) {
                set.insert(owner);
            }
        }
        set
    }

    /// 角色 ID 永不复用。同名新角色不能继承好友、屏蔽名单或公会身份。
    pub fn forget(&mut self, id: Id) {
        self.names.remove(&id);
        self.contacts.remove(&id);
        if let Some(index) = self.membership.get_mut() {
            index.remove(&id);
        }
        for c in self.contacts.values_mut() {
            c.incoming.remove(&id);
            c.friends.remove(&id);
            c.blocked.remove(&id);
        }
        self.guilds.retain(|_, guild| {
            guild.applicants.remove(&id);
            guild.members.remove(&id);
            guild.officers.remove(&id);
            // 仅当另一名玩家同时移交会长、变更尚未落盘时需要补选。
            if guild.leader == id
                && let Some(&next) = guild.members.first()
            {
                guild.leader = next;
                guild.officers.remove(&next);
            }
            !guild.members.is_empty()
        });
    }

    pub fn members(&self, id: Id) -> Option<&Set> {
        self.guild(id).map(|(_, g)| &g.members)
    }
    pub fn blocks(&self, id: Id, other: Id) -> bool {
        self.contacts
            .get(&id)
            .is_some_and(|c| c.blocked.contains(&other))
    }
    pub fn roster(&self, id: Id, online: impl Fn(Id) -> bool) -> Roster {
        let mut view = Roster::default();
        let status = |i| if online(i) { "在线" } else { "离线" };
        if let Some(c) = self.contacts.get(&id) {
            for &i in &c.incoming {
                view.contacts
                    .push((self.names[&i].clone(), "待确认".into()))
            }
            for &i in &c.friends {
                view.contacts
                    .push((self.names[&i].clone(), status(i).into()))
            }
            for &i in &c.blocked {
                view.contacts
                    .push((self.names[&i].clone(), "已屏蔽".into()))
            }
        }
        if let Some((name, g)) = self.guild(id) {
            view.guild = name.clone();
            view.notice = g.notice.clone();
            if g.manages(id) {
                for &i in &g.applicants {
                    view.members
                        .push((self.names[&i].clone(), "申请入会".into()))
                }
            }
            for &i in &g.members {
                let role = if i == g.leader {
                    if online(i) {
                        "会长 · 在线"
                    } else {
                        "会长 · 离线"
                    }
                } else if g.manages(i) {
                    if online(i) {
                        "管理 · 在线"
                    } else {
                        "管理 · 离线"
                    }
                } else if online(i) {
                    "成员 · 在线"
                } else {
                    "成员 · 离线"
                };
                view.members.push((self.names[&i].clone(), role.into()));
            }
        }
        view
    }
    pub fn act(&mut self, id: Id, op: Action, input: &str) -> Result<&'static str, &'static str> {
        use Action::*;
        let text = input.trim();
        if !self.names.contains_key(&id) {
            return Err("角色不存在");
        }
        if matches!(op, Found | Apply) {
            if self.guild(id).is_some() {
                return Err("请先退出当前公会");
            }
            let name = crate::validate_name(text).map_err(|_| "会名限 1～8 个汉字、字母或数字")?;
            let existing = self
                .guilds
                .keys()
                .find(|k| k.eq_ignore_ascii_case(&name))
                .cloned();
            if matches!(op, Found) {
                if existing.is_some() {
                    return Err("会名已被使用");
                }
                for g in self.guilds.values_mut() {
                    g.applicants.remove(&id);
                }
                if let Some(index) = self.membership.get_mut() {
                    index.insert(id, name.clone());
                }
                self.guilds.insert(
                    name,
                    Guild {
                        leader: id,
                        members: Set::from([id]),
                        ..Default::default()
                    },
                );
                return Ok("已创建公会");
            }
            let name = existing.ok_or("找不到该公会")?;
            if self.guilds.values().any(|g| g.applicants.contains(&id)) {
                return Err("已有待审批申请");
            }
            let g = self.guilds.get_mut(&name).unwrap();
            if g.applicants.len() >= 100 {
                return Err("申请已满");
            }
            g.applicants.insert(id);
            return Ok("已申请入会");
        }
        if matches!(op, Leave | Disband | Notice) {
            let (name, g) = self.guild(id).ok_or("尚未入会")?;
            let name = name.clone();
            if matches!(op, Disband) {
                if id != g.leader || text != name {
                    return Err("请会长输入完整会名确认解散");
                }
                if let Some(guild) = self.guilds.remove(&name)
                    && let Some(index) = self.membership.get_mut()
                {
                    for member in guild.members {
                        index.remove(&member);
                    }
                }
                return Ok("公会已解散");
            }
            let g = self.guilds.get_mut(&name).unwrap();
            if matches!(op, Leave) {
                if g.leader == id {
                    return Err("请先移交会长");
                }
                g.officers.remove(&id);
                g.members.remove(&id);
                if let Some(index) = self.membership.get_mut() {
                    index.remove(&id);
                }
                return Ok("已退出公会");
            }
            if !g.manages(id) || text.chars().count() > 20 || text.chars().any(char::is_control) {
                return Err("需管理权限，公告最多 20 字");
            }
            g.notice = text.into();
            return Ok("公告已更新");
        }
        let other = *self
            .names
            .iter()
            .find(|(_, v)| v.eq_ignore_ascii_case(text))
            .ok_or("找不到该角色")?
            .0;
        if other == id {
            return Err("请选择其他角色");
        }
        if matches!(op, Request | Accept) && (self.blocks(id, other) || self.blocks(other, id)) {
            return Err("无法添加该好友");
        }
        match op {
            Request | Accept => {
                for (a, b) in [(id, other), (other, id)] {
                    if let Some(c) = self.contacts.get(&a) {
                        if c.friends.contains(&b) {
                            return Err("已是好友");
                        }
                        if c.friends.len() >= 100 {
                            return Err("好友已满");
                        }
                    }
                }
                if !self.contacts.entry(id).or_default().incoming.remove(&other) {
                    if matches!(op, Accept) {
                        return Err("没有这份申请");
                    }
                    let inbox = &mut self.contacts.entry(other).or_default().incoming;
                    if inbox.len() >= 100 || !inbox.insert(id) {
                        return Err("无法重复申请或申请已满");
                    }
                    return Ok("好友申请已发送");
                }
                self.contacts.entry(id).or_default().friends.insert(other);
                self.contacts.entry(other).or_default().friends.insert(id);
                Ok("已成为好友")
            }
            Decline => {
                if !self.contacts.entry(id).or_default().incoming.remove(&other) {
                    return Err("没有这份申请");
                }
                Ok("已拒绝申请")
            }
            Remove | Block => {
                let c = self.contacts.entry(id).or_default();
                if matches!(op, Block) {
                    if c.blocked.remove(&other) {
                        return Ok("已解除屏蔽");
                    }
                    if c.blocked.len() >= 100 {
                        return Err("屏蔽已满");
                    }
                    c.blocked.insert(other);
                }
                for (a, b) in [(id, other), (other, id)] {
                    let c = self.contacts.entry(a).or_default();
                    c.incoming.remove(&b);
                    c.friends.remove(&b);
                }
                Ok(if matches!(op, Block) {
                    "已屏蔽该角色"
                } else {
                    "已删除好友或撤回申请"
                })
            }
            _ => {
                let (name, g) = self.guild(id).ok_or("尚未入会")?;
                if !g.manages(id) {
                    return Err("需要管理权限");
                }
                let leader = id == g.leader;
                let name = name.clone();
                let free = self.guild(other).is_none();
                let g = self.guilds.get_mut(&name).unwrap();
                match op {
                    Approve | Deny if g.applicants.contains(&other) => {
                        if matches!(op, Approve) {
                            if !free || g.members.len() >= 100 {
                                return Err("对方已入会或公会已满");
                            }
                            g.members.insert(other);
                            if let Some(index) = self.membership.get_mut() {
                                index.insert(other, name);
                            }
                        }
                        g.applicants.remove(&other);
                        Ok("已处理入会申请")
                    }
                    Promote if leader && g.members.contains(&other) => {
                        if !g.officers.remove(&other) {
                            g.officers.insert(other);
                        }
                        Ok("已更新管理权限")
                    }
                    Transfer if leader && g.members.contains(&other) => {
                        g.leader = other;
                        g.officers.remove(&other);
                        Ok("已移交会长")
                    }
                    Expel
                        if g.members.contains(&other)
                            && other != g.leader
                            && (leader || !g.manages(other)) =>
                    {
                        g.officers.remove(&other);
                        g.members.remove(&other);
                        if let Some(index) = self.membership.get_mut() {
                            index.remove(&other);
                        }
                        Ok("已移除该成员")
                    }
                    _ => Err("请检查成员身份、申请和操作权限"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
