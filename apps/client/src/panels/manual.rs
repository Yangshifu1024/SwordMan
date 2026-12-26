//! Inspect the current school's whole move list. Previewing a form never
//! equips it or changes the player's saved level or training.
use super::paper::*;
use crate::{
    character::Character,
    combat::Strike,
    progression::{Progress, SKILL_LEVELS},
    settings::Settings,
};
use bevy::prelude::*;

const COLUMNS: usize = 3;
const ACCENTS: [Color; COLUMNS] = [
    JADE,
    Color::srgb_u8(255, 172, 109),
    Color::srgb_u8(184, 178, 255),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub tier: usize,
    pub slot: usize,
}

impl Selection {
    pub fn current(p: &Progress) -> Self {
        Self {
            tier: p.tier(),
            slot: 0,
        }
    }

    pub fn navigate(&mut self, keys: &ButtonInput<KeyCode>) {
        use KeyCode::*;
        let direction =
            |forward, back| keys.just_pressed(forward) as isize - keys.just_pressed(back) as isize;
        self.tier = (self.tier as isize + direction(ArrowDown, ArrowUp))
            .rem_euclid(SKILL_LEVELS.len() as isize) as usize;
        self.slot = (self.slot as isize + direction(ArrowRight, ArrowLeft))
            .rem_euclid(COLUMNS as isize) as usize;
    }
}

fn preview(p: &Progress, tier: usize) -> Progress {
    Progress {
        level: SKILL_LEVELS[tier],
        ..p.clone()
    }
}

pub fn render(ui: &mut Canvas, c: &Character, p: &Progress, settings: &Settings, focus: Selection) {
    let active = p.tier();
    let next = SKILL_LEVELS.get(active + 1).map_or_else(
        || "已达当前最高阶".into(),
        |lv| format!("下一阶    Lv.{lv}"),
    );
    ui.title(
        if c.school == crate::character::School::Embroiderer {
            "穿 花 针 诀"
        } else if c.school == crate::character::School::Umbrella {
            "听 雨 伞 诀"
        } else if c.school == crate::character::School::Archer {
            "逐 月 弓 诀"
        } else {
            "重 剑 武 诀"
        },
        "",
    );
    ui.rect(225., 29., 1., 22., LINE);
    ui.text(
        245.,
        31.,
        15.,
        JADE,
        format!("{}   ·   第 {} 阶", c.school.definition().name, active + 1),
    );
    ui.text(
        389.,
        31.,
        15.,
        MUTED,
        format!(
            "已习得    {} / {}  式",
            (active + 1) * COLUMNS,
            SKILL_LEVELS.len() * COLUMNS
        ),
    );
    ui.right([585., 22., 247., 36.], 16., GOLD, next);
    let slots = c.slots();
    ui.center([26., 79., 59., 24.], 14., MUTED, "等级");
    for (slot, name) in slots.map(Strike::base_name).into_iter().enumerate() {
        let x = 89. + 147. * slot as f32;
        ui.key(x + 1., 81., 75., &settings.key_label(slot + 5));
        ui.center([x + 77., 79., 61., 24.], 16., ACCENTS[slot], name);
    }
    for (tier, &level) in SKILL_LEVELS.iter().enumerate() {
        let at_level = preview(p, tier);
        let y = 111. + 45. * tier as f32;
        let current = tier == active;
        let learned = tier <= active;
        let (bg, fg) = if current {
            (ACTIVE, PAPER)
        } else if learned {
            (PANEL, PAPER)
        } else {
            (INK, MUTED)
        };
        if current {
            ui.rect(28., y, 3., 41., JADE);
            ui.center([32., y + 1., 52., 20.], 14., JADE, format!("Lv.{level}"));
            ui.center([32., y + 20., 52., 19.], 12., JADE, "当前");
        } else {
            ui.center([26., y, 59., 41.], 14., fg, format!("Lv.{level}"));
        }
        for (slot, kind) in slots.into_iter().enumerate() {
            let x = 89. + 147. * slot as f32;
            let at = Selection { tier, slot };
            let selected = focus == at;
            ui.rect(x, y, 142., 41., bg);
            ui.image(
                x + 4.,
                y + 3.,
                35.,
                35.,
                ui.skills.0[tier][kind.icon(false)].clone(),
            );
            if !learned && !selected {
                ui.rect(x + 4., y + 3., 35., 35., Color::srgba_u8(5, 23, 30, 76));
            }
            if selected {
                ui.frame(x, y, 142., 41., GOLD);
                ui.diamond(x + 134., y + 20., 5., GOLD);
            }
            ui.center(
                [x + 39., y, 92., 41.],
                16.,
                if selected { GOLD } else { fg },
                kind.skill(&at_level).name,
            );
            ui.hit(x, y, 142., 41., Action::Form(at));
        }
    }
    detail(ui, slots[focus.slot], p, focus);
    ui.primary(28., 449., 170., "Enter    查看属性");
    ui.text(221., 457., 15., MUTED, "方向键或点选招式查看详情");
    ui.image(470., 451., 32., 32., ui.skills.0[0][5].clone());
    ui.key(508., 456., 72., &settings.key_label(9));
    ui.text(
        588.,
        457.,
        14.,
        JADE,
        format!("归燕诀   {} 秒回城", crate::recall::TICKS / 60),
    );
    ui.close();
}

