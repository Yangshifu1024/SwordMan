//! Raincaller. Timing is in 60 Hz steps and distances in metres.
use super::{Weapon, definition::*};
use crate::combat::{COOLDOWN, Strike::*};
pub(super) static PARASOL: WeaponDef = WeaponDef {
    kind: WeaponKind::Umbrella,
    name: "听雨",
    equip: Weapon::Raincaller,
};

pub(super) static SCHOOL: SchoolDef = SchoolDef {
    enabled: true,
    name: "伞客",
    manual: "听雨伞诀",
    scripture: "流云奇经",
    model: "embedded://swordman/raincaller.glb",
    mount: Mount {
        grip: "UmbrellaGrip",
        weapon: "Umbrella",
        tip: "CanopyOpen",
    },
    weapons: &[WeaponKind::Umbrella],
    starter: &PARASOL,
    slots: [Ink, Vortex, Breeze],
    chapters: ["外功", "内功", "身法", "机巧"],
    qigong: [
        "沉机",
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
        "流风",
        "轻拢",
        "旋云",
        "连绵",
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
        "空中机动",
        "滑步距离与伤害",
        "气刃射程与旋伞半径",
        "三弄速度",
        "旋伞与归伞伤害",
        "十层连击增伤",
    ],
    growth: Growth {
        life: 90,
        life_per_level: 11,
        life_quadratic: 9,
        life_divisor: 40,
        attack: 21,
        attack_per_level: 21,
        attack_per_enhancement: 21,
        attack_divisor: 10,
        defense: 4,
        defense_divisor: 20,
        defense_growth: 19,
        crit: 0.06,
        crit_damage: 1.55,
        dodge: 0.05,
        speed: 5.76,
        look_interval: 5,
        glow_interval: 5,
    },
    training: Training {
        attack: 21,
        penetration: 0.02,
        crit: 0.011,
        crit_damage: 0.046,
        life_percent: 2,
        defense: 2,
        regen: 1,
        healing: 0.02,
        speed: 0.009,
        dodge: 0.01,
        air: 0.008,
        dash: 0.01,
        reach: 0.01,
        attack_speed: 0.01,
        wave: 0.016,
        chain_bonus: 0.001,
    },
    combo: None,
};
pub(super) static INK: TechniqueDef = TechniqueDef {
    ground: Ink,
    airborne: SkyInk,
    icons: [14, 17],
    hold: true,
    cooldown: COOLDOWN,
    grades: [
        Grade {
            name: "墨羽三弄",
            effect: "离手改指诀，空中持伞缓降",
            degrees: 70.,
            range: Range::Arrow {
                reach: 4.80,
                retreat: 0.00,
            },
        },
        Grade {
            name: "烟岚三叠",
            effect: "第三段威力提高",
            degrees: 70.,
            range: Range::Arrow {
                reach: 5.00,
                retreat: 0.00,
            },
        },
        Grade {
            name: "竹影分花",
            effect: "气刃扩至八十度",
            degrees: 80.,
            range: Range::Arrow {
                reach: 5.20,
                retreat: 0.00,
            },
        },
        Grade {
            name: "听雨穿林",
            effect: "末段打断普通怪",
            degrees: 80.,
            range: Range::Arrow {
                reach: 5.40,
                retreat: 0.00,
            },
        },
        Grade {
            name: "墨浪翻飞",
            effect: "末段轻聚怪",
            degrees: 80.,
            range: Range::Arrow {
                reach: 5.60,
                retreat: 0.00,
            },
        },
        Grade {
            name: "细雨无声",
            effect: "穿透目标加一",
            degrees: 80.,
            range: Range::Arrow {
                reach: 5.80,
                retreat: 0.00,
            },
        },
        Grade {
            name: "烟雨平生",
            effect: "三段均向中线聚怪",
            degrees: 80.,
            range: Range::Arrow {
                reach: 6.00,
                retreat: 0.00,
            },
        },
    ],
};
pub(super) static VORTEX: TechniqueDef = TechniqueDef {
    ground: Vortex,
    airborne: SkyVortex,
    icons: [15, 18],
    hold: false,
    cooldown: COOLDOWN,
    grades: [
        Grade {
            name: "旋伞留云",
            effect: "掷伞牵引四跳，追身归伞",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.60,
                retreat: 0.00,
            },
        },
        Grade {
            name: "回风旋伞",
            effect: "切割与回程增强",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.80,
                retreat: 0.00,
            },
        },
        Grade {
            name: "落花聚云",
            effect: "内圈增伤与牵引增强",
            degrees: 360.,
            range: Range::Arrow {
                reach: 3.00,
                retreat: 0.00,
            },
        },
        Grade {
            name: "绕梁凝云",
            effect: "回程穿刺加宽",
            degrees: 360.,
            range: Range::Arrow {
                reach: 3.20,
                retreat: 0.00,
            },
        },
        Grade {
            name: "碧落绞云",
            effect: "二、四跳破甲",
            degrees: 360.,
            range: Range::Arrow {
                reach: 3.40,
                retreat: 0.00,
            },
        },
        Grade {
            name: "千重墨漩",
            effect: "伞内持续减速",
            degrees: 360.,
            range: Range::Arrow {
                reach: 3.60,
                retreat: 0.00,
            },
        },
        Grade {
            name: "千山暮雪",
            effect: "回程汇聚沿途目标",
            degrees: 360.,
            range: Range::Arrow {
                reach: 3.80,
                retreat: 0.00,
            },
        },
    ],
};
pub(super) static BREEZE: TechniqueDef = TechniqueDef {
    ground: Breeze,
    airborne: SkyBreeze,
    icons: [16, 19],
    hold: false,
    cooldown: COOLDOWN,
    grades: [
        Grade {
            name: "借风移步",
            effect: "滑步推退近敌",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.00,
                retreat: 2.50,
            },
        },
        Grade {
            name: "掠水轻移",
            effect: "附带减速",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.15,
                retreat: 2.65,
            },
        },
        Grade {
            name: "扶摇步",
            effect: "收势提速",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.30,
                retreat: 2.80,
            },
        },
        Grade {
            name: "踏伞归云",
            effect: "朝驻场伞滑步增一跳",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.45,
                retreat: 2.95,
            },
        },
        Grade {
            name: "惊鸿掠雨",
            effect: "震断普通怪蓄力",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.60,
                retreat: 3.10,
            },
        },
        Grade {
            name: "流风回雪",
            effect: "原地留减速雾",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.75,
                retreat: 3.25,
            },
        },
        Grade {
            name: "踏风归鸿",
            effect: "接伞时短暂护体",
            degrees: 360.,
            range: Range::Arrow {
                reach: 2.90,
                retreat: 3.40,
            },
        },
    ],
};
