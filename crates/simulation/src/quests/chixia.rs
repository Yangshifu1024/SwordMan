//! Chapter-two contracts for Chixia City and its three surrounding fields.
//! Uses pure wuxia hydrology, sluice mechanisms, caravan escort and outlaw themes.
use super::{Details, Item, Npc, Quest, Quest::*, QuestKind, Quests, Region, Stack, Stage};
use crate::scene::City::Chixia;
use bevy::prelude::{Vec2, vec2};

#[cfg(test)]
mod tests;

pub(super) const QUESTS: &[Quest] = &[
    Letter,
    Cart,
    DryCanal,
    PoplarRope,
    NightMarket,
    RedForge,
    WaterMap,
    SandTrial,
    CanyonLedger,
    RedRaiders,
    Oasis,
    OasisSeeds,
    CanyonBlade,
    CamelBells,
    DuneSluice,
    WindShelter,
    Sluice,
    DuneScorpion,
    StoneDial,
    WaterAtlas,
    SandMastery,
    GateKey,
    Sun,
    BronzeLion,
];

pub(super) const fn kind(q: Quest) -> QuestKind {
    use QuestKind::*;
    match q {
        Letter | Cart | DryCanal | WaterMap | CanyonLedger | Oasis | DuneSluice | Sluice
        | StoneDial | GateKey | Sun => Main,
        PoplarRope | NightMarket | OasisSeeds | CamelBells | WindShelter | WaterAtlas => Folk,
        RedForge | SandTrial | SandMastery => Martial,
        RedRaiders | CanyonBlade | DuneScorpion | BronzeLion => Bounty,
        _ => Main,
    }
}