// Use the same derived ranges (including the player's qigong) as a live swing.
fn ranges(kind: Strike, progress: &Progress) -> (String, String) {
    use Strike::*;
    let skill = kind.skill(progress);
    let (primary, secondary) = match kind {
        Needle | SkyNeedle => (
            format!("射程 {:.2} 米", skill.reach),
            "每针留线三秒，同人可叠三针".into(),
        ),
        Weave | SkyWeave => (
            format!("滑步 {:.2} 米", skill.distance),
            "落步时绷线，不消耗针脚".into(),
        ),
        Cinch | SkyCinch => (
            format!("半宽 {:.2} 米", skill.reach),
            "最多六人，交叉收线增伤一成".into(),
        ),
        Ink | SkyInk => (
            format!("气刃 {:.2} 米", skill.reach),
            "持伞空中按住缓降".into(),
        ),
        Vortex | SkyVortex => (
            format!("半径 {:.2} 米", skill.reach),
            "投出 4.8 米，归手后可再投".into(),
        ),
        Breeze | SkyBreeze => (
            format!("推退 {:.2} 米", skill.reach),
            format!("滑步 {:.2} 米", skill.distance),
        ),
        Volley | SkyVolley => (
            format!("射程   {:.2} 米", skill.reach),
            format!(
                "最多 {} 人  ·  按住连射，空中三箭",
                crate::archery::cap(skill.tier)
            ),
        ),
        Pierce | SkyPierce => (
            format!("满弦   {:.2} 米", skill.reach),
            format!(
                "{} 步蓄满  ·  最多 {} 人",
                crate::archery::full_at(skill.tier),
                crate::archery::cap(skill.tier)
            ),
        ),
        Retreat | SkyRetreat => (
            format!("箭程   {:.2} 米", skill.reach),
            format!(
                "最多 {} 人  ·  后撤 {:.2} 米",
                crate::archery::cap(skill.tier),
                skill.distance
            ),
        ),
        Heavy => (
            format!("剑锋  {:.2} 米", skill.reach),
            format!(
                "震地半径   {:.2} 米   ·   全周",
                Plunge.skill(progress).reach
            ),
        ),
        Dash => (
            format!("终点  {:.2} 米", skill.reach),
            format!("突进距离   {:.2} 米   ·   八向", skill.distance),
        ),
        _ => {
            let reaches =
                [Light, Return, Rising, Air1, Air2, Air3].map(|s| s.skill(progress).reach);
            let low = reaches.into_iter().fold(f32::INFINITY, f32::min);
            let high = reaches.into_iter().fold(0., f32::max);
            (
                format!("六段  {low:.2}～{high:.2} 米"),
                "地面三斩挑飞，空中再接三斩".into(),
            )
        }
    };
    (format!("{primary}   ·   {:.0}°", skill.degrees), secondary)
}

