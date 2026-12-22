//! Character, moves, manual and quest journal. Values come directly from the
//! profile, including all derived attributes and the attack's effective range.
use super::{Profile, QIGONG, SEALS, paper::*};
use crate::{
    character::Character,
    combat::Strike,
    progression::{MAX_RANK, Progress, Stats},
    quests::{Quest, Stage},
    settings::Settings,
};
use bevy::prelude::*;
const CHAPTERS: [&str; 4] = ["外功", "内功", "身法", "剑意"];
const TRIM: [Color; 4] = [
    Color::srgb_u8(246, 161, 122),
    JADE,
    Color::srgb_u8(137, 202, 240),
    GOLD,
];

pub fn character(ui: &mut Canvas, p: &Profile) {
    let progress = &p.progress;
    let s = progress.stats();
    ui.title("侠 客 录", "人物属性");
    ui.right(
        500.,
        22.,
        330.,
        36.,
        16.,
        GOLD,
        format!("随身银钱     {}  金", p.bag.gold),
    );
    ui.scene(28., 86., 250., 335., Rect::new(976., 100., 1598., 934.));
    ui.gradient(28., 200., 250., 221., Color::NONE, DARK, true);
    ui.frame(28., 86., 250., 335., LINE);
    ui.rect(42., 102., 32., 59., Color::srgb_u8(152, 54, 36));
    ui.frame(45., 105., 26., 53., Color::srgb_u8(239, 156, 113));
    ui.center(43., 104., 30., 54., 18., PAPER, "剑\n客");
    ui.text(46., 331., 27., PAPER, &p.name);
    ui.text(
        47.,
        376.,
        17.,
        GOLD,
        format!(
            "Lv.{}     ·     巅峰  {}",
            progress.level, progress.prestige
        ),
    );
    for (n, product) in SEALS
        .into_iter()
        .filter(|k| p.bag.unlocked.contains(k))
        .enumerate()
    {
        let y = 101. + n as f32 * 68.;
        ui.rect(183., y - 3., 86., 64., Color::srgba_u8(8, 30, 36, 210));
        ui.image(205., y, 42., 42., ui.seal(product));
        ui.center(183., y + 41., 86., 18., 12., PAPER, product.name());
    }
    let x = 306.;
    for (j, (title, now, max, color)) in [
        ("气血", p.life as u64, s.max_life as u64, JADE),
        (
            if progress.level == 200 {
                "巅峰经验"
            } else {
                "修为经验"
            },
            progress.current_xp(),
            progress.needed(),
            GOLD,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 86. + j as f32 * 46.;
        ui.text(x, y, 16., PAPER, title);
        ui.right(567., y, 267., 20., 16., color, format!("{now}   /   {max}"));
        ui.bar(x, y + 26., 528., 6., now as f32 / max as f32, color);
    }
    for (i, (id, name, value)) in [
        (0, "攻击", s.attack.to_string()),
        (5, "护体", s.defense.to_string()),
        (9, "闪避", format!("{:.1}%", s.dodge * 100.)),
        (2, "会心", format!("{:.1}%", s.crit * 100.)),
        (3, "会心伤害", format!("{:.0}%", s.crit_damage * 100.)),
        (8, "移速", format!("{:.2}", s.speed)),
    ]
    .into_iter()
    .enumerate()
    {
        let x = x + (i % 3) as f32 * 180.;
        let y = 181. + (i / 3) as f32 * 46.;
        ui.image(x, y + 6., 30., 30., ui.glyph(id));
        ui.text(x + 36., y + 12., 14., MUTED, name);
        ui.right(x + 91., y, 72., 42., 17., PAPER, value);
        ui.rect(x, y + 42., 164., 1., LINE);
    }
    ui.gradient(x, 292., 530., 72., PANEL, INK, false);
    ui.image(
        x + 10.,
        298.,
        58.,
        58.,
        ui.skills.0[progress.tier()][0].clone(),
    );
    ui.text(
        x + 78.,
        301.,
        21.,
        GOLD,
        format!("破晓   +{}", progress.enhancement),
    );
    ui.text(x + 79., 335., 14., MUTED, "双手重剑");
    ui.rect(560., 306., 1., 44., LINE);
    ui.text(
        583.,
        317.,
        16.,
        PAPER,
        format!(
            "甲胄  {}  档      剑光  {}  档",
            progress.look(),
            progress.glow()
        ),
    );
    ui.text(x, 391., 16., MUTED, "太玄剑经");
    ui.text(
        x + 100.,
        390.,
        17.,
        JADE,
        format!("{}  点可用", progress.points()),
    );
    ui.right(
        550.,
        386.,
        280.,
        29.,
        16.,
        PAPER,
        format!("重剑武诀    第 {} 阶", progress.tier() + 1),
    );
    ui.primary(28., 449., 199., "Enter     查看武功");
    ui.close();
}

pub fn skills(ui: &mut Canvas, c: &Character, p: &Progress, settings: &Settings) {
    ui.title(
        "重 剑 武 诀",
        &format!("{}    ·    第 {} 阶", c.name, p.tier() + 1),
    );
    let next = if p.tier() == 6 {
        "已达当前最高阶".into()
    } else {
        format!("下一阶    Lv.{}", (p.tier() + 1) * 30)
    };
    ui.right(556., 22., 275., 36., 16., GOLD, next);
    let old = Progress {
        level: (p.tier() as u16 * 30).saturating_sub(1).max(1),
        ..p.clone()
    };
    for (i, kind) in c.slots().into_iter().enumerate() {
        let (now, prev) = (kind.skill(p), kind.skill(&old));
        let y = 87. + i as f32 * 114.;
        ui.gradient(28., y, 808., 104., PANEL, INK, false);
        ui.rect(28., y, 3., 104., TRIM[i]);
        ui.image(47., y + 7., 64., 64., ui.skills.0[p.tier()][i].clone());
        ui.key(36., y + 74., 86., &settings.key_label(i + 5));
        ui.text(134., y + 12., 23., PAPER, now.name);
        ui.text(134., y + 49., 15., JADE, now.effect);
        ui.text(
            134.,
            y + 75.,
            14.,
            MUTED,
            format!(
                "攻击范围    {:.2} 米    ·    {:.0}°",
                now.reach, now.degrees
            ),
        );
        ui.rect(470., y + 16., 1., 72., LINE);
        if p.tier() > 0 {
            ui.text(493., y + 15., 15., GOLD, format!("上一阶    {}", prev.name));
            ui.text(493., y + 46., 14., MUTED, prev.effect);
            ui.text(
                493.,
                y + 74.,
                14.,
                MUTED,
                format!(
                    "原范围    {:.2} 米    ·    {:.0}°",
                    prev.reach, prev.degrees
                ),
            );
        } else {
            ui.text(
                493.,
                y + 18.,
                15.,
                GOLD,
                ["挑飞衔接", "空中变化", "突进追击"][i],
            );
            ui.text(
                493.,
                y + 52.,
                15.,
                MUTED,
                [
                    "第三斩命中挑飞，继续连按追斩",
                    "在空中施放，落地震退周围敌人",
                    "向移动方向突进，在终点斩击",
                ][i],
            );
        }
    }
    ui.primary(28., 449., 188., "Enter     查看属性");
    ui.text(
        248.,
        457.,
        15.,
        MUTED,
        format!(
            "震地半径  {:.1} 米     ·     突进距离  {:.1} 米",
            Strike::Plunge.skill(p).reach,
            Strike::Dash.skill(p).distance
        ),
    );
    ui.close();
}

fn effect(i: usize, s: Stats) -> String {
    match i {
        0 => s.attack.to_string(),
        1 => format!("{:.0}%", s.penetration * 100.),
        2 => format!("{:.1}%", s.crit * 100.),
        3 => format!("{:.0}%", s.crit_damage * 100.),
        4 => s.max_life.to_string(),
        5 => s.defense.to_string(),
        6 => format!("{} 点", s.regen),
        7 => format!("{:.0}%", s.healing * 100.),
        8 => format!("{:.2}", s.speed),
        9 => format!("{:.1}%", s.dodge * 100.),
        10 => format!("{:.1}%", s.air * 100.),
        11 => format!("{:.0}%", s.dash * 100.),
        12 => format!("{:.0}%", s.reach * 100.),
        13 => format!("{:.0}%", s.attack_speed * 100.),
        14 => format!("{:.0}%", s.wave * 100.),
        _ => format!("{:.1}%", (s.chain_multiplier(10) - 1.) * 100.),
    }
}
const TRAITS: [&str; 16] = [
    "攻击力",
    "忽视护体",
    "会心概率",
    "会心伤害",
    "气血上限",
    "护体",
    "击杀回血",
    "药品效果",
    "移动速度",
    "闪避概率",
    "二段跳与空中移动",
    "突进距离与伤害",
    "剑招攻击范围",
    "连斩速度",
    "震地半径与伤害",
    "十层连击增伤",
];
pub fn training(ui: &mut Canvas, p: &Progress, sel: usize, status: &str, failed: bool) {
    ui.title("太 玄 剑 经", "四篇十六门");
    ui.right(
        405.,
        22.,
        245.,
        34.,
        16.,
        MUTED,
        format!("已修   {} 点", p.spent()),
    );
    ui.right(
        652.,
        21.,
        178.,
        35.,
        18.,
        GOLD,
        format!("可用   {} 点", p.points()),
    );
    for j in 0..4 {
        let y = 88. + j as f32 * 85.;
        ui.rect(28., y, 35., 76., INK);
        ui.frame(28., y, 35., 76., LINE);
        let mut name = CHAPTERS[j].chars();
        ui.center(
            28.,
            y,
            35.,
            76.,
            17.,
            TRIM[j],
            format!("{}\n{}", name.next().unwrap(), name.next().unwrap()),
        );
    }
    for (i, name) in QIGONG.into_iter().enumerate() {
        let x = 70. + (i % 4) as f32 * 128.;
        let y = 88. + (i / 4) as f32 * 85.;
        let rank = p.qigong[i];
        let marked = sel == i;
        let color = if marked {
            GOLD
        } else if rank > 0 {
            JADE
        } else {
            MUTED
        };
        ui.rect(x, y, 121., 76., if marked { ACTIVE } else { PANEL });
        ui.frame(x, y, 121., 76., if marked { GOLD } else { LINE });
        ui.image(x + 9., y + 6., 35., 35., ui.glyph(i));
        ui.right(
            x + 44.,
            y + 9.,
            65.,
            26.,
            14.,
            color,
            format!("{rank} / {MAX_RANK}"),
        );
        ui.center(
            x,
            y + 38.,
            121.,
            28.,
            15.,
            if marked { PAPER } else { color },
            name,
        );
        ui.bar(
            x + 11.,
            y + 67.,
            99.,
            3.,
            f32::from(rank) / f32::from(MAX_RANK),
            color,
        );
        ui.hit(x, y, 121., 76., Action::Train(i));
    }
    let x = 594.;
    ui.gradient(x, 88., 242., 331., PANEL, INK, true);
    ui.frame(x, 88., 242., 331., LINE);
    ui.image(x + 79., 98., 84., 84., ui.glyph(sel));
    ui.center(x, 184., 242., 32., 23., PAPER, QIGONG[sel]);
    let rank = p.qigong[sel];
    ui.center(
        x,
        222.,
        242.,
        21.,
        14.,
        TRIM[sel / 4],
        format!("{}篇    ·    第 {} 重", CHAPTERS[sel / 4], rank),
    );
    for i in 0..MAX_RANK {
        ui.rect(
            x + 22. + i as f32 * 10.,
            257.,
            8.,
            5.,
            if i < rank { GOLD } else { LINE },
        );
    }
    ui.center(x, 275., 242., 25., 15., MUTED, TRAITS[sel]);
    let mut next = p.clone();
    let preview = if rank == MAX_RANK {
        format!("{}    已满", effect(sel, p.stats()))
    } else {
        next.qigong[sel] += 1;
        format!(
            "{}    →    {}",
            effect(sel, p.stats()),
            effect(sel, next.stats())
        )
    };
    ui.center(x, 306., 242., 27., 19., JADE, preview);
    if p.points() > 0 && rank < MAX_RANK {
        ui.primary(x + 20., 356., 202., "Enter   修炼一重  ·  1 点");
    } else {
        ui.rect(x + 20., 356., 202., 38., PANEL);
        ui.center(
            x + 20.,
            356.,
            202.,
            38.,
            15.,
            MUTED,
            if rank == MAX_RANK {
                "已修至圆满"
            } else {
                "升级可获得气功点"
            },
        );
    }
    ui.key(28., 456., 82., "↑ ↓ ← →");
    ui.text(122., 458., 15., MUTED, "选择气功");
    if status.is_empty() {
        ui.text(260., 458., 14., MUTED, "青岚庭教头可为你重置气功");
    } else {
        ui.text(220., 458., 14., if failed { RED } else { JADE }, status);
    }
    ui.close();
}

fn stage_tag(stage: Stage) -> (&'static str, Color) {
    match stage {
        Stage::Locked => ("待解锁", MUTED),
        Stage::Training => ("待升级", GOLD),
        Stage::Active(_) => ("进行中", PAPER),
        Stage::Deliver => ("可交付", JADE),
        Stage::Done => ("已完成", MUTED),
    }
}

pub fn tasks(ui: &mut Canvas, p: &Profile, inspect: Option<usize>) {
    let q = &p.quests;
    let level = p.progress.level;
    let selected = inspect
        .map(|i| Quest::ALL[i])
        .or(q.current())
        .unwrap_or(Quest::Wolves);
    let done = Quest::ALL
        .into_iter()
        .filter(|&k| q.stage(k, level) == Stage::Done)
        .count();
    ui.title("江 湖 委 托", "第一章    ·    青墨镇");
    ui.right(
        380.,
        22.,
        450.,
        32.,
        16.,
        GOLD,
        format!("{}      Lv.{}        已交付   {} / 6", p.name, level, done),
    );
    for (i, quest) in Quest::ALL.into_iter().enumerate() {
        let y = 88. + i as f32 * 56.;
        let focused = quest == selected;
        let tracking = q.current() == Some(quest);
        let d = quest.details();
        let (tag, color) = stage_tag(q.stage(quest, level));
        ui.rect(28., y, 298., 49., if focused { ACTIVE } else { PANEL });
        if focused {
            ui.frame(28., y, 298., 49., JADE);
            ui.rect(28., y, 3., 49., GOLD);
        }
        ui.diamond(49., y + 24., 9., if tracking { GOLD } else { LINE });
        if !tracking {
            ui.diamond(49., y + 24., 6., DARK);
        }
        ui.text(
            68.,
            y + 15.,
            16.,
            if focused { PAPER } else { MUTED },
            d.name,
        );
        ui.right(185., y, 57., 49., 13., MUTED, format!("Lv.{}", d.level));
        ui.right(250., y, 60., 49., 14., color, tag);
        ui.hit(28., y, 298., 49., Action::Inspect(i));
    }
    let d = selected.details();
    let stage = q.stage(selected, level);
    let x = 346.;
    ui.rect(x, 88., 490., 329., INK);
    ui.scene(x, 88., 490., 85., Rect::new(235., 317., 1085., 465.));
    ui.gradient(
        x,
        88.,
        490.,
        85.,
        DARK,
        Color::srgba_u8(17, 40, 45, 28),
        false,
    );
    ui.text(368., 100., 25., PAPER, d.name);
    let tag = if q.current() == Some(selected) {
        "正在追踪"
    } else {
        stage_tag(stage).0
    };
    ui.text(
        369.,
        139.,
        14.,
        GOLD,
        format!("Lv.{}     ·     {}", d.level, tag),
    );
    ui.text(369., 192., 14., MUTED, "委托目标");
    ui.right(
        554.,
        184.,
        260.,
        31.,
        14.,
        JADE,
        format!("{}   ·   {}", d.npc.site(), d.npc.name()),
    );
    ui.text(369., 223., 17., PAPER, d.task);
    let count = match stage {
        Stage::Active(n) => n,
        Stage::Done | Stage::Deliver => d.target,
        _ => 0,
    };
    ui.right(
        660.,
        216.,
        152.,
        32.,
        17.,
        GOLD,
        format!("{}  /  {}", count, d.target),
    );
    ui.bar(369., 256., 444., 5., count as f32 / d.target as f32, JADE);
    let detail = match (stage, selected) {
        (Stage::Active(_), Quest::Wolves) => "出南门，沿断辕坡的车辙寻找狼群。".into(),
        (Stage::Active(_), Quest::Cargo) => "追踪茶田里的赤尾狐，拾取遗落的货签。".into(),
        (Stage::Active(_), Quest::Pine) => "从西门前往松烟岭，查清马铃的来历。".into(),
        (Stage::Active(_), Quest::Reed) => "出东门到白芦渡，查访空船上的红绳。".into(),
        (Stage::Active(_), Quest::Gorge) => "穿过北闸，迎战沉砚妖王。".into(),
        _ => q.status(selected, level),
    };
    ui.text(
        369.,
        278.,
        15.,
        if stage == Stage::Deliver { JADE } else { MUTED },
        detail,
    );
    ui.rect(369., 321., 444., 1., LINE);
    ui.text(
        369.,
        336.,
        14.,
        MUTED,
        if stage == Stage::Done {
            "已领酬谢"
        } else {
            "交付酬谢"
        },
    );
    ui.text(369., 373., 17., JADE, format!("经验   {}", d.xp));
    ui.text(500., 373., 17., GOLD, format!("金币   {}", d.gold));
    ui.item(636., 364., 35., d.goods.item);
    ui.text(
        680.,
        373.,
        16.,
        PAPER,
        format!("{}  × {}", d.goods.item.name(), d.goods.count),
    );
    ui.frame(x, 88., 490., 329., LINE);
    ui.key(28., 456., 53., "↑   ↓");
    ui.text(95., 458., 15., MUTED, "查阅委托");
    ui.diamond(228., 467., 8., GOLD);
    ui.text(243., 458., 15., MUTED, "当前追踪");
    let caption = match inspect {
        None => "Enter    切换追踪",
        Some(_) if matches!(stage, Stage::Done | Stage::Locked) => "",
        Some(_) if q.current() == Some(selected) => "Enter    取消追踪",
        _ => "Enter    追踪此项",
    };
    if !caption.is_empty() {
        ui.primary(533., 449., 178., caption)
    }
    ui.close();
}