pub(super) fn details(q: Quest) -> Details {
    use Item::{JadePill, LargePill, Sand};
    use Npc::*;
    let (name, level, task, inspections, kills, npc, xp, gold, item, count) = match q {
        Letter => (
            "复航来信",
            50,
            "赤霞驿 · 交付来信",
            0,
            1,
            Clerk,
            2_000,
            200,
            LargePill,
            3,
        ),
        Cart => (
            "断辕失货",
            51,
            "赤岩峡道 · 赤岩双刃客",
            0,
            12,
            Trader,
            6_000,
            360,
            LargePill,
            5,
        ),
        DryCanal => (
            "涸渠水尺",
            52,
            "赤霞城 · 查验量水台水尺与驼铃桥涸渠",
            2,
            0,
            Ink,
            2_000,
            200,
            LargePill,
            3,
        ),
        PoplarRope => (
            "胡杨井绳",
            52,
            "赤霞城 · 登上胡杨里平顶取浸油麻绳并查验古井辘轳",
            2,
            0,
            Granny,
            3_000,
            350,
            LargePill,
            4,
        ),
        NightMarket => (
            "晒沙夜巡",
            55,
            "晒沙桥与驮队货场 · 查验夜行足迹并击退赤岩双刃客",
            2,
            10,
            Inn,
            3_800,
            420,
            LargePill,
            5,
        ),
        RedForge => (
            "赤火淬刃",
            58,
            "赤炉坊 · 将随身兵刃强化至 +25",
            0,
            1,
            Smith,
            4_200,
            500,
            Sand,
            4,
        ),
        WaterMap => (
            "半卷水图",
            60,
            "赤岩峡道 · 崖哨掷矛手",
            0,
            5,
            Ink,
            9_000,
            460,
            LargePill,
            6,
        ),
        SandTrial => (
            "飞沙演武",
            62,
            "飞沙武馆 · 在演武场击败四名守卫",
            0,
            1,
            Coach,
            4_800,
            550,
            JadePill,
            3,
        ),
        CanyonLedger => (
            "断辕水账",
            63,
            "赤岩峡道 · 查验覆车残板与断辕寨水账并击败断辕寨主",
            2,
            1,
            Trader,
            11_000,
            540,
            LargePill,
            6,
        ),
        RedRaiders => (
            "峡道赤甲",
            64,
            "赤岩峡道 · 赤甲刀卫",
            0,
            8,
            Keeper,
            5_400,
            620,
            Sand,
            4,
        ),
        Oasis => (
            "绿洲盐痕",
            65,
            "流沙古道 · 绿洲吹箭客",
            0,
            12,
            Boatman,
            12_000,
            620,
            LargePill,
            8,
        ),
        OasisSeeds => (
            "沙枣救苗",
            68,
            "流沙古道 · 查验东西绿洲泉眼并驱散盘角沙羚",
            2,
            10,
            Herbalist,
            6_000,
            700,
            JadePill,
            4,
        ),
        CanyonBlade => (
            "断崖狂刀",
            69,
            "赤岩峡道 · 击败头目断崖狂刀",
            0,
            1,
            Smith,
            7_000,
            850,
            Sand,
            5,
        ),
        CamelBells => (
            "遗落驼铃",
            72,
            "流沙古道 · 查验骆铃坡与流沙脊遗物并击退绿洲吹箭客",
            2,
            10,
            Trader,
            6_600,
            780,
            Sand,
            3,
        ),
        DuneSluice => (
            "沙埋暗渠",
            74,
            "流沙古道 · 查验井绳道石槽与流沙营暗渠并击败逐沙双月将",
            2,
            1,
            Boatman,
            15_000,
            720,
            JadePill,
            4,
        ),
        WindShelter => (
            "避风修栏",
            78,
            "流沙古道 · 查验避风湾与沙图驿驼栏并驱散盘角沙羚",
            2,
            12,
            Boatman,
            7_600,
            880,
            JadePill,
            5,
        ),
        Sluice => (
            "铜枢重启",
            80,
            "日轮遗址 · 铜枢卫",
            0,
            12,
            Ink,
            16_000,
            850,
            JadePill,
            5,
        ),
        DuneScorpion => (
            "黄沙巨蝎",
            84,
            "流沙古道 · 击败头目黄沙毒蝎王",
            0,
            1,
            Herbalist,
            9_200,
            1_150,
            Sand,
            6,
        ),
        StoneDial => (
            "石盘校水",
            86,
            "日轮遗址 · 查验石盘廊与日轮坛分水刻槽并击退折光铜偶",
            2,
            10,
            Ink,
            17_000,
            900,
            JadePill,
            5,
        ),
        WaterAtlas => (
            "赤霞水志",
            88,
            "赤霞三野 · 踏勘砂壁隘、断水渠、列柱场与引水塔",
            4,
            0,
            Clerk,
            8_400,
            950,
            JadePill,
            5,
        ),
        SandMastery => (
            "破阵试锋",
            90,
            "赤霞武试 · 达到 Lv.90 后通关演武场或击败赤霞精英与首领",
            0,
            1,
            Coach,
            10_000,
            1_250,
            Sand,
            6,
        ),
        GateKey => (
            "镇闸铜钥",
            92,
            "日轮遗址 · 查验闸机齿槽与铜枢门锁孔并击败镇闸力士",
            2,
            1,
            Keeper,
            18_000,
            950,
            JadePill,
            6,
        ),
        Sun => (
            "日轮开闸",
            95,
            "日轮遗址 · 日轮闸主",
            0,
            1,
            Keeper,
            20_000,
            1_000,
            JadePill,
            8,
        ),
        BronzeLion => (
            "铜狮伏火",
            97,
            "日轮遗址 · 击败头目赤曜铜狮",
            0,
            1,
            Keeper,
            12_000,
            1_500,
            Sand,
            7,
        ),
        _ => unreachable!("non-Chixia quest"),
    };
    Details {
        name,
        level,
        task,
        target: inspections + kills,
        inspections,
        npc,
        xp,
        gold,
        goods: Stack::new(item, count),
    }
}

pub(super) const ALL_SPOTS_MASK: u32 = (1 << 24) - 1;

pub(super) const fn spot_mask(q: Quest) -> u32 {
    match q {
        DryCanal => (1 << 0) | (1 << 1),
        PoplarRope => (1 << 2) | (1 << 3),
        NightMarket => (1 << 4) | (1 << 7),
        CanyonLedger => (1 << 5) | (1 << 6),
        WaterAtlas => (1 << 8) | (1 << 9) | (1 << 22) | (1 << 23),
        DuneSluice => (1 << 10) | (1 << 11),
        OasisSeeds => (1 << 12) | (1 << 13),
        CamelBells => (1 << 14) | (1 << 15),
        WindShelter => (1 << 16) | (1 << 17),
        StoneDial => (1 << 18) | (1 << 19),
        GateKey => (1 << 20) | (1 << 21),
        _ => 0,
    }
}

struct Spot {
    quest: Quest,
    bit: u8,
    prompt: &'static str,
    note: &'static str,
}

const TOWN_GAUGE: Spot = Spot {
    quest: DryCanal,
    bit: 0,
    prompt: "查验量水台水尺",
    note: "量水台石柱刻着历年枯丰水位，今年干涸得异常陡峭，像是上游被人截闸蓄水。",
};

