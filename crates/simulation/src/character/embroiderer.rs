//! Embroidery. Timing is in 60 Hz steps and distances in metres.
use super::{Weapon, definition::*};
use crate::combat::{COOLDOWN, Strike::*};
pub(super) static NEEDLES: WeaponDef = WeaponDef {
    kind: WeaponKind::NeedleSet,
    name: "千丝引",
    equip: Weapon::NeedleSet,
};

pub(super) static SCHOOL: SchoolDef = SchoolDef {
    enabled: true,
    name: "绣娘",
    manual: "穿花针诀",
    scripture: "锦心经",
    model: "embedded://swordman/kestrel.glb",
    mount: Mount {
        grip: "NeedleGrip",
        weapon: "NeedleSet",
        tip: "NeedleTip",
    },
    weapons: &[WeaponKind::NeedleSet],
    starter: &NEEDLES,
    slots: [Needle, Weave, Cinch],
    chapters: ["外功", "内功", "身法", "针黹"],
    qigong: [
        "透骨针",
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
        "引丝",
        "巧手",
        "金缕",
        "绵绵",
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
        "飞针射程",
        "飞针速度",
        "收线伤害",
        "十层连击增伤",
    ],
    growth: Growth {
        life: 86,
        life_per_level: 10,
        life_quadratic: 9,
        life_divisor: 40,
        attack: 21,
        attack_per_level: 21,
        attack_per_enhancement: 21,
        attack_divisor: 10,
        defense: 4,
        defense_divisor: 20,
        defense_growth: 18,
        crit: 0.07,
        crit_damage: 1.55,
        dodge: 0.06,
        speed: 5.85,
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
        wave: 0.014,
        chain_bonus: 0.001,
    },
    combo: None,
};
pub(super) static NEEDLE: TechniqueDef = TechniqueDef {
    ground: Needle,
    airborne: SkyNeedle,
    icons: [20, 23],
    hold: true,
    cooldown: COOLDOWN,
    grades: [
        Grade {
            name: "飞针走线",
            effect: "三针优先分向不同敌人",
            degrees: 100.0,
            range: Range::Arrow {
                reach: 5.8,
                retreat: 0.0,
            },
        },
        Grade {
            name: "双面绣",
            effect: "第三针增伤",
            degrees: 100.0,
            range: Range::Arrow {
                reach: 5.8,
                retreat: 0.0,
            },
        },
        Grade {
            name: "穿柳",
            effect: "针路延长",
            degrees: 100.0,
            range: Range::Arrow {
                reach: 6.2,
                retreat: 0.0,
            },
        },
        Grade {
            name: "织霞",
            effect: "扇面扩至一百一十度",
            degrees: 110.0,
            range: Range::Arrow {
                reach: 6.2,
                retreat: 0.0,
            },
        },
        Grade {
            name: "金错针",
            effect: "末针打断普通敌人",
            degrees: 110.0,
            range: Range::Arrow {
                reach: 6.2,
                retreat: 0.0,
            },
        },
        Grade {
            name: "回文锦",
            effect: "再延长针路",
            degrees: 110.0,
            range: Range::Arrow {
                reach: 6.6,
                retreat: 0.0,
            },
        },
        Grade {
            name: "云锦天成",
            effect: "出针时移速保留八成半",
            degrees: 110.0,
            range: Range::Arrow {
                reach: 6.6,
                retreat: 0.0,
            },
        },
    ],
};
pub(super) static WEAVE: TechniqueDef = TechniqueDef {
    ground: Weave,
    airborne: SkyWeave,
    icons: [21, 24],
    hold: false,
    cooldown: COOLDOWN,
    grades: [
        Grade {
            name: "穿花引蝶",
            effect: "滑步带线，末段绷击",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.45,
                retreat: 3.0,
            },
        },
        Grade {
            name: "逐芳",
            effect: "绷击增伤",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.45,
                retreat: 3.0,
            },
        },
        Grade {
            name: "分水",
            effect: "丝线加宽",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 3.0,
            },
        },
        Grade {
            name: "折枝",
            effect: "绷线后短暂加速",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 3.0,
            },
        },
        Grade {
            name: "游龙绣",
            effect: "再增绷击威力",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 3.0,
            },
        },
        Grade {
            name: "过锦桥",
            effect: "滑步延长",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 3.25,
            },
        },
        Grade {
            name: "蝶归巢",
            effect: "绷击减速普通敌人",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 3.25,
            },
        },
    ],
};
pub(super) static CINCH: TechniqueDef = TechniqueDef {
    ground: Cinch,
    airborne: SkyCinch,
    icons: [22, 25],
    hold: false,
    cooldown: COOLDOWN,
    grades: [
        Grade {
            name: "千丝收网",
            effect: "牵向末针，交叉时牵向花结",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.45,
                retreat: 0.0,
            },
        },
        Grade {
            name: "并蒂莲",
            effect: "收线增伤",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.45,
                retreat: 0.0,
            },
        },
        Grade {
            name: "双钱结",
            effect: "加强末针牵引",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.45,
                retreat: 0.0,
            },
        },
        Grade {
            name: "疏影",
            effect: "丝线加宽",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 0.0,
            },
        },
        Grade {
            name: "透锦",
            effect: "多人中针时穿透半甲",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 0.0,
            },
        },
        Grade {
            name: "百花扣",
            effect: "加强花结牵引",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 0.0,
            },
        },
        Grade {
            name: "牡丹结",
            effect: "成花打断普通敌人",
            degrees: 360.0,
            range: Range::Arrow {
                reach: 0.5,
                retreat: 0.0,
            },
        },
    ],
};
