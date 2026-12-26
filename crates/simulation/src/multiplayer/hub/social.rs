use super::*;

fn dir(op: Dir, name: &str) -> Click {
    Send(Social::Directory(op, name.into()))
}
fn ask_dir(op: Dir, name: &str, verb: &str) -> Click {
    Ask(
        format!("确定要{verb}「{name}」吗？"),
        Social::Directory(op, name.into()),
    )
}
pub(super) struct TeamInfo {
    pub id: u64,
    pub level: u16,
    pub ratio: f32,
    pub detail: String,
    pub can_warp: bool,
}

impl PageView {
    pub(super) fn team(
        &mut self,
        h: &Hall,
        s: &Community,
        nearby: &[(String, u16, f32)],
        town: bool,
        vitals: impl Fn(&str) -> Option<TeamInfo>,
    ) {
        let leader = s.party.first().is_none_or(|m| m.1 == s.name);
        self.modes(h, &["我的队伍", "附近玩家", "切换分线"]);
        match h.hub.mode {
            2 => {
                self.title(172, 62, 500, "选择分线");
                for i in 0..20 {
                    let id = i + 1;
                    self.button(
                        172 + i % 5 * 103,
                        118 + i / 5 * 56,
                        94,
                        format!("{id} 线"),
                        Send(Social::Line(id as u16)),
                    );
                    if id as u16 == s.line || !town {
                        self.0.last_mut().unwrap().action = None;
                        self.accent(if id as u16 == s.line { ACTIVE } else { DARK });
                    }
                }
                self.line(
                    172,
                    356,
                    510,
                    "在城内落地并脱战 5 秒后可换线，满员时请另选。",
                    MUTED,
                );
            }
            1 => {
                self.title(172, 62, 500, format!("附近玩家   {}", nearby.len()));
                let at = self.pager(h.hub.page, nearby.len(), 7);
                if nearby.is_empty() {
                    self.line(172, 123, 500, "附近暂无其他玩家，可从好友列表邀请。", MUTED);
                }
                for (i, (name, l, d)) in nearby.iter().skip(at).take(7).enumerate() {
                    let y = 106 + i as i32 * 45;
                    self.line(172, y, 266, format!("{name}   Lv.{l}   {d:.0} 米"), PAPER);
                    self.button(443, y, 68, "私聊", Chat(3, name.clone()));
                    self.button(518, y, 75, "加好友", dir(Dir::Request, name));
                    if leader && s.party.len() < 4 && !s.party.iter().any(|m| m.1 == *name) {
                        self.button(600, y, 80, "邀请", Send(Social::Invite(name.clone())));
                        self.accent(ACTIVE)
                    }
                }
            }
            _ => {
                self.title(
                    172,
                    62,
                    310,
                    format!("我的队伍    {} / 4", s.party.len().max(1)),
                );
                if !s.party.is_empty() {
                    self.button(514, 62, 166, "队伍频道", Chat(2, String::new()));
                }
                for i in 0..4 {
                    let y = 108 + i * 44;
                    let name = s
                        .party
                        .get(i as usize)
                        .map(|m| m.1.as_str())
                        .or_else(|| (i == 0).then_some(s.name.as_str()));
                    if let Some(who) = name {
                        let me = who == s.name;
                        let role = if i == 0 { "队长" } else { "队员" };
                        let info = vitals(who);
                        self.line(
                            172,
                            y,
                            184,
                            format!("{role} {who}{}", if me { "(我)" } else { "" }),
                            if i == 0 { GOLD } else { PAPER },
                        );
                        if let Some(info) = &info {
                            self.bar(172, y + 31, 296, info.ratio);
                            self.line(
                                356,
                                y,
                                118,
                                if me {
                                    format!("Lv.{}", info.level)
                                } else {
                                    format!("Lv.{} {}", info.level, info.detail)
                                },
                                JADE,
                            );
                        } else {
                            self.line(356, y, 118, "远处", MUTED);
                        }
                        if !me {
                            self.button(478, y, 56, "私聊", Chat(3, who.into()));
                            if let Some(info) = &info
                                && info.can_warp
                            {
                                self.button(538, y, 64, "传送", Send(Social::Warp(info.id)));
                                self.accent(ACTIVE);
                            } else {
                                self.button(538, y, 64, "不可", Chat(3, who.into()));
                                let btn = self.0.last_mut().unwrap();
                                btn.action = None;
                                btn.bg = DARK;
                                btn.fg = MUTED;
                            }
                            if leader {
                                self.button(
                                    606,
                                    y,
                                    74,
                                    "转队长",
                                    Ask(format!("将队长转让给 {who}？"), Social::Lead(who.into())),
                                );
                            }
                        }
                    } else {
                        if leader {
                            self.button(172, y, 249, "＋   邀请附近玩家", Mode(1));
                            self.button(431, y, 249, "＋   邀请在线好友", Tab(1));
                        } else {
                            self.line(172, y, 508, "等待队长邀请其他玩家", MUTED);
                        }
                        break;
                    }
                }
                if let Some((token, t, false)) = s.proposal {
                    self.line(172, 292, 275, format!("{} · 等待准备", t.name()), GOLD);
                    self.button(459, 292, 105, "准备", Send(Social::Ready(token, true)));
                    self.button(575, 292, 105, "拒绝", Send(Social::Ready(token, false)));
                } else if let Some((id, name)) = &s.invite {
                    self.line(172, 292, 275, format!("{name} 邀请你组队"), GOLD);
                    self.button(459, 292, 105, "加入", Answer(*id, true));
                    self.accent(ACTIVE);
                    self.button(575, 292, 105, "拒绝", Answer(*id, false));
                } else if leader && s.party.len() < 4 {
                    self.field([172, 292, 290], Field::Name, &h.hub.name, h, "输入角色名");
                    self.button(
                        471,
                        292,
                        209,
                        "邀请组队",
                        Send(Social::Invite(h.hub.name.trim().into())),
                    );
                    self.accent(ACTIVE);
                }
                if !s.party.is_empty() {
                    self.button(
                        172,
                        369,
                        148,
                        "离开队伍",
                        Ask("确认离开当前队伍？".into(), Social::Leave),
                    );
                    if leader {
                        self.button(
                            530,
                            369,
                            150,
                            "解散队伍",
                            Ask("解散后所有队员将离队。".into(), Social::Disband),
                        );
                        self.accent(RED)
                    }
                }
            }
        }
    }

