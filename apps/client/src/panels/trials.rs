//! The same parchment and pointer targets as the character and quest sheets.
use super::paper::*;
use crate::endgame::{
    Honor, Ledger,
    Trial::{self, *},
};
use bevy::prelude::*;

pub(super) fn render(
    ui: &mut Canvas,
    book: &Ledger,
    online: bool,
    i: usize,
    status: &str,
    confirm_propose: bool,
) {
    let t = Trial::ALL[i];
    let h = Honor::ALL[[0, 1, 2, 3, 7, 8][i]];
    ui.title(
        "问鼎江湖",
        if online {
            "单人 / 组队    ·    满级开放    ·    不限次数"
        } else {
            "单人挑战    /    满级开放    /    不限次数"
        },
    );
    for (j, k) in Trial::ALL.iter().enumerate() {
        let y = 85. + j as f32 * 56.;
        let focus = i == j;
        ui.rect(30., y, 238., 49., if focus { ACTIVE } else { PANEL });
        ui.frame(30., y, 238., 49., if focus { GOLD } else { LINE });
        ui.diamond(
            50.,
            y + 24.,
            if focus { 9. } else { 5. },
            if focus { GOLD } else { MUTED },
        );
        ui.text(67., y + 12., 19., PAPER, k.name());
        ui.text(
            184.,
            y + 15.,
            14.,
            if focus { GOLD } else { MUTED },
            ["青墨", "赤霞", "北溟", "天阙", "二十层", "巅峰"][j],
        );
        ui.hit(30., y, 238., 49., Action::Inspect(j));
    }
    let (difficulty, rule, tip) = match t {
        Ink => (
            "初试",
            "拆除南岸两侧的墨灯，等潮水退去。",
            "沿浮桥北上，击退桥头守卫。",
        ),
        Flood => (
            "进阶",
            "从西南到正东，再向西北，依次开启三闸。",
            "红线亮起时侧移，避开冲水后击退闸主。",
        ),
        Snow => (
            "进阶",
            "火光照亮真旗，按顺序守住三座烽台。",
            "离开金圈会损失火势，击退夺旗者再转场。",
        ),
        Sword => (
            "艰险",
            "跟随仪盘青光，连续解除三道剑印。",
            "破阵后迎战掌阵人，留意三段剑招变化。",
        ),
        Tower => (
            "递进",
            "走位、聚敌、空连、混战，每五层留一个存点。",
            "每段首通获称号，登顶解锁金翎背饰。",
        ),
        Wind => (
            "常驻",
            "从驿站沿东西两路清剿巡哨，北路有精英。",
            "三路各清一次获称号，营地十五秒后恢复。",
        ),
    };
    ui.text(300., 86., 25., GOLD, t.name());
    ui.text(453., 95., 15., JADE, difficulty);
    let done = book.unlocked(h);
    let n = book.clears[i];
    let record = match t {
        Tower => format!("最高 {} 层   登顶 {n} 次", book.best_floor),
        Wind => format!("见闻 {}/3   清剿 {n} 次", book.routes.count_ones()),
        _ => format!("通关 {n} 次"),
    };
    ui.right([550., 86., 275., 38.], 16., PAPER, record);
    ui.rect(298., 131., 528., 1., LINE);
    ui.text(300., 145., 17., PAPER, rule);
    ui.text(300., 174., 17., PAPER, tip);
    let (xp, sand) = t.reward();
    let prefix = match t {
        Tower => "每层",
        Wind => "每营（北路双倍）",
        _ => "每次",
    };
    ui.text(
        300.,
        215.,
        16.,
        JADE,
        format!("{prefix}   巅峰经验 +{xp}    淬锋砂 +{sand}"),
    );
    ui.text(
        300.,
        244.,
        16.,
        GOLD,
        format!(
            "{}    {}    {}",
            if done { "已获得" } else { "首次完成" },
            h.title(),
            h.ornament()
        ),
    );
    let current = book.title.map_or("无", Honor::title);
    let worn = book.ornament.map_or("无", Honor::ornament);
    for (x, w, k, label) in [
        (299., 164., KeyCode::Digit1, format!("1  称号 · {current}")),
        (470., 178., KeyCode::Digit2, format!("2  外观 · {worn}")),
        (
            655.,
            173.,
            KeyCode::Digit3,
            format!("3  领取砂 × {}", book.pending),
        ),
    ] {
        ui.rect(x, 284., w, 36., PANEL);
        ui.center([x, 284., w, 36.], 14., PAPER, label);
        ui.hit(x, 284., w, 36., Action::Key(k));
    }
    ui.text(
        300.,
        332.,
        14.,
        if status.is_empty() { MUTED } else { GOLD },
        if status.is_empty() {
            "败北可原地重试，回镇返回出发位置。"
        } else {
            status
        },
    );
    if online && !matches!(t, Tower | Wind) {
        ui.key(300., 384., 45., "4");
        ui.text(
            358.,
            385.,
            16.,
            if confirm_propose { GOLD } else { PAPER },
            if confirm_propose {
                "确认发起组队挑战"
            } else {
                "发起组队挑战"
            },
        );
        ui.hit(296., 374., 245., 40., Action::Key(KeyCode::Digit4));
    }
    if t == Tower && book.resume() > 1 {
        ui.key(300., 384., 45., "4");
        ui.text(358., 385., 16., PAPER, "从第一层开始");
        ui.hit(296., 374., 180., 40., Action::Key(KeyCode::Digit4));
    }
    let go = if t == Tower {
        format!("Enter    挑战第 {} 层", book.resume())
    } else {
        "Enter    启程".into()
    };
    ui.primary(594., 376., 232., &go);
    ui.text(
        34.,
        455.,
        15.,
        MUTED,
        "↑ ↓ 选择     ·     点击称号或外观可轮换穿戴     ·     行囊满时材料留存待领",
    );
    ui.close();
}