fn detail(ui: &mut Canvas, kind: Strike, p: &Progress, focus: Selection) {
    let Selection { tier, slot } = focus;
    let at_level = preview(p, tier);
    let skill = kind.skill(&at_level);
    let (range, extra) = ranges(kind, &at_level);
    let color = ACCENTS[slot];
    let state = match tier.cmp(&p.tier()) {
        std::cmp::Ordering::Equal => "当前招式".into(),
        std::cmp::Ordering::Less => "已习得".into(),
        std::cmp::Ordering::Greater => format!("Lv.{}  解锁", SKILL_LEVELS[tier]),
    };
    ui.gradient([545., 83., 291., 340.], PANEL, DARK, true);
    ui.frame(545., 83., 291., 340., LINE);
    ui.rect(545., 83., 291., 2., color);
    ui.image(
        562.,
        100.,
        80.,
        80.,
        ui.skills.0[tier][kind.icon(false)].clone(),
    );
    ui.text(
        656.,
        99.,
        14.,
        color,
        format!("第 {} 阶    ·    {state}", tier + 1),
    );
    ui.text(656., 119., 25., PAPER, skill.name);
    ui.text(
        656.,
        155.,
        14.,
        MUTED,
        format!("冷却    {:.1} 秒", kind.cooldown() as f32 / 60.),
    );
    ui.text(563., 193., 16., color, skill.effect);
    ui.text(563., 222., 15., PAPER, range);
    ui.text(563., 247., 15., PAPER, extra);
    ui.rect(563., 280., 255., 1., LINE);
    ui.diamond(567., 303., 6., GOLD);
    if tier > 0 {
        let previous = preview(p, tier - 1);
        let old = kind.skill(&previous);
        let (range, secondary) = ranges(kind, &previous);
        ui.text(580., 292., 16., GOLD, format!("上一阶     {}", old.name));
        ui.text(563., 322., 15., MUTED, old.effect);
        ui.text(563., 350., 15., MUTED, range);
        if matches!(kind, Strike::Heavy | Strike::Dash) {
            ui.text(563., 378., 15., MUTED, secondary);
        }
    } else {
        ui.text(580., 292., 16., GOLD, "起手要领");
        let hints = if p.school == crate::character::School::Embroiderer {
            [
                ["按住连出三针。", "优先穿引不同目标，", "单人可叠三针。"],
                ["侧身滑步改变线形。", "让末段穿过首段，", "交点会亮起花结。"],
                ["合指收线，牵向末针。", "花结增伤一成，", "改向交点牵引。"],
            ]
        } else if p.school == crate::character::School::Umbrella {
            [
                ["按住连发三段气刃。", "伞离手时改用指诀，", "此时无法缓降。"],
                [
                    "掷伞后可接两轮三弄。",
                    "侧移调整归伞路线，",
                    "空中施放落在脚下。",
                ],
                [
                    "沿移动方向滑步推敌。",
                    "九十级后朝悬停伞滑步",
                    "可延长一次切割。",
                ],
            ]
        } else {
            [
                [
                    "连按或按住出招，第三斩命中",
                    "挑飞目标后可继续追击。",
                    "空中可接重劈震地。",
                ],
                [
                    "地面重劈命中前方的目标。",
                    "在空中施放，落地时震退",
                    "周围的敌人。",
                ],
                [
                    "配合方向键突进至目标身前，",
                    "收招时向前劈斩。",
                    "遇到墙壁会提前停下。",
                ],
            ]
        };
        for (row, line) in hints[slot].iter().enumerate() {
            ui.text(563., 322. + row as f32 * 27., 15., MUTED, *line);
        }
    }
}