const TOWN_BRIDGE: Spot = Spot {
    quest: DryCanal,
    bit: 1,
    prompt: "查验驼铃桥涸渠",
    note: "驼铃桥下渠底龟裂，残泥里夹着细碎红铜屑与桐油气味，显然有人近期修补过暗闸。",
};

const TOWN_ROOF: Spot = Spot {
    quest: PoplarRope,
    bit: 2,
    prompt: "拾取平顶浸油麻绳",
    note: "屋顶晒着一盘浸透桐油的粗麻井绳，正是枣婆婆托你寻回的备用井缆。",
};

const TOWN_WELL: Spot = Spot {
    quest: PoplarRope,
    bit: 3,
    prompt: "查验古井辘轳",
    note: "古井木辘轳裂开一道旧缝，垂绳已接了三回，井底石壁只剩一层湿滑青苔。",
};

const TOWN_NIGHT_BRIDGE: Spot = Spot {
    quest: NightMarket,
    bit: 4,
    prompt: "查验晒沙桥夜痕",
    note: "桥板边缘留着铁钉草鞋印与暗红布屑，来人半夜摸进过货市，应来自西门外峡道。",
};

fn station(region: Region, name: &str) -> Option<Vec2> {
    crate::terrain::stops(region)
        .iter()
        .find(|(label, _)| *label == name)
        .map(|&(_, point)| point)
}

