//! Character, qigong and quest journal. Values come directly from the
//! profile, including all derived attributes and the attack's effective range.
use super::{Profile, SEALS, paper::*};
use crate::{
    progression::{MAX_RANK, Stats},
    quests::{Quest, Stage},
};
use bevy::prelude::*;
const TRIM: [Color; 4] = [
    Color::srgb_u8(246, 161, 122),
    JADE,
    Color::srgb_u8(137, 202, 240),
    GOLD,
];

pub fn character(ui: &mut Canvas, p: &Profile) {
    let progress = &p.progress;
    let s = p.school.stats(progress);
    ui.title("侠 客 录", "");
    ui.text(219., 25., 22., PAPER, &p.name);
    ui.text(
        420.,
        32.,
        15.,
        JADE,
        format!("Lv.{}   ·   巅峰  {}", progress.level, progress.prestige),
    );
    ui.right(
        [604., 22., 226., 36.],
        16.,
        GOLD,
        format!("随身银钱     {}  金", p.bag.gold),
    );
    ui.model(28., 86., 314.);
    if let Some(h) = p.endgame.title {
        ui.center(
            [76., 94., 215., 26.],
            17.,
            GOLD,
            format!("◇  {}  ◇", h.title()),
        );
    }
    ui.rect(28., 400., 314., 22., DARK);
    ui.center(
        [28., 400., 314., 22.],
        13.,
        MUTED,
        "←     按住左键拖动旋转     →",
    );
    ui.frame(28., 86., 314., 336., LINE);
    ui.rect(41., 86., 28., 58., Color::srgb_u8(152, 54, 36));
    ui.frame(44., 89., 22., 52., Color::srgb_u8(239, 156, 113));
    ui.center(
        [41., 88., 28., 54.],
        17.,
        PAPER,
        if p.school == crate::character::School::Embroiderer {
            "绣\n娘"
        } else if p.school == crate::character::School::Umbrella {
            "伞\n客"
        } else if p.school == crate::character::School::Archer {
            "弓\n手"
        } else {
            "剑\n客"
        },
    );
    for (n, product) in SEALS
        .into_iter()
        .filter(|k| p.bag.unlocked.contains(k))
        .enumerate()
    {
        let x = 275. + n as f32 * 160.;
        ui.image(x, 448., 39., 39., ui.seal(product));
        ui.text(x + 48., 458., 15., PAPER, product.name());
    }
    let x = 366.;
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
        ui.right(
            [567., y, 267., 20.],
            16.,
            color,
            format!("{now}   /   {max}"),
        );
        ui.bar(x, y + 26., 468., 6., now as f32 / max as f32, color);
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
        let x = x + (i % 3) as f32 * 159.;
        let y = 181. + (i / 3) as f32 * 46.;
        ui.image(x, y + 6., 30., 30., ui.glyph(id));
        ui.text(x + 36., y + 12., 14., MUTED, name);
        ui.right([x + 81., y, 66., 42.], 16., PAPER, value);
        ui.rect(x, y + 42., 147., 1., LINE);
    }
    ui.gradient([x, 292., 470., 72.], PANEL, INK, false);
    ui.image(
        x + 10.,
        298.,
        58.,
        58.,
        ui.skills.0[progress.tier()][p.school.definition().slots[0].icon(false)].clone(),
    );
    ui.text(
        x + 78.,
        301.,
        21.,
        GOLD,
        format!("{}   +{}", p.weapon.name(), progress.enhancement),
    );
    ui.text(x + 79., 335., 14., MUTED, p.weapon.kind_name());
    ui.rect(580., 306., 1., 44., LINE);
    if p.school == crate::character::School::Embroiderer {
        let theme =
            ["春衫", "柳叶扣", "双面锦", "玉绷", "满庭芳"][usize::from(progress.look() / 10)];
        ui.text(
            598.,
            301.,
            15.,
            PAPER,
            format!("衣装 {:02}   {theme}", progress.look()),
        );
        ui.text(
            598.,
            332.,
            15.,
            GOLD,
            format!("绷光 {:02}   千丝引", progress.glow()),
        );
    } else if p.school == crate::character::School::Umbrella {
        let theme = [
            "青墨伞客",
            "芦渡烟雨",
            "松烟墨匠",
            "赤霞绯云",
            "沉砚隐士",
            "北溟寒竹",
            "冰镜流云",
            "天阙机巧",
            "九霄紫岚",
            "听雨墨仙",
        ][usize::from(progress.look().saturating_sub(1) / 4)];
        ui.text(
            598.,
            301.,
            15.,
            PAPER,
            format!("衣装 {:02}   {theme}", progress.look()),
        );
        ui.text(
            598.,
            332.,
            15.,
            GOLD,
            format!(
                "伞光 {:02}   {}",
                progress.glow(),
                if p.bag.unlocked.contains(&crate::inventory::Product::Tassel) {
                    "伞柄玉坠"
                } else {
                    "机括墨伞"
                }
            ),
        );
    } else if p.school == crate::character::School::Archer {
        let (armor, aura) = crate::longbow::stage_names(progress);
        ui.text(
            598.,
            301.,
            15.,
            PAPER,
            format!("轻甲 {:02}   {armor}", progress.look()),
        );
        ui.text(
            598.,
            332.,
            15.,
            GOLD,
            format!("弓光 {:02}   {aura}", progress.glow()),
        );
    } else {
        ui.text(
            598.,
            317.,
            16.,
            PAPER,
            format!(
                "甲胄  {}  档      剑光  {}  档",
                progress.look(),
                progress.glow()
            ),
        );
    }
    ui.text(x, 391., 16., MUTED, p.school.definition().scripture);
    ui.text(
        x + 100.,
        390.,
        17.,
        JADE,
        format!("{}  点可用", progress.points()),
    );
    ui.right(
        [550., 386., 280., 29.],
        16.,
        PAPER,
        format!(
            "{}    第 {} 阶",
            p.school.definition().manual,
            progress.tier() + 1
        ),
    );
    ui.primary(28., 449., 199., "Enter     查看武功");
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
        14 => format!("{:.1}%", s.wave * 100.),
        _ => format!("{:.1}%", (s.chain_multiplier(10) - 1.) * 100.),
    }
}
pub fn training(ui: &mut Canvas, profile: &Profile, sel: usize, status: &str, failed: bool) {
    let def = profile.school.definition();
    let p = &profile.progress;
    let heading = def
        .scripture
        .chars()
        .map(|ch| ch.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    ui.title(&heading, "四篇十六门");
    ui.right(
        [405., 22., 245., 34.],
        16.,
        MUTED,
        format!("已修   {} 点", p.spent()),
    );
    ui.right(
        [652., 21., 178., 35.],
        18.,
        GOLD,
        format!("可用   {} 点", p.points()),
    );
    for j in 0..4 {
        let y = 88. + j as f32 * 85.;
        ui.rect(28., y, 35., 76., INK);
        ui.frame(28., y, 35., 76., LINE);
        let mut name = def.chapters[j].chars();
        ui.center(
            [28., y, 35., 76.],
            17.,
            TRIM[j],
            format!("{}\n{}", name.next().unwrap(), name.next().unwrap()),
        );
    }
    for (i, name) in def.qigong.into_iter().enumerate() {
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
            [x + 44., y + 9., 65., 26.],
            14.,
            color,
            format!("{rank} / {MAX_RANK}"),
        );
        ui.center(
            [x, y + 38., 121., 28.],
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
    ui.gradient([x, 88., 242., 331.], PANEL, INK, true);
    ui.frame(x, 88., 242., 331., LINE);
    ui.image(x + 79., 98., 84., 84., ui.glyph(sel));
    ui.center([x, 184., 242., 32.], 23., PAPER, def.qigong[sel]);
    let rank = p.qigong[sel];
    ui.center(
        [x, 222., 242., 21.],
        14.,
        TRIM[sel / 4],
        format!("{}篇    ·    第 {} 重", def.chapters[sel / 4], rank),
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
    ui.center([x, 275., 242., 25.], 15., MUTED, def.traits[sel]);
    let mut next = p.clone();
    let benefit = |r: u8, s| {
        if sel == 15 && profile.school == crate::character::School::Archer {
            format!("{:.2}%", 1.05 * f32::from(r))
        } else {
            effect(sel, s)
        }
    };
    let preview = if rank == MAX_RANK {
        format!("{}    已满", benefit(rank, profile.school.stats(p)))
    } else {
        next.qigong[sel] += 1;
        format!(
            "{}    →    {}",
            benefit(rank, profile.school.stats(p)),
            benefit(rank + 1, profile.school.stats(&next))
        )
    };
    ui.center([x, 306., 242., 27.], 19., JADE, preview);
    if p.points() > 0 && rank < MAX_RANK {
        ui.primary(x + 20., 356., 202., "Enter   修炼一重  ·  1 点");
    } else {
        ui.rect(x + 20., 356., 202., 38., PANEL);
        ui.center(
            [x + 20., 356., 202., 38.],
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
        ui.text(260., 458., 14., MUTED, "城中教头可为你重置气功");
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

pub(super) const TASK_VISIBLE: usize = 6;

pub(super) fn filtered_tasks(
    city: crate::scene::City,
    tab: super::TaskTab,
    q: &crate::quests::Quests,
    level: u16,
) -> Vec<(usize, Quest)> {
    let mut rows: Vec<(usize, Quest)> = Quest::at(city)
        .into_iter()
        .enumerate()
        .filter(|&(_, quest)| tab.matches(quest))
        .collect();
    rows.sort_by_key(|&(idx, quest)| {
        let rank = match q.stage(quest, level) {
            Stage::Deliver => 0,
            Stage::Active(_) => 1,
            Stage::Training => 2,
            Stage::Locked => 3,
            Stage::Done => 4,
        };
        (rank, idx)
    });
    rows
}

pub fn tasks(
    ui: &mut Canvas,
    p: &Profile,
    task_city: Option<crate::scene::City>,
    inspect: Option<usize>,
    tab: super::TaskTab,
    scroll: usize,
) {
    let q = &p.quests;
    let level = p.progress.level;
    let chapters = q.unlocked_chapters(p.city, level);
    let city = task_city.filter(|c| chapters.contains(c)).unwrap_or(p.city);
    let all = Quest::at(city);
    let tracked = q.current_at(city);
    let filtered = filtered_tasks(city, tab, q, level);
    let selected = inspect
        .and_then(|i| all.get(i).copied())
        .filter(|&quest| tab.matches(quest))
        .or_else(|| tracked.filter(|&quest| tab.matches(quest)))
        .or_else(|| filtered.first().map(|&(_, quest)| quest))
        .unwrap_or(all[0]);
    let done = all
        .into_iter()
        .filter(|&k| q.stage(k, level) == Stage::Done)
        .count();
    ui.title("江 湖 委 托", city.title());
    if chapters.len() > 1 {
        for (idx, &chap) in chapters.iter().enumerate() {
            let bx = 236. + idx as f32 * 76.;
            let active_tab = chap == city;
            let has_open = Quest::at(chap)
                .into_iter()
                .any(|k| q.stage(k, u16::MAX) != Stage::Done);
            ui.rect(bx, 22., 70., 28., if active_tab { ACTIVE } else { PANEL });
            ui.frame(bx, 22., 70., 28., if active_tab { JADE } else { LINE });
            ui.center(
                [bx, 22., 70., 28.],
                13.,
                if active_tab {
                    PAPER
                } else if has_open {
                    GOLD
                } else {
                    MUTED
                },
                chap.name(),
            );
            if has_open && !active_tab {
                ui.diamond(bx + 61., 30., 5., GOLD);
            }
            ui.hit(bx, 22., 70., 28., Action::TaskChapter(chap));
        }
    }
    ui.right(
        [540., 22., 290., 32.],
        15.,
        GOLD,
        format!(
            "{}    Lv.{}    已交付 {} / {}",
            p.name,
            level,
            done,
            all.len()
        ),
    );
    ui.bar(698., 60., 131., 3., done as f32 / all.len() as f32, JADE);
    for (k, item) in super::TaskTab::ALL.into_iter().enumerate() {
        let tx = 28. + k as f32 * 101.;
        let count = all.into_iter().filter(|&t| item.matches(t)).count();
        let active = item == tab;
        ui.rect(tx, 88., 96., 26., if active { ACTIVE } else { PANEL });
        if active {
            ui.rect(
                tx,
                112.,
                96.,
                2.,
                if item == super::TaskTab::Side {
                    JADE
                } else {
                    GOLD
                },
            );
        }
        ui.center(
            [tx, 88., 96., 26.],
            13.,
            if active { PAPER } else { MUTED },
            format!("{} {count}", item.label()),
        );
        ui.hit(tx, 88., 96., 26., Action::TaskTab(item));
    }
    let max_scroll = filtered.len().saturating_sub(TASK_VISIBLE);
    let offset = scroll.min(max_scroll);
    let has_scroll = filtered.len() > TASK_VISIBLE;
    let row_w = if has_scroll { 289. } else { 298. };
    let stride = 49.0_f32;
    let height = 43.0_f32;
    for (slot, &(city_idx, quest)) in filtered.iter().skip(offset).take(TASK_VISIBLE).enumerate() {
        let y = 120. + slot as f32 * stride;
        let middle = y + (height * 0.5).floor();
        let focused = quest == selected;
        let tracking = tracked == Some(quest);
        let d = quest.details();
        let stage = q.stage(quest, level);
        let (tag, color) = stage_tag(stage);
        let badge = if quest.kind().is_main() { GOLD } else { JADE };
        ui.rect(28., y, row_w, height, if focused { ACTIVE } else { PANEL });
        if focused {
            ui.frame(28., y, row_w, height, JADE);
            ui.rect(28., y, 3., height, badge);
        }
        if let Stage::Active(n) = stage {
            ui.bar(
                68.,
                y + height - 6.,
                162.,
                2.,
                n as f32 / d.target as f32,
                badge,
            );
        }
        if stage == Stage::Deliver {
            ui.rect(240., middle - 12., 68., 25., JADE.with_alpha(0.12));
            ui.frame(240., middle - 12., 68., 25., JADE.with_alpha(0.38));
        }
        ui.diamond(
            49.,
            middle,
            9.,
            if tracking {
                badge
            } else {
                badge.with_alpha(0.55)
            },
        );
        if !tracking {
            ui.diamond(49., middle, 5., DARK);
        }
        ui.text(
            68.,
            middle - 9.,
            15.,
            if focused { PAPER } else { MUTED },
            d.name,
        );
        ui.right(
            [180., y, 54., height],
            12.,
            MUTED,
            format!("Lv.{}", d.level),
        );
        ui.right([244., y, 60., height], 13., color, tag);
        ui.hit(28., y, row_w, height, Action::Inspect(city_idx));
    }
    if has_scroll {
        let track_h = TASK_VISIBLE as f32 * stride - 6.;
        let thumb_h = (track_h * TASK_VISIBLE as f32 / filtered.len() as f32).max(24.);
        let thumb_y = 120. + (track_h - thumb_h) * (offset as f32 / max_scroll.max(1) as f32);
        ui.rect(322., 120., 4., track_h, PANEL);
        ui.rect(322., thumb_y, 4., thumb_h, GOLD.with_alpha(0.72));
    }
    let d = selected.details();
    let stage = q.stage(selected, level);
    let x = 346.;
    ui.rect(x, 88., 490., 329., INK);
    ui.scene(x, 88., 490., 85., Rect::new(235., 317., 1085., 465.));
    ui.gradient(
        [x, 88., 490., 85.],
        DARK,
        Color::srgba_u8(17, 40, 45, 28),
        false,
    );
    ui.text(368., 100., 25., PAPER, d.name);
    let (tag, color) = stage_tag(stage);
    if tracked == Some(selected) {
        ui.rect(711., 104., 102., 27., INK.with_alpha(0.84));
        ui.frame(711., 104., 102., 27., GOLD);
        ui.center([711., 104., 102., 27.], 14., GOLD, "正在追踪");
    }
    ui.text(
        369.,
        139.,
        14.,
        color,
        format!(
            "{}     ·     Lv.{}     ·     {}",
            selected.kind().label(),
            d.level,
            tag
        ),
    );
    ui.text(369., 192., 14., MUTED, "委托目标");
    let (person, place, _) = d.npc.at(city);
    ui.right(
        [554., 184., 260., 31.],
        14.,
        JADE,
        format!("{place}   ·   {person}"),
    );
    ui.text(369., 223., 16., PAPER, d.task);
    let count = match stage {
        Stage::Active(n) => n,
        Stage::Done | Stage::Deliver => d.target,
        _ => 0,
    };
    ui.right(
        [660., 216., 152., 32.],
        17.,
        GOLD,
        format!("{}  /  {}", count, d.target),
    );
    ui.bar(369., 256., 444., 5., count as f32 / d.target as f32, JADE);
    let detail = q.briefing(selected, level);
    ui.text(
        369.,
        278.,
        15.,
        if stage == Stage::Deliver { JADE } else { MUTED },
        detail,
    );
    ui.rect(369., 321., 444., 1., LINE);
    if stage == Stage::Deliver {
        let (line, color) = if city != p.city {
            (format!("回{} · {place}找{person}交付", city.name()), GOLD)
        } else {
            // Preview the actual hand-in on copies. Cargo consumes the three tags
            // first and can free the slot needed by its own reward.
            let mut preview = p.progress.clone();
            match q
                .clone()
                .deliver_at(city, selected, d.npc, &mut preview, &mut p.bag.clone())
            {
                Err(reason) => (format!("{reason}，可稍后交付"), RED),
                Ok(()) if preview.level > level => (
                    format!(
                        "预计升至 Lv.{}    气功 +{}",
                        preview.level,
                        preview.points() - p.progress.points()
                    ),
                    GOLD,
                ),
                Ok(()) => ("可领取全部酬谢".into(), JADE),
            }
        };
        ui.right([508., 331., 304., 26.], 14., color, line);
    }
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
    ui.key(28., 456., 44., "↑↓");
    ui.text(78., 458., 13., MUTED, "查阅");
    if chapters.len() > 1 {
        ui.key(114., 456., 44., "←→");
        ui.text(164., 458., 13., MUTED, "章节");
        ui.key(200., 456., 44., "Tab");
        ui.text(250., 458., 13., MUTED, "分类");
        ui.diamond(304., 467., 7., GOLD);
        ui.text(317., 458., 13., MUTED, "主线");
        ui.diamond(366., 467., 7., JADE);
        ui.text(379., 458., 13., MUTED, "支线");
    } else {
        ui.key(128., 456., 53., "← →");
        ui.text(190., 458., 14., MUTED, "切换分类");
        ui.diamond(286., 467., 8., GOLD);
        ui.text(301., 458., 14., MUTED, "主线");
        ui.diamond(353., 467., 8., JADE);
        ui.text(368., 458., 14., MUTED, "支线");
    }
    let caption = match inspect {
        None => "Enter    切换追踪",
        Some(_) if matches!(stage, Stage::Done | Stage::Locked) => "",
        Some(_) if tracked == Some(selected) => "Enter    取消追踪",
        _ => "Enter    追踪此项",
    };
    if !caption.is_empty() {
        ui.primary(533., 449., 178., caption)
    }
    ui.close();
}