    pub(super) fn friends(&mut self, h: &Hall, s: &Community) {
        let status = |v: &str| match v {
            "待确认" => 1,
            "已屏蔽" => 2,
            _ => 0,
        };
        let list: Vec<_> = s
            .roster
            .contacts
            .iter()
            .filter(|r| status(&r.1) == h.hub.mode)
            .collect();
        self.modes(h, &["我的好友", "好友申请", "黑名单"]);
        self.title(
            172,
            62,
            500,
            format!(
                "{}    {}",
                ["好友", "待处理申请", "已屏蔽"][h.hub.mode],
                list.len()
            ),
        );
        let at = self.pager(h.hub.page, list.len(), 6);
        if list.is_empty() {
            self.line(
                172,
                142,
                500,
                [
                    "还没有好友，输入名号或从附近玩家添加。",
                    "暂无新申请",
                    "黑名单为空",
                ][h.hub.mode],
                MUTED,
            );
        }
        for (i, (who, state)) in list.iter().skip(at).take(6).enumerate() {
            let y = 106 + 42 * i as i32;
            self.line(172, y, 142, who, PAPER);
            self.line(
                314,
                y,
                70,
                state,
                if state == "在线" { JADE } else { MUTED },
            );
            match h.hub.mode {
                1 => {
                    self.button(488, y, 92, "接受", dir(Dir::Accept, who));
                    self.accent(ACTIVE);
                    self.button(588, y, 92, "拒绝", dir(Dir::Decline, who));
                }
                2 => self.button(538, y, 142, "解除屏蔽", dir(Dir::Block, who)),
                _ => {
                    if state == "在线" {
                        self.button(392, y, 66, "私聊", Chat(3, who.clone()));
                        if s.party.len() < 4
                            && s.party.first().is_none_or(|m| m.1 == s.name)
                            && !s.party.iter().any(|m| m.1 == *who)
                        {
                            self.button(466, y, 66, "组队", Send(Social::Invite(who.clone())));
                        }
                    }
                    self.button(540, y, 66, "删除", ask_dir(Dir::Remove, who, "删除好友"));
                    self.button(614, y, 66, "屏蔽", ask_dir(Dir::Block, who, "屏蔽"));
                }
            }
        }
        self.field([172, 380, 263], Field::Name, &h.hub.name, h, "输入角色名");
        self.button(
            444,
            380,
            125,
            "添加好友",
            dir(Dir::Request, h.hub.name.trim()),
        );
        self.accent(ACTIVE);
        self.button(
            578,
            380,
            102,
            "屏蔽",
            ask_dir(Dir::Block, h.hub.name.trim(), "屏蔽"),
        );
    }

