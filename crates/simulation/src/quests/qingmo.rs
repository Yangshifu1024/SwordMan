//! Chapter-one contracts for Qingmo Town and its four surrounding fields.
//! Uses pure wuxia hydrology, craft, escort and outlaw themes.
use super::{Details, Item, Npc, Quest, Quest::*, QuestKind, Quests, Region, Stack};
use bevy::prelude::{Vec2, vec2};

#[cfg(test)]
mod tests;

pub(super) const QUESTS: &[Quest] = &[
    Wolves,
    MorningBell,
    Caravan,
    Cargo,
    Outpost,
    HerbAid,
    FirstForge,
    FordLedger,
    Pine,
    ChainWolf,
    Reed,
    MistTrial,
    HomeBoat,
    PlankBell,
    OldKiln,
    FakeSeal,
    SunkenBell,
    KilnBoar,
    Gorge,
    Breakthrough,
    StoneStele,
    RiverCroc,
    FourGates,
    BrokenStele,
];

pub(super) const fn kind(q: Quest) -> QuestKind {
    use QuestKind::*;
    match q {
        Wolves | MorningBell | Caravan | Outpost | Pine | Reed | PlankBell | FakeSeal
        | SunkenBell | StoneStele | Gorge => Main,
        Cargo | HerbAid | FordLedger | HomeBoat | OldKiln | FourGates => Folk,
        FirstForge | MistTrial | Breakthrough => Martial,
        ChainWolf | KilnBoar | RiverCroc | BrokenStele => Bounty,
        _ => Main,
    }
}