fn spot_at(region: Option<Region>, p: Vec2, hero_y: f32) -> Option<Spot> {
    let Some(r) = region else {
        if hero_y < 1.5 && p.distance(vec2(39.0, -33.0)) <= 4.0 {
            return Some(TOWN_GAUGE);
        }
        if hero_y < 1.5 && p.distance(vec2(20.5, 0.0)) <= 4.0 {
            return Some(TOWN_BRIDGE);
        }
        if hero_y >= 3.0 && p.distance(vec2(-42.0, 31.0)) <= 5.2 {
            return Some(TOWN_ROOF);
        }
        if hero_y < 1.5 && p.distance(vec2(-48.0, 41.0)) <= 3.4 {
            return Some(TOWN_WELL);
        }
        if hero_y < 1.5 && p.distance(vec2(0.0, 57.0)) <= 3.8 {
            return Some(TOWN_NIGHT_BRIDGE);
        }
        return None;
    };
    let matches_stop = |name: &str| {
        station(r, name).is_some_and(|point| {
            let deck = crate::terrain::height(r, point);
            p.distance(point) <= 3.4
                && r.walkable(p)
                && (crate::terrain::height(r, p) - deck).abs() <= 0.45
                && (deck > 0. || r.clear_line(p, point))
        })
    };
    Some(match r {
        Region::Canyon if matches_stop("覆车坡") => Spot {
            quest: CanyonLedger,
            bit: 5,
            prompt: "查验覆车残板",
            note: "折断的车板背面划着三道刻痕，记明十二袋淡水原本走暗渠交接，却在峡口遭劫。",
        },
        Region::Canyon if matches_stop("断辕寨") => Spot {
            quest: CanyonLedger,
            bit: 6,
            prompt: "查验断辕寨水账",
            note: "寨中木桌上压着一份分水账单，水囊被分批转运往东路流沙营，收货人只画了一弯双月。",
        },
        Region::Canyon if matches_stop("驮队货场") => Spot {
            quest: NightMarket,
            bit: 7,
            prompt: "查验货场夜行足迹",
            note: "货场泥地里散落着几枚生锈铁钉与赤布碎条，与晒沙桥上发现的夜行痕迹完全吻合。",
        },
        Region::Canyon if matches_stop("砂壁隘") => Spot {
            quest: WaterAtlas,
            bit: 8,
            prompt: "踏勘砂壁隘",
            note: "水志注记 · 砂壁隘夹在两处崖哨之间，是西路驼队运水避风的咽喉。",
        },
        Region::Canyon if matches_stop("断水渠") => Spot {
            quest: WaterAtlas,
            bit: 9,
            prompt: "踏勘断水渠",
            note: "水志注记 · 旧渠槽在砂壁隘南侧断截，渠壁留有两道常年浸水形成的白盐线。",
        },
        Region::Dunes if matches_stop("井绳道") => Spot {
            quest: DuneSluice,
            bit: 10,
            prompt: "查验井绳道石槽",
            note: "井绳道旁埋着一截通向地下的青石暗槽，槽口用沙袋与木板草草塞死。",
        },
        Region::Dunes if matches_stop("流沙营") => Spot {
            quest: DuneSluice,
            bit: 11,
            prompt: "查验流沙营暗渠",
            note: "营后暗渠盖板已被撬开，潮气混着铁锈味直往北边日轮遗址散去。",
        },
        Region::Dunes if matches_stop("东绿洲") => Spot {
            quest: OasisSeeds,
            bit: 12,
            prompt: "查验东绿洲泉眼",
            note: "东绿洲浅泉尚能渗出微咸井水，周围沙枣幼苗被羚群啃去了嫩叶。",
        },
        Region::Dunes if matches_stop("西绿洲") => Spot {
            quest: OasisSeeds,
            bit: 13,
            prompt: "查验西绿洲泉眼",
            note: "西绿洲泉边留着新鲜盐壳与羚蹄印，护住这两处泉眼就能让沙枣林度过旱季。",
        },
        Region::Dunes if matches_stop("骆铃坡") => Spot {
            quest: CamelBells,
            bit: 14,
            prompt: "查验骆铃坡遗物",
            note: "黄沙里半埋着一串磨损的黄铜驼铃，铃舌被布条塞住，显然有人有意掩盖行踪。",
        },
        Region::Dunes if matches_stop("流沙脊") => Spot {
            quest: CamelBells,
            bit: 15,
            prompt: "查验流沙脊遗物",
            note: "沙脊背风处丢着一只空箭筒与半块驼牌，刻着赤霞行商栈的旧编号。",
        },
        Region::Dunes if matches_stop("避风湾") => Spot {
            quest: WindShelter,
            bit: 16,
            prompt: "查验避风湾驼栏",
            note: "避风湾的木桩驼栏被羚群撞松了三根，补齐楔木即可恢复商队歇脚。",
        },
        Region::Dunes if matches_stop("沙图驿") => Spot {
            quest: WindShelter,
            bit: 17,
            prompt: "查验沙图驿驼栏",
            note: "沙图驿外棚积满浮沙，几道缰绳桩已被咬断，须清障后才能重新拴驼。",
        },
        Region::Sun if matches_stop("石盘廊") => Spot {
            quest: StoneDial,
            bit: 18,
            prompt: "查验石盘廊刻槽",
            note: "石盘廊地上刻着精细的分水刻度，用来按时辰校准左右两渠流量，如今指针卡死在旱位。",
        },
        Region::Sun if matches_stop("日轮坛") => Spot {
            quest: StoneDial,
            bit: 19,
            prompt: "查验日轮坛分水槽",
            note: "坛周铜槽沾满细沙与铜绿，清空堵塞后水流便能重新汇向北端闸机。",
        },
        Region::Sun if matches_stop("闸机") => Spot {
            quest: GateKey,
            bit: 20,
            prompt: "查验闸机齿槽",
            note: "闸机主齿轮少了一柄镇闸铜钥，齿槽内壁磨损均匀，仍可啮合转动。",
        },
        Region::Sun if matches_stop("铜枢门") => Spot {
            quest: GateKey,
            bit: 21,
            prompt: "查验铜枢门锁孔",
            note: "铜枢门铁栓锁孔呈方榫形，正是镇闸力士随身携带的铜钥尺寸。",
        },
        Region::Sun if matches_stop("列柱场") => Spot {
            quest: WaterAtlas,
            bit: 22,
            prompt: "踏勘列柱场",
            note: "水志注记 · 列柱场实为古时架空渡槽石墩阵，承托北水南引。",
        },
        Region::Sun if matches_stop("引水塔") => Spot {
            quest: WaterAtlas,
            bit: 23,
            prompt: "踏勘引水塔",
            note: "水志注记 · 引水塔利用高差将上游蓄水压入城内干渠，塔底设有泄沙石窦。",
        },
        _ => return None,
    })
}

impl Quests {
    pub(crate) fn water_restored(&self) -> bool {
        self.claimed.contains(&Sun)
    }

    pub(super) fn chixia_valid(&self) -> bool {
        if self.chixia_mask & !ALL_SPOTS_MASK != 0 {
            return false;
        }
        if (self.claimed.contains(&RedForge) && !self.forged_twenty_five)
            || self
                .active
                .get(&RedForge)
                .is_some_and(|&n| n != u16::from(self.forged_twenty_five))
            || (self.claimed.contains(&SandTrial) && !self.chixia_court_cleared)
            || self
                .active
                .get(&SandTrial)
                .is_some_and(|&n| n != u16::from(self.chixia_court_cleared))
        {
            return false;
        }
        for &q in QUESTS {
            let mask = spot_mask(q);
            if mask == 0 {
                continue;
            }
            let bits = (self.chixia_mask & mask).count_ones() as u16;
            if self.claimed.contains(&q) {
                if bits != 0 {
                    return false;
                }
            } else if self.active.contains_key(&q) {
                if self.inspected.get(&q).copied().unwrap_or(0) != bits {
                    return false;
                }
            } else if self.archive.get(&q).copied().unwrap_or(0) != bits {
                return false;
            }
        }
        true
    }