    pub(super) fn guild(&mut self, h: &Hall, s: &Community) {
        let r = &s.roster;
        if r.guild.is_empty() {
            self.modes(h, &["加入公会", "创建公会"]);
            let create = h.hub.mode == 1;
            self.title(
                172,
                62,
                500,
                if create {
                    "创建公会"
                } else {
                    "申请加入公会"
                },
            );
            self.line(
                172,
                138,
                496,
                if create {
                    "选择公会名称，创建后你将成为会长。"
                } else {
                    "输入完整会名，申请将交由会长或管理审核。"
                },
                MUTED,
            );
            self.field([172, 202, 315], Field::Name, &h.hub.name, h, "公会名称");
            let name = h.hub.name.trim();
            self.button(
                498,
                202,
                182,
                if create {
                    "确认创建"
                } else {
                    "提交申请"
                },
                if create {
                    ask_dir(Dir::Found, name, "创建公会")
                } else {
                    dir(Dir::Apply, name)
                },
            );
            self.accent(ACTIVE);
            return;
        }
        let role = r
            .members
            .iter()
            .find(|m| m.0 == s.name)
            .map_or("", |m| m.1.as_str());
        let owner = role.starts_with("会长");
        let manage = owner || role.starts_with("管理");
        self.modes(
            h,
            if manage {
                &["成员名册", "入会申请", "公会管理"]
            } else {
                &["成员名册"]
            },
        );
        self.title(172, 62, 318, &r.guild);
        self.button(533, 62, 147, "公会频道", Chat(4, String::new()));
        self.line(
            172,
            105,
            508,
            format!(
                "公告    {}",
                if r.notice.is_empty() {
                    "尚未发布"
                } else {
                    &r.notice
                }
            ),
            GOLD,
        );
        if h.hub.mode == 2 && manage {
            self.field(
                [172, 166, 385],
                Field::Notice,
                &h.hub.notice,
                h,
                "编辑公告 · 最多 20 字",
            );
            self.button(
                566,
                166,
                114,
                "发布公告",
                dir(Dir::Notice, h.hub.notice.trim()),
            );
            self.accent(ACTIVE);
            if owner {
                self.line(172, 284, 500, "解散不可撤销，请输入完整公会名称。", GOLD);
                self.field([172, 329, 305], Field::Name, &h.hub.name, h, "公会名称");
                if h.hub.name == r.guild {
                    self.button(
                        492,
                        329,
                        188,
                        "解散公会",
                        ask_dir(Dir::Disband, &r.guild, "解散公会"),
                    );
                    self.accent(RED)
                }
            }
            return;
        }
        let requests = h.hub.mode == 1 && manage;
        let people: Vec<_> = r
            .members
            .iter()
            .filter(|m| (m.1 == "申请入会") == requests)
            .collect();
        let at = self.pager(h.hub.page, people.len(), 6);
        if people.is_empty() {
            self.line(172, 170, 430, "暂无入会申请", MUTED);
        }
        for (i, (name, status)) in people.iter().skip(at).take(6).enumerate() {
            let y = 152 + i as i32 * 44;
            self.line(172, y, 137, name, PAPER);
            self.line(311, y, 105, status, MUTED);
            if requests {
                self.button(461, y, 103, "批准", dir(Dir::Approve, name));
                self.accent(ACTIVE);
                self.button(574, y, 106, "拒绝", dir(Dir::Deny, name));
            } else if name != &s.name {
                if owner {
                    self.button(
                        422,
                        y,
                        84,
                        if status.starts_with("管理") {
                            "撤管理"
                        } else {
                            "设管理"
                        },
                        dir(Dir::Promote, name),
                    );
                    self.button(
                        512,
                        y,
                        88,
                        "移交",
                        ask_dir(Dir::Transfer, name, "移交会长给"),
                    );
                } else {
                    self.button(422, y, 110, "私聊", Chat(3, name.clone()));
                }
                if owner || manage && status.starts_with("成员") {
                    self.button(606, y, 74, "移出", ask_dir(Dir::Expel, name, "移出成员"));
                }
            }
        }
        if !owner {
            self.button(
                18,
                278,
                132,
                "退出公会",
                ask_dir(Dir::Leave, &r.guild, "退出公会"),
            );
        }
    }
}