pub(super) fn details(q: Quest) -> Details {
    use Item::{Cake, Jinchuang, LargePill, Sand, SmallPill};
    use Npc::*;
    let (name, level, task, inspections, kills, npc, xp, gold, item, count) = match q {
        Wolves => (
            "古道狼患",
            1,
            "茶马古道 · 灰脊狼",
            0,
            10,
            Inn,
            150,
            80,
            Jinchuang,
            5,
        ),
        MorningBell => (
            "无钟之晨",
            1,
            "青墨镇 · 查验砚池铜鱼与归帆空船",
            2,
            0,
            Inn,
            100,
            40,
            Cake,
            5,
        ),
        Caravan => (
            "商队的下落",
            5,
            "落铃驿 · 救出马夫",
            0,
            1,
            Inn,
            700,
            160,
            Jinchuang,
            10,
        ),
        Cargo => (
            "茶田遗货",
            5,
            "云脚茶田 · 拾取商队货签",
            0,
            3,
            Boatman,
            250,
            60,
            Jinchuang,
            3,
        ),
        Outpost => (
            "歇马断哨",
            6,
            "歇马棚查验箭痕，击退古道山匪 10 名",
            1,
            10,
            Clerk,
            400,
            110,
            Jinchuang,
            8,
        ),
        HerbAid => (
            "百草济急",
            7,
            "查验茶田采药坡，击败狼王",
            1,
            1,
            Herbalist,
            380,
            90,
            Jinchuang,
            8,
        ),
        FirstForge => (
            "炉火初淬",
            8,
            "鸣铁铺 · 将随身兵器淬炼至 +5",
            0,
            1,
            Smith,
            420,
            150,
            Sand,
            2,
        ),
        FordLedger => (
            "浅滩遗账",
            11,
            "查验浅滩翻车账册，击败山匪头目",
            1,
            1,
            Trader,
            650,
            180,
            Sand,
            1,
        ),
        Pine => (
            "松烟马铃",
            12,
            "松烟岭 · 击败占窑敌群",
            0,
            8,
            Ink,
            2_200,
            220,
            SmallPill,
            4,
        ),
        ChainWolf => (
            "松林断链",
            13,
            "茶马古道 · 讨伐啸月苍狼",
            0,
            1,
            Coach,
            1_100,
            220,
            Sand,
            2,
        ),
        Reed => (
            "空船红绳",
            15,
            "白芦渡 · 击败沿岸水匪",
            0,
            8,
            Boatman,
            2_600,
            240,
            SmallPill,
            4,
        ),
        MistTrial => (
            "青岚问武",
            15,
            "青岚庭 · 演武对战击败四名守卫",
            0,
            1,
            Coach,
            900,
            200,
            SmallPill,
            4,
        ),
        HomeBoat => (
            "槐荫归舟",
            17,
            "槐荫屋顶取船契，赴苇洲寻踪并击退钩匪 6 名",
            2,
            6,
            Granny,
            1_800,
            200,
            SmallPill,
            5,
        ),
        PlankBell => (
            "栈道碎铃",
            19,
            "云松栈道寻碎铃，击败刀客与山豕 12 名",
            1,
            12,
            Smith,
            3_500,
            280,
            SmallPill,
            5,
        ),
        OldKiln => (
            "古窑松烟",
            22,
            "查验老松坡与伐木场古窑，驱逐獠牙山豕 10 头",
            2,
            10,
            Ink,
            2_200,
            260,
            Sand,
            2,
        ),
        FakeSeal => (
            "夺印复窑",
            25,
            "查验山寨伪印，击败负炭寨主",
            1,
            1,
            Ink,
            4_800,
            350,
            SmallPill,
            6,
        ),
        SunkenBell => (
            "水寨沉钟",
            27,
            "查验水寨空箱，击败螯甲水将",
            1,
            1,
            Boatman,
            5_400,
            400,
            SmallPill,
            6,
        ),
        KilnBoar => (
            "裂窑山豕",
            27,
            "松烟岭 · 讨伐裂窑山猪王",
            0,
            1,
            Smith,
            2_800,
            380,
            Sand,
            3,
        ),
        Gorge => (
            "望水晨钟",
            30,
            "沉砚峡 · 击败沉砚钟主",
            0,
            1,
            Keeper,
            10_000,
            800,
            LargePill,
            6,
        ),
        Breakthrough => (
            "破境见微",
            30,
            "领悟二阶武功后，击败任意头目或青岚四卫",
            0,
            1,
            Coach,
            3_000,
            350,
            Sand,
            3,
        ),
        StoneStele => (
            "石阵旧碑",
            32,
            "勘验石阵与残碑，击败镇碑卫",
            2,
            1,
            Keeper,
            6_200,
            520,
            LargePill,
            4,
        ),
        RiverCroc => (
            "南汊除鼍",
            32,
            "白芦渡 · 讨伐覆舟巨鼍",
            0,
            1,
            Boatman,
            3_600,
            450,
            Sand,
            3,
        ),
        FourGates => (
            "四门舆图考",
            36,
            "踏勘四野险要（响石桥、分岭亭、听潮桥、断崖）",
            4,
            0,
            Clerk,
            2_800,
            320,
            LargePill,
            3,
        ),
        BrokenStele => (
            "断碑悍匪",
            44,
            "沉砚峡 · 讨伐断碑狂徒",
            0,
            1,
            Keeper,
            5_200,
            620,
            Sand,
            4,
        ),
        _ => unreachable!("not a Qingmo quest"),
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

pub(super) const fn spot_mask(q: Quest) -> u32 {
    match q {
        MorningBell => (1 << 0) | (1 << 1),
        HomeBoat => (1 << 2) | (1 << 13),
        FourGates => (1 << 3) | (1 << 7) | (1 << 12) | (1 << 15),
        HerbAid => 1 << 4,
        Outpost => 1 << 5,
        FordLedger => 1 << 6,
        OldKiln => (1 << 8) | (1 << 9),
        PlankBell => 1 << 10,
        FakeSeal => 1 << 11,
        SunkenBell => 1 << 14,
        StoneStele => (1 << 16) | (1 << 17),
        _ => 0,
    }
}

pub(super) const ALL_SPOTS_MASK: u32 = (1 << 18) - 1;

struct Spot {
    quest: Quest,
    bit: u8,
    prompt: &'static str,
    note: &'static str,
}

const TOWN_INKSTONE: Spot = Spot {
    quest: MorningBell,
    bit: 0,
    prompt: "察看砚心坪铜鱼",
    note: "石砚池中水流倒吸，机括铜鱼竟反向指向北门望水楼。",
};
const TOWN_BOAT: Spot = Spot {
    quest: MorningBell,
    bit: 1,
    prompt: "查验归帆埠空船",
    note: "空船逆水漂回，舱里只剩一根缠着三道红绳的双鱼钟槌。",
};
const TOWN_ROOF: Spot = Spot {
    quest: HomeBoat,
    bit: 2,
    prompt: "揭开瓦檐油布包",
    note: "油布包里是阿芦留给槐婆婆的船契与铜牌，背面写着：往白芦渡苇洲避祸。",
};

const CHAMA_BRIDGE: Vec2 = vec2(-25., 135.);
const CHAMA_TEA: Vec2 = vec2(-68., 72.);
const CHAMA_SHED: Vec2 = vec2(15., 90.);
const CHAMA_FORD: Vec2 = vec2(65., 135.);

const CHAMA_SPOTS: &[(Vec2, Spot)] = &[
    (
        CHAMA_BRIDGE,
        Spot {
            quest: FourGates,
            bit: 3,
            prompt: "踏勘响石桥",
            note: "舆图注记 · 响石桥控南北咽喉，桥南伏兵难以绕袭北岸。",
        },
    ),
    (
        CHAMA_TEA,
        Spot {
            quest: HerbAid,
            bit: 4,
            prompt: "察看茶田采药坡",
            note: "茶垄旁散着撕破的麻布药篓，狼群脚印一路向西侧高地聚拢。",
        },
    ),
    (
        CHAMA_SHED,
        Spot {
            quest: Outpost,
            bit: 5,
            prompt: "查验歇马棚箭痕",
            note: "木柱上钉着一支折断的鸣镝箭，箭头染着黑石粉，商队应被押往落铃驿。",
        },
    ),
    (
        CHAMA_FORD,
        Spot {
            quest: FordLedger,
            bit: 6,
            prompt: "查验浅滩翻车账册",
            note: "翻车底板压着半本湿透的货栈账册，山匪头目撕走了收货那页。",
        },
    ),
];

fn station(region: Region, name: &str) -> Option<Vec2> {
    crate::terrain::stops(region)
        .iter()
        .find(|(label, _)| *label == name)
        .map(|&(_, point)| point)
}

fn spot_at(region: Option<Region>, p: Vec2, hero_y: f32) -> Option<Spot> {
    let Some(r) = region else {
        if hero_y < 1.5 && p.distance(Vec2::ZERO) <= 5.4 {
            return Some(TOWN_INKSTONE);
        }
        if hero_y < 1.5
            && (p.distance(vec2(54., 42.5)) <= 3.8 || p.distance(vec2(48., 47.2)) <= 3.2)
        {
            return Some(TOWN_BOAT);
        }
        if hero_y >= 2.8 && p.distance(vec2(-57., 31.)) <= 5.0 {
            return Some(TOWN_ROOF);
        }
        return None;
    };
    if r == Region::Chama {
        return CHAMA_SPOTS
            .iter()
            .find(|(pos, _)| p.distance(*pos) <= 3.4 && r.walkable(p) && r.clear_line(p, *pos))
            .map(|(_, s)| Spot {
                quest: s.quest,
                bit: s.bit,
                prompt: s.prompt,
                note: s.note,
            });
    }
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
        Region::Pine if matches_stop("分岭亭") => Spot {
            quest: FourGates,
            bit: 7,
            prompt: "踏勘分岭亭",
            note: "舆图注记 · 分岭亭东望栈道、西顾炭窑，扼守松烟岭两路。",
        },
        Region::Pine if matches_stop("老松坡") => Spot {
            quest: OldKiln,
            bit: 8,
            prompt: "查验老松坡古窑",
            note: "背阴老松慢火取烟，窑壁烟道被野猪拱塌了半边。",
        },
        Region::Pine if matches_stop("伐木场") => Spot {
            quest: OldKiln,
            bit: 9,
            prompt: "查验伐木场炭堆",
            note: "尚存三垛阴干松枝，待山豕驱散后即可重开取烟。",
        },
        Region::Pine if matches_stop("云松栈道") => Spot {
            quest: PlankBell,
            bit: 10,
            prompt: "寻获栈道碎马铃",
            note: "木缝里卡着半片黄铜马铃，内壁暗涂着望水楼专用的桐油红漆。",
        },
        Region::Pine if matches_stop("山寨") => Spot {
            quest: FakeSeal,
            bit: 11,
            prompt: "查验山寨伪印箱",
            note: "箱底藏着一方私刻的双鱼木印，刀口仓促，尾鳍刻反了半寸。",
        },
        Region::Reed if matches_stop("听潮桥") => Spot {
            quest: FourGates,
            bit: 12,
            prompt: "踏勘听潮桥",
            note: "舆图注记 · 听潮桥直通水寨西侧，东路浅滩亦可并进。",
        },
        Region::Reed if matches_stop("苇洲") => Spot {
            quest: HomeBoat,
            bit: 13,
            prompt: "查验苇洲竹篙",
            note: "芦丛深处藏着阿芦的刻字竹篙，留信称待风头过去便驾小舟返乡。",
        },
        Region::Reed if matches_stop("水寨") => Spot {
            quest: SunkenBell,
            bit: 14,
            prompt: "查验水寨空箱",
            note: "双鱼封条被刮去一半，箱底夹着北峡手令：盗槌禁航，候堰水涨满。",
        },
        Region::Gorge if matches_stop("断崖") => Spot {
            quest: FourGates,
            bit: 15,
            prompt: "踏勘沉砚断崖",
            note: "舆图注记 · 断崖俯瞰西隘石道，峡中黑水自北端石堰倒灌而下。",
        },
        Region::Gorge if matches_stop("沉砚石阵") => Spot {
            quest: StoneStele,
            bit: 16,
            prompt: "查验沉砚石阵水痕",
            note: "石阵缝隙淤满新近沉淀的黑砚石粉，水位线比往年高出三尺有余。",
        },
        Region::Gorge if matches_stop("残碑") => Spot {
            quest: StoneStele,
            bit: 17,
            prompt: "拓读古治水残碑",
            note: "碑文残句 · 钟声断，黑水涨。关隘之后，旧堰拦江。",
        },
        _ => return None,
    })
}

