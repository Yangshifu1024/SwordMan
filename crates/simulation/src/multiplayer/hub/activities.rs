use super::*;

impl PageView {
    pub(super) fn raid(&mut self, s: &Community, level: u16, town: bool, hero: &Hero) {
        let now = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_secs();
        let left = 900 - now % 900;
        self.title(172, 62, 494, "风雷原    /    天衡执令使");
        self.line(18, 115, 150, "距离下一轮", MUTED);
        self.title(18, 150, 150, format!("{:02} : {:02}", left / 60, left % 60));
        self.bar(18, 198, 126, 1. - left as f32 / 900.);
        self.line(18, 218, 142, "每 15 分钟一轮", MUTED);
        self.button(18, 332, 132, "查看队伍", Tab(0));
        self.button(18, 374, 132, "世界频道", Chat(1, String::new()));
        self.line(172, 116, 494, "本轮奖励", MUTED);
        self.title(172, 153, 494, "巅峰经验  +4,000       淬锋砂  ×10");
        self.line(
            172,
            200,
            505,
            "击败时须存活，距离不超过 20 米，30 秒内有贡献。",
            PAPER,
        );
        if let Some(run) = s.run.as_ref().filter(|r| r.raid) {
            self.title(172, 270, 480, format!("本轮贡献    {}", run.contribution));
            self.button(172, 358, 508, "返回战斗", Close);
            self.accent(ACTIVE);
            return;
        }
        for (i, (label, ok)) in [
            ("等级 200", level >= 200),
            ("位于城内", town),
            ("落地存活", hero.grounded && hero.combat.life > 0),
        ]
        .into_iter()
        .enumerate()
        {
            self.line(
                172 + i as i32 * 168,
                260,
                160,
                format!("{}   {label}", if ok { "已达成" } else { "未满足" }),
                if ok { JADE } else { MUTED },
            );
        }
        self.line(
            172,
            308,
            502,
            "请结束托管并脱战后报名，每轮限领一次。",
            MUTED,
        );
        if level >= 200 && town && hero.grounded && hero.combat.life > 0 && !s.hosting {
            self.button(
                172,
                365,
                508,
                "报名并前往风雷原",
                Ask(
                    format!("进入 {} 线风雷原，挑战天衡执令使？", s.line),
                    Social::Raid,
                ),
            );
            self.accent(ACTIVE);
        }
    }

    pub(super) fn host(&mut self, s: &Community, bag: &Bag, v: &Visit, hero: &Hero) {
        let field = if let crate::scene::Scene::Field(r) = v.scene {
            Some(r.name())
        } else {
            None
        };
        self.title(
            172,
            62,
            500,
            if s.hosting {
                "正在自动巡猎"
            } else {
                "野外托管"
            },
        );
        self.line(18, 116, 148, "可用时长", MUTED);
        self.title(
            18,
            152,
            148,
            format!(
                "{:02}:{:02}:{:02}",
                s.remaining / 3600,
                s.remaining / 60 % 60,
                s.remaining % 60
            ),
        );
        self.bar(18, 198, 130, s.remaining as f32 / 43200.);
        self.line(18, 218, 146, "24 小时内限 12h", MUTED);
        self.line(
            172,
            113,
            500,
            format!(
                "地点     {}       金币    {}",
                field.unwrap_or("非普通野外"),
                bag.gold
            ),
            PAPER,
        );
        self.line(
            172,
            151,
            500,
            format!(
                "补给     {} × {}     每趟补药最多 10 份",
                bag.quick.name(),
                bag.count(bag.quick)
            ),
            PAPER,
        );
        self.line(172, 208, 500, "巡猎战报", GOLD);
        if s.report.is_empty() {
            self.line(172, 247, 500, "尚无托管记录", MUTED);
        }
        for (i, line) in s.report.lines().take(2).enumerate() {
            self.line(172, 244 + i as i32 * 33, 508, line, JADE);
        }
        self.line(
            172,
            321,
            508,
            "仅在线运行，断线即停。移动或出招可立即接管。",
            MUTED,
        );
        if s.hosting {
            self.button(172, 375, 508, "停止托管并接管", Send(Social::Host(false)));
            self.accent(RED);
        } else if field.is_none() || s.remaining == 0 || hero.combat.life <= 0 {
            self.line(
                172,
                375,
                508,
                if s.remaining == 0 {
                    "当前额度已用完"
                } else {
                    "请在普通野外存活时开启托管"
                },
                GOLD,
            );
        } else {
            self.button(
                172,
                375,
                508,
                "开启托管",
                Ask(
                    format!(
                        "在{}开启自动巡猎？\n{} × {}，补药可能花费金币。\n断线后自动停止。",
                        field.unwrap_or_default(),
                        bag.quick.name(),
                        bag.count(bag.quick)
                    ),
                    Social::Host(true),
                ),
            );
            self.accent(ACTIVE);
        }
    }
}