    pub(crate) fn chixia_prompt(
        &self,
        region: Option<Region>,
        p: Vec2,
        hero_y: f32,
    ) -> Option<&'static str> {
        let s = spot_at(region, p, hero_y)?;
        if self.claimed.contains(&s.quest) || self.chixia_mask & (1 << s.bit) != 0 {
            Some("回顾线索")
        } else {
            Some(s.prompt)
        }
    }

    pub(crate) fn inspect_chixia(
        &mut self,
        region: Option<Region>,
        p: Vec2,
        hero_y: f32,
    ) -> Option<&'static str> {
        let s = spot_at(region, p, hero_y)?;
        if self.claimed.contains(&s.quest) || self.chixia_mask & (1 << s.bit) != 0 {
            return Some(s.note);
        }
        self.chixia_mask |= 1 << s.bit;
        let done = (self.chixia_mask & spot_mask(s.quest)).count_ones() as u16;
        if self.active.contains_key(&s.quest) {
            self.inspected.insert(s.quest, done);
        } else {
            self.archive.insert(s.quest, done);
        }
        Some(s.note)
    }

    pub(super) fn chixia_status(&self, q: Quest, level: u16) -> String {
        let d = q.details();
        if let Some(prior) = self.missing(q) {
            return format!("先交付「{}」", prior.name());
        }
        if level < d.level {
            let area = match level {
                0..=49 => "青墨镇周边",
                50..=55 => "赤岩峡道 · 覆车坡",
                56..=59 => "赤岩峡道 · 西崖哨",
                60..=64 => "赤岩峡道 · 砂壁隘",
                65..=69 => "流沙古道 · 沙图驿",
                70..=77 => "流沙古道 · 东西绿洲",
                78..=79 => "流沙古道 · 避风湾",
                80..=84 => "日轮遗址 · 残渠",
                85..=89 => "日轮遗址 · 日轮坛",
                _ => "日轮遗址 · 引水塔",
            };
            return format!(
                "Lv.{level} / {}   还差 {} 级   {area}",
                d.level,
                d.level - level
            );
        }
        if self.complete(q) {
            let (name, site, _) = d.npc.at(Chixia);
            return format!("回赤霞城 · {site}找{name}");
        }
        if q == Sun {
            return "日轮遗址 · 过铜枢门迎战日轮闸主".into();
        }
        let kills = self.active.get(&q).copied().unwrap_or(0);
        let steps = self.inspected.get(&q).copied().unwrap_or(0);
        if d.inspections > 0 && d.quantity() > 0 {
            format!(
                "查验 {steps}/{} · 击退 {kills}/{}   {}",
                d.inspections,
                d.quantity(),
                d.task
            )
        } else {
            format!("{}   {} / {}", d.task, self.credited(q), d.target)
        }
    }

    pub(super) fn chixia_briefing(&self, q: Quest, level: u16) -> String {
        match (q, self.stage(q, level)) {
            (Letter, Stage::Active(_)) => "去赤霞驿找驿丞，核实青墨镇来的货单。",
            (Cart, Stage::Active(_)) => "从西门到覆车坡，沿峡道查失货。双刃客腰间系着红布。",
            (DryCanal, Stage::Active(_)) => "先往量水台查水尺刻度，再去驼铃桥看涸渠残泥。",
            (PoplarRope, Stage::Active(_)) => "跃上胡杨里平顶民居收起浸油麻绳，再查古井辘轳。",
            (NightMarket, Stage::Active(_)) => "勘验晒沙桥夜痕与驮队货场足迹，驱散赤岩双刃客。",
            (RedForge, Stage::Active(_)) => "在赤炉坊找铁昆将随身兵刃强化至 +25。",
            (WaterMap, Stage::Active(_)) => "西崖哨和东崖哨都有掷矛手。沿台面两头的缓坡上去。",
            (SandTrial, Stage::Active(_)) => "前往飞沙武馆进入演武场，击败四名守卫。",
            (CanyonLedger, Stage::Active(_)) => "查验覆车残板与断辕寨水账，击败断辕寨主追回失账。",
            (RedRaiders, Stage::Active(_)) => "在赤岩峡道货场与断水渠一带击退八名赤甲刀卫。",
            (Oasis, Stage::Active(_)) => "从东门沿沙图驿前行。查两座绿洲的盐痕，提防吹箭。",
            (OasisSeeds, Stage::Active(_)) => "查验东西两处绿洲泉眼，驱散啃咬沙枣苗的盘角沙羚。",
            (CanyonBlade, Stage::Active(_)) => "往枯河滩侧谷迎战断崖狂刀，提防其断刃旋身斩。",
            (CamelBells, Stage::Active(_)) => "沿骆铃坡与流沙脊寻回商队遗物，击退绿洲吹箭客。",
            (DuneSluice, Stage::Active(_)) => "勘验井绳道石槽与流沙营暗渠，击败逐沙双月将。",
            (WindShelter, Stage::Active(_)) => "查验避风湾与沙图驿驼栏，清走附近游荡的盘角沙羚。",
            (Sluice, Stage::Active(_)) => "出北关，沿残渠往日轮坛走。铜枢卫胸前藏着闸钉。",
            (DuneScorpion, Stage::Active(_)) => "到避风湾外围讨伐黄沙毒蝎王，留意双钳与潜沙破土。",
            (StoneDial, Stage::Active(_)) => "查验石盘廊与日轮坛分水刻槽，击退拦路的折光铜偶。",
            (WaterAtlas, Stage::Active(_)) => "依次踏勘砂壁隘、断水渠、列柱场与引水塔补全水志。",
            (SandMastery, Stage::Active(_)) => "达到 Lv.90 后在飞沙武馆通关，或击败赤霞精英与首领。",
            (GateKey, Stage::Active(_)) => "查验闸机齿槽与铜枢门锁孔，击败镇闸力士夺回铜钥。",
            (Sun, Stage::Active(_)) if level < 100 => {
                "过引水塔和闸机，北行至铜枢门。闸主百级，备好玉露丸。"
            }
            (Sun, Stage::Active(_)) => "涌流时贴身，封渠时侧移。闸主收铲时可趁机反击。",
            (BronzeLion, Stage::Active(_)) => "赴列柱场侧殿挑战赤曜铜狮，避开其猛火油喷与开轮扫击。",
            (Letter, Stage::Done) => "青墨的商船已到，运往赤霞的十二袋水却没了下落。",
            (Cart, Stage::Done) => "货车夹板里藏着半张水图，另一半卷在崖哨的矛杆里。",
            (DryCanal, Stage::Done) => "量水台与桥下残泥证实，上游暗闸被人故意封堵。",
            (PoplarRope, Stage::Done) => "枣婆婆换上浸油新绳，终于不必再怕井绳半道崩断。",
            (WaterMap, Stage::Done) => "水图上有两道白线。量水师请你去绿洲查看盐痕。",
            (CanyonLedger, Stage::Done) => "分水账单指向流沙营，十二袋淡水正是被运往东路。",
            (Oasis, Stage::Done) => "盐痕在上游断了。驼队跟着干渠，找到了北关后的旧闸。",
            (DuneSluice, Stage::Done) => "流沙营后暗渠直通日轮遗址，截水主谋已近在眼前。",
            (Sluice, Stage::Done) => "十二枚闸钉各归其位。闸机重新转动，闸主也醒了。",
            (StoneDial, Stage::Done) => "石盘与铜槽疏通完毕，分水刻度重归正位。",
            (GateKey, Stage::Done) => "镇闸铜钥插入方榫锁孔，铜枢门后已可决战闸主。",
            (Sun, Stage::Done) => "赤霞渠复流。退到阵心四至八米外，可再战日轮闸主。",
            (_, Stage::Done) => self.reply(q),
            _ => return self.status(q, level),
        }
        .into()
    }

    pub(crate) fn chixia_greeting(&self, npc: Npc) -> &'static str {
        use Npc::*;
        match npc {
            Clerk if self.water_restored() && self.claimed.contains(&Quest::NorthernFire) => {
                "北溟的家书终于又能送到了。"
            }
            Clerk if self.water_restored() => "井水回来了，北行的驿袋却连着三回空返。",
            Clerk if self.claimed.contains(&Quest::Letter) => "来信在我这儿收着。车队有消息了么？",
            Clerk => "青墨镇来的信？快给我看看封泥。",
            Trader if self.water_restored() => "驼背上总算能多驮两匹绸子了。",
            Trader if self.claimed.contains(&Quest::Cart) => "车板里的纸，量水师看过了么？",
            Trader => "十二袋水，连驼铃都没听见就丢了。",
            Ink if self.water_restored() => "水尺上那道旧痕，今早又沾了水。",
            Ink if self.claimed.contains(&Quest::Sluice) => "铜枢转了，怎么渠里还没水？",
            Ink if self.claimed.contains(&Quest::WaterMap) => "看，图上这两条白线通向绿洲。",
            Ink => "纸可以拼回去，水道可没这么容易。",
            Boatman if self.water_restored() => "驼队走了半辈子，这条路终于能歇一歇了。",
            Boatman if self.claimed.contains(&Quest::Oasis) => "骆驼跟着盐味儿，一路走到了北关。",
            Boatman => "进沙海先摸摸水囊，听听响声够不够。",
            Keeper if self.water_restored() => "听见了吗？水正往城里去。",
            Keeper if self.sun_defeated && self.claimed.contains(&Quest::Sluice) => {
                "闸主收了铲，最后一道闸得在这里开。"
            }
            Keeper if self.claimed.contains(&Quest::Sluice) => "闸机响了十二下，有人醒了。",
            Keeper => "三天了，北关的水车一圈也没转。",
            Inn if self.water_restored() => "井里有水了，今日的茶多续一壶。",
            Inn => "一路都是风沙，进来歇歇脚吧。",
            Coach => "过来站桩。身子稳了，再听风声。",
            Smith if self.water_restored() => "闸钉都修好了，炉火还旺。来，看看你的剑。",
            Smith => "一炉火，两手活。先修闸钉，再磨你的剑。",
            Granny if self.water_restored() => "井绳又短了三尺，打水省劲啦！",
            Granny if self.claimed.contains(&PoplarRope) => {
                "新浸油的麻绳顺手多了，多谢你爬房顶帮我取下来。"
            }
            Granny => "晒在平顶屋上的浸油麻绳还没收，这口井的绳子又接三回了。",
            Herbalist => "风干了口，药可别硬吞。",
            Driver => "赤霞和青墨，车照常走。",
        }
    }

    pub(crate) fn chixia_subject(&self, npc: Npc) -> &'static str {
        use Npc::*;
        match npc {
            Keeper if self.water_restored() => "问问开闸后的水势",
            Keeper => "打听日轮闸主",
            Clerk if self.water_restored() && self.claimed.contains(&Quest::NorthernFire) => {
                "打听北行驿信"
            }
            Clerk if self.water_restored() => "问问北行的空袋",
            Clerk => "核对青墨镇的来信",
            Ink => "问水图和闸机",
            Trader => "查问峡道失货",
            Boatman => "问沙海的两处绿洲",
            Inn => "问迎沙客栈的位置",
            Coach => "请教躲避掷矛的步法",
            Smith => "打听铜枢铸法",
            Granny => "听井边旧事",
            Herbalist => "问沙海备药",
            Driver => "问驿路",
        }
    }

    pub(crate) fn chixia_talk(&self, npc: Npc, level: u16) -> String {
        use Npc::*;
        if let Some(q) = self.ready_at(Chixia, npc) {
            return format!("「{}」有着落了？正好，咱们把这笔账结清。", q.name());
        }
        let line = match npc {
            Clerk if self.water_restored() && self.claimed.contains(&Quest::NorthernFire) => {
                "陆遥捎来口信，军驿复通了。\n这回车上堆满了家书，袋底再没夹过铜羽。"
            }
            Clerk if self.water_restored() => {
                let route = if level < 100 {
                    "到 Lv.100 可乘驿车去北溟关，找他问问。"
                } else {
                    "去北溟关的车就在这儿，归雁驿找陆遥。"
                };
                return format!(
                    "水渠复流那日，北行驿袋第三回空返。\n缝里夹着半片铜羽，陆遥也认不出。\n{route}"
                );
            }
            Clerk => "商船带来一封催单信。货车在西门外覆车坡翻了，药市的陆百川等了三日。",
            Trader if self.water_restored() => "这趟车去青墨，卸了空水囊，能多运两匹绸。",
            Trader if self.claimed.contains(&Quest::Cart) => {
                "水囊空了，车板倒是湿的。迟衡说有张图藏在里面，你去量水台问他。"
            }
            Trader => "车夫只瞧见两道白刃，腰上系着红布。到赤岩峡道找这些人，看看水囊去了哪儿。",
            Ink if self.water_restored() => {
                "上游留下三尺水，余下的都进了城。古人把分水法刻在铜枢上，倒是公平。"
            }
            Ink if self.claimed.contains(&Quest::Sluice) => {
                "十二枚闸钉都归了位。到北关找乌老，他守了半辈子，知道怎么开最后一道闸。"
            }
            Ink if self.claimed.contains(&Quest::Oasis) => {
                "铜枢卫拿了闸钉，得凑齐十二枚。穿过日轮关，沿残渠去找它们。"
            }
            Ink if self.claimed.contains(&Quest::WaterMap) => {
                "图画的是地下水道。去流沙古道找吹箭客，驼队长骆九能辨出他们箭筒上的盐。"
            }
            Ink => "那卷水图缺了半截。峡道的两处高台都有掷矛手，我见过他们拿油纸裹矛杆。",
            Boatman if self.water_restored() => {
                "我带驼队走了一趟新渠。水浅处有鸟，水深处已经看见鱼了。"
            }
            Boatman if self.claimed.contains(&Quest::Oasis) => {
                "西绿洲那道盐痕往北折，尽头就是日轮关。去北边，沿着干渠走。"
            }
            Boatman => "沙图驿以北，两处绿洲的箭筒都结着盐花。带回证词来，我认得哪道渠流过咸水。",
            Keeper if self.water_restored() => {
                "水已到胡杨里。若还想试剑，回铜枢门后，离阵心四至八米唤闸主再战。"
            }
            Keeper if self.claimed.contains(&Quest::Sluice) => {
                "闸主举水印时，贴身躲过涌流。铲刃直落，横着走。决战时用不了归燕诀。"
            }
            Keeper => "石盘廊后头是日轮坛。得先把十二枚铜钉装回闸机，水轮才肯转。",
            Inn => "南边晒沙桥旁就是客栈。若想归燕诀回到这里，需亲自登记。",
            Coach => "看地上的长线。矛尖一抬，横着走两步，莫往后退。",
            Smith => "铜钉上的凹口，一头扣紧闸轮，一头卡在甲士胸前。少一枚都不行。",
            Granny if self.water_restored() => "井里倒映着云。我这把年纪，又能在自家门口洗枣子了。",
            Granny if self.claimed.contains(&PoplarRope) => {
                "换了浸油麻绳，摇辘轳稳当多了，只盼北关的水早些放下来。"
            }
            Granny => "胡杨里那间平顶屋上还晾着浸油麻绳，我这把老骨头爬不上去。",
            Herbalist if level < 80 => "进峡要备好大还丹。八十级往北关去，玉露丸能派上用场。",
            Herbalist => "去北关先把玉露丸放在顺手的位置。闸主直劈收势慢，正好腾手吃药。",
            Driver => "驿车往返两城。到哪一站下车，都不动你在客栈的登记。",
        };
        line.into()
    }
}