impl Quests {
    pub(crate) fn home_boat_done(&self) -> bool {
        self.claimed.contains(&HomeBoat)
    }

    pub(super) fn qingmo_valid(&self) -> bool {
        if self.qingmo_mask & !ALL_SPOTS_MASK != 0 {
            return false;
        }
        if (self.claimed.contains(&FirstForge) && !self.forged_five)
            || self
                .active
                .get(&FirstForge)
                .is_some_and(|&n| n != u16::from(self.forged_five))
            || (self.claimed.contains(&MistTrial) && !self.court_cleared)
            || self
                .active
                .get(&MistTrial)
                .is_some_and(|&n| n != u16::from(self.court_cleared))
        {
            return false;
        }
        for &q in QUESTS {
            let mask = spot_mask(q);
            if mask == 0 {
                continue;
            }
            let bits = (self.qingmo_mask & mask).count_ones() as u16;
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

    pub(crate) fn note_enhancement(&mut self, level: u8) {
        if level >= 5 && !self.forged_five {
            self.forged_five = true;
            self.add(FirstForge, 1);
        }
        if level >= 25 && !self.forged_twenty_five {
            self.forged_twenty_five = true;
            self.add(RedForge, 1);
        }
    }

    pub(crate) fn note_court_victory(&mut self, origin: crate::scene::City, hero_level: u16) {
        match origin {
            crate::scene::City::Qingmo => {
                if !self.court_cleared {
                    self.court_cleared = true;
                    self.add(MistTrial, 1);
                }
                if hero_level >= 30 {
                    self.add(Breakthrough, 1);
                }
            }
            crate::scene::City::Chixia => {
                if !self.chixia_court_cleared {
                    self.chixia_court_cleared = true;
                    self.add(SandTrial, 1);
                }
                if hero_level >= 90 {
                    self.add(SandMastery, 1);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn qingmo_prompt(
        &self,
        region: Option<Region>,
        p: Vec2,
        hero_y: f32,
    ) -> Option<&'static str> {
        let s = spot_at(region, p, hero_y)?;
        if self.claimed.contains(&s.quest) || self.qingmo_mask & (1 << s.bit) != 0 {
            Some("回顾线索")
        } else {
            Some(s.prompt)
        }
    }

    pub(crate) fn inspect_qingmo(
        &mut self,
        region: Option<Region>,
        p: Vec2,
        hero_y: f32,
    ) -> Option<&'static str> {
        let s = spot_at(region, p, hero_y)?;
        if self.claimed.contains(&s.quest) || self.qingmo_mask & (1 << s.bit) != 0 {
            return Some(s.note);
        }
        self.qingmo_mask |= 1 << s.bit;
        let done = (self.qingmo_mask & spot_mask(s.quest)).count_ones() as u16;
        if self.active.contains_key(&s.quest) {
            self.inspected.insert(s.quest, done);
        } else {
            self.archive.insert(s.quest, done);
        }
        Some(s.note)
    }

    pub(super) fn qingmo_status(&self, q: Quest, level: u16) -> String {
        let d = q.details();
        if !self.available(q) {
            return match q {
                Pine | Reed | HomeBoat => "先救出落铃驿马夫",
                Outpost | HerbAid | FordLedger | ChainWolf => "先交付「古道狼患」",
                PlankBell | OldKiln | KilnBoar => "先交付「松烟马铃」",
                FakeSeal => "先交付「栈道碎铃」",
                SunkenBell | RiverCroc => "先交付「空船红绳」",
                MistTrial => "前往青岚庭挑战守卫",
                Breakthrough => "先交付「青岚问武」",
                Gorge | StoneStele | FourGates | BrokenStele => "先查明松烟与红绳两条线索",
                _ => "条件尚未满足",
            }
            .into();
        }
        if level < d.level {
            let area = match level {
                0..=4 => "茶马古道 · 云脚茶田",
                5..=11 => "茶马古道 · 响石桥",
                12..=14 => "茶马古道 · 落铃驿",
                15..=19 => "松烟窑场或白芦荡",
                20..=24 => "云松栈道或听潮桥",
                _ => "山寨或水寨",
            };
            return format!(
                "Lv.{level} / {}   还差 {} 级   {area}",
                d.level,
                d.level - level
            );
        }
        if self.complete(q) {
            return format!("回青墨镇 · {}找{}", d.npc.site(), d.npc.name());
        }
        if q == Caravan && !self.iron_down {
            return "落铃驿 · 击败铁辕后救出马夫".into();
        }
        if q == Gorge {
            return self.gorge_route(level).into();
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
}
