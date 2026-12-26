//! Shipped heavy-sword content. Distances in metres, angles in degrees and
//! action windows in fixed 60 Hz ticks. No localized string selects behavior.
use super::{Weapon, definition::*};
use crate::combat::{ARC, COOLDOWN, LIFE, RADIUS, Strike::*};

pub(super) static DAYBREAK: WeaponDef = WeaponDef {
    kind: WeaponKind::Greatsword,
    name: "破晓",
    equip: Weapon::Daybreak,
};

pub(super) static SCHOOL: SchoolDef = SchoolDef {
    enabled: true,
    name: "剑客",
    manual: "重剑武诀",
    scripture: "太玄剑经",
    model: "embedded://swordman/kestrel.glb",
    mount: Mount {
        grip: "Grip",
        weapon: "Sword",
        tip: "Blade",
    },
    weapons: &[WeaponKind::Greatsword],
    starter: &DAYBREAK,
    slots: [CHAIN.ground, HEAVY.ground, DASH.ground],
    chapters: ["外功", "内功", "身法", "剑意"],
    qigong: [
        "力劈华山",
        "破甲劲",
        "凝神诀",
        "贯虹劲",
        "培元功",
        "铁布衫",
        "回春诀",
        "长生诀",
        "踏雪无痕",
        "移形换影",
        "燕子三抄水",
        "流星赶月",
        "横扫千军",
        "举重若轻",
        "剑荡八荒",
        "万剑归宗",
    ],
    traits: [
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
    ],
    growth: Growth {
        life: LIFE,
        life_per_level: 12,
        life_quadratic: 1,
        life_divisor: 4,
        attack_divisor: 1,
        defense_divisor: 10,
        defense_growth: 10,
        attack: 20,
        attack_per_level: 2,
        attack_per_enhancement: 2,
        defense: 5,
        crit: 0.05,
        crit_damage: 1.5,
        dodge: 0.03,
        speed: crate::movement::SPEED,
        look_interval: 5,
        glow_interval: 5,
    },
    training: Training {
        attack: 2,
        penetration: 0.02,
        crit: 0.01,
        crit_damage: 0.05,
        life_percent: 2,
        defense: 2,
        regen: 1,
        healing: 0.02,
        speed: 0.008,
        dodge: 0.01,
        air: 0.005,
        dash: 0.01,
        reach: 0.01,
        attack_speed: 0.01,
        wave: 0.01,
        chain_bonus: 0.001,
    },
    combo: Some(Combo {
        ground: [Light, Return, Rising],
        air: [Air1, Air2, Air3],
        windows: [(12, 19), (14, 21)],
        launch_follow: 13,
        air_follow: 10,
    }),
};

const fn chain(name: &'static str, effect: &'static str, degrees: f32, multiplier: f32) -> Grade {
    Grade {
        name,
        effect,
        degrees,
        range: Range::Combo { multiplier },
    }
}
const fn cleave(
    name: &'static str,
    effect: &'static str,
    degrees: f32,
    radius: f32,
    wave: f32,
) -> Grade {
    Grade {
        name,
        effect,
        degrees,
        range: Range::Cleave { radius, wave },
    }
}
const fn rush(
    name: &'static str,
    effect: &'static str,
    degrees: f32,
    radius: f32,
    distance: f32,
) -> Grade {
    Grade {
        name,
        effect,
        degrees,
        range: Range::Rush { radius, distance },
    }
}

pub(super) static CHAIN: TechniqueDef = TechniqueDef {
    ground: Light,
    airborne: Air1,
    icons: [0, 6],
    hold: true,
    cooldown: COOLDOWN,
    grades: [
        chain("连斩", "三斩挑飞，空中追斩", ARC, 1.),
        chain("拂柳三叠", "第二刀聚拢敌人", 130., 1.05),
        chain("回澜剑", "首刀也能聚拢敌人", 140., 1.10),
        chain("游龙出水", "挑飞高度趋于一致", 150., 1.15),
        chain("风卷流云", "空中第二刀聚拢敌人", 160., 1.20),
        chain("天河倒悬", "空中终斩延长悬停", 170., 1.25),
        chain("万川归海", "空中终斩将敌人聚至脚下", 180., 1.30),
    ],
};

pub(super) static HEAVY: TechniqueDef = TechniqueDef {
    ground: Heavy,
    airborne: Plunge,
    icons: [1, 7],
    hold: false,
    cooldown: COOLDOWN,
    grades: [
        cleave("重劈", "举剑劈下，震地击飞", 140., 2.37, RADIUS),
        cleave("裂石斩", "剑锋正中与震地内圈增伤", 145., 2.50, 4.0),
        cleave("断崖式", "重击与震地外圈使敌人踉跄", 150., 2.65, 4.4),
        cleave("撼岳斩", "砸落浮空目标，震地追加坠伤", 155., 2.80, 4.8),
        cleave("崩山劲", "重击与震地内圈降低护体", 160., 2.95, 5.2),
        cleave("地裂天惊", "裂纹使敌人减速", 170., 3.10, 5.6),
        cleave("一剑开山", "命中正中时全范围增伤", 180., 3.30, 6.0),
    ],
};

pub(super) static DASH: TechniqueDef = TechniqueDef {
    ground: Dash,
    airborne: Dash,
    icons: [2, 2],
    hold: false,
    cooldown: COOLDOWN,
    grades: [
        rush("突进", "突进下劈", 86., 2.42, 1.2),
        rush("追风步", "剑锋斩中沿途敌人", 90., 2.50, 1.5),
        rush("穿林斩", "沿途敌人短暂硬直", 96., 2.60, 1.8),
        rush("飞燕掠水", "沿途敌人聚向中线", 102., 2.70, 2.1),
        rush("逐电式", "终点斩打断蓄力", 108., 2.80, 2.4),
        rush("奔雷破阵", "终点斩使正面敌人失衡", 114., 2.90, 2.7),
        rush("长虹贯日", "沿途敌人被带向终点", 120., 3.00, 3.0),
    ],
};