pub(super) fn scene_note(q: &Quests, region: Region, name: &str) -> Option<&'static str> {
    Some(match (region, name) {
        (Region::Canyon, "覆车坡") => "车轴从正中折断。车板底下压着一角蜡纸，纸上有水纹。",
        (Region::Canyon, "断水渠") => "渠底留下两条细白线。水囊里倒出的水只渗了半寸。",
        (Region::Canyon, "西崖哨" | "东崖哨") => {
            "矛杆上缠着油纸，边缘恰好能与车板里的残图合上。"
        }
        (Region::Dunes, "沙图驿") => "驿墙上有两条蓝线，绕过骆铃坡，各自通往一处绿洲。",
        (Region::Dunes, "东绿洲") => "白盐沿着吹箭筒的裂口结了一圈。地上有细碎的蹄印。",
        (Region::Dunes, "西绿洲") => "盐痕拐向北方，在一条干渠边断了。渠石上刻着太阳。",
        (Region::Sun, "残渠") => "渠壁有十二处凹槽。铜枢卫胸前的闸钉，粗细正好。",
        (Region::Sun, "闸机") if q.claimed.contains(&Sluice) => {
            "十二枚铜钉都在转。水轮的声响从铜枢门后传来。"
        }
        (Region::Sun, "闸机") => "闸轮空转，水却过不去。凹槽里沾着一层铜绿。",
        (Region::Sun, "铜枢门") if q.water_restored() => {
            "引水渠已经贯通。离阵心四至八米，可再战日轮闸主。"
        }
        (Region::Sun, "铜枢门") => "闸主举印，贴身避浪。铲刃落下之前，横移避让。",
        _ => return None,
    })
}
