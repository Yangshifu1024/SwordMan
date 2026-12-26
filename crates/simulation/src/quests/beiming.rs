//! The northern dispatches. Each investigation belongs to one accepted
//! contract. Travel records, boss respawns and rewards have separate lives.
use super::{Details, Item, Npc, Quest, Quest::*, Quests, Region, Stack, Stage};
use crate::scene::City::Beiming;
use bevy::prelude::{Vec2, vec2};

mod speech;
#[cfg(test)]
mod tests;

pub(super) const QUESTS: &[Quest] = &[
    EmptyBags,
    SnowTracks,
    MirrorSeal,
    SwordLedger,
    Beacons,
    FalseOrder,
    BronzeBells,
    NorthernFire,
];

pub(super) fn identity(npc: Npc) -> (&'static str, &'static str, &'static str) {
    use Npc::*;
    match npc {
        Clerk => ("陆遥", "归雁驿", "驿使"),
        Inn => ("林照雪", "松灯客栈", "掌柜"),
        Smith => ("顾砧", "铁作房", "铁匠"),
        Granny => ("何朔", "候猎棚", "猎户"),
        Boatman => ("陶九", "冰埠", "渔娘"),
        Keeper => ("秦峤", "烽火台", "关尉"),
        Trader => ("程雁", "军需市", "斥候"),
        Ink => ("温衡", "文案房", "匠师"),
        Herbalist => ("祁青", "炉边药堂", "药师"),
        Coach => ("段威", "鸣雪校场", "教头"),
        Driver => ("许朔", "归雁驿", "驿车夫"),
    }
}

pub(super) fn details(quest: Quest) -> Details {
    use Item::{JadePill, RevivePill};
    use Npc::*;
    let (name, level, task, inspections, kills, npc, xp, gold, medicine, quantity) = match quest {
        EmptyBags => (
            "空袋来信",
            100,
            "归雁驿 · 查验三封空袋",
            3,
            0,
            Clerk,
            15_000,
            1200,
            JadePill,
            5,
        ),
        SnowTracks => (
            "雪下车辙",
            103,
            "辨认车轴，击退八名伐木匪",
            1,
            8,
            Granny,
            19_000,
            1400,
            JadePill,
            6,
        ),
        MirrorSeal => (
            "冰中倒印",
            110,
            "找回铜印，击退六名投网客",
            1,
            6,
            Boatman,
            21_000,
            1600,
            JadePill,
            6,
        ),
        SwordLedger => (
            "断剑同炉",
            120,
            "核对账册，击败炉盔监工",
            1,
            1,
            Smith,
            24_000,
            1800,
            RevivePill,
            4,
        ),
        Beacons => (
            "一烽未应",
            130,
            "伏龙雪岭 · 依次查验遮火板",
            3,
            0,
            Trader,
            26_500,
            2000,
            RevivePill,
            5,
        ),
        FalseOrder => (
            "封关错令",
            136,
            "击败断旗校尉，验明封关令",
            1,
            1,
            Keeper,
            30_000,
            2300,
            RevivePill,
            6,
        ),
        BronzeBells => (
            "铜羽有声",
            140,
            "比对三组铃声，击败镇门铜人",
            3,
            1,
            Ink,
            35_300,
            2600,
            RevivePill,
            7,
        ),
        NorthernFire => (
            "重燃北烽",
            145,
            "玄冰地宫 · 击败守关偃师",
            0,
            1,
            Clerk,
            51_000,
            3500,
            RevivePill,
            8,
        ),
        _ => unreachable!("not a northern contract"),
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
        goods: Stack::new(medicine, quantity),
    }
}

const MAIL: Vec2 = vec2(-14., -4.);
const REACH: f32 = 3.4;

fn station(region: Region, name: &str) -> Option<Vec2> {
    crate::terrain::stops(region)
        .iter()
        .find(|(label, _)| *label == name)
        .map(|&(_, point)| point)
}

fn evidence(region: Option<Region>, p: Vec2) -> Option<(Quest, Option<u16>)> {
    let Some(r) = region else {
        return (p.distance(MAIL) <= REACH).then_some((EmptyBags, None));
    };
    let near = |name| {
        station(r, name).is_some_and(|point| {
            p.distance(point) <= REACH
                && r.walkable(p)
                && r.clear_line(p, point)
                && (crate::terrain::height(r, p) - crate::terrain::height(r, point)).abs() <= 0.45
        })
    };
    Some(match r {
        Region::Frost if near("雪辙坡") => (SnowTracks, Some(1)),
        Region::Lake if near("冰眼浅滩") => (MirrorSeal, Some(1)),
        Region::Mine if near("旧磅房") => (SwordLedger, Some(1)),
        Region::Ridge if near("一烽台") => (Beacons, Some(1)),
        Region::Ridge if near("二烽台") => (Beacons, Some(2)),
        Region::Ridge if near("三烽台") => (Beacons, Some(3)),
        Region::Ridge if near("断旗校尉") => (FalseOrder, Some(1)),
        Region::Palace if near("铜羽廊") => (BronzeBells, None),
        _ => return None,
    })
}

impl Quests {
    /// The HUD and command handler use the same landmark, height and sight
    /// checks. Looking at an object never advances an investigation.
    pub(crate) fn investigation_prompt(
        &self,
        region: Option<Region>,
        p: Vec2,
    ) -> Option<&'static str> {
        let (q, target) = evidence(region, p)?;
        if self.claimed.contains(&q) {
            return Some("回顾案情");
        }
        let Some(&kills) = self.active.get(&q) else {
            return Some("察看线索    ·    接取委托后须重新查验");
        };
        let read = self.inspected.get(&q).copied().unwrap_or_default();
        if read == q.details().inspections {
            return Some("核对线索    ·    已查明");
        }
        Some(match (q, read) {
            (EmptyBags, 0) => "拆开第一封空袋    ·    0 / 3",
            (EmptyBags, 1) => "拆开第二封空袋    ·    1 / 3",
            (EmptyBags, _) => "拆开第三封空袋    ·    2 / 3",
            (SnowTracks, _) => "辨认雪辙里的车轴",
            (MirrorSeal, _) => "捞起冰下的铜印",
            (SwordLedger, _) => "查验旧磅房账册",
            (Beacons, _) if target != Some(read + 1) => "核对旗语    ·    须依次查验三烽台",
            (Beacons, 0) => "查验一烽台遮火板    ·    0 / 3",
            (Beacons, 1) => "查验二烽台遮火板    ·    1 / 3",
            (Beacons, _) => "查验三烽台遮火板    ·    2 / 3",
            (FalseOrder, _) if kills == 0 => "察看驻地    ·    先击败断旗校尉",
            (FalseOrder, _) => "查验封关令",
            (BronzeBells, 0) => "辨认第一组铃纹    ·    0 / 3",
            (BronzeBells, 1) => "辨认第二组铃纹    ·    1 / 3",
            (BronzeBells, _) => "辨认第三组铃纹    ·    2 / 3",
            _ => unreachable!("unmapped investigation"),
        })
    }

    /// Caller verifies a grounded, living hero in the local scene. None is
    /// the table at the Beiming post house. Separate bags and bells at one
    /// station are examined on distinct interaction presses.
    pub(crate) fn investigate(&mut self, region: Option<Region>, p: Vec2) -> Option<&'static str> {
        let (q, target) = evidence(region, p)?;
        if self.claimed.contains(&q) {
            return Some(self.reply(q));
        }
        let Some(&kills) = self.active.get(&q) else {
            return Some("此处留有线索，接取对应委托后再查验。");
        };
        let d = q.details();
        let previous = self.inspected.get(&q).copied().unwrap_or_default();
        if previous == d.inspections {
            return Some("此处线索已查明，可在委托簿查看下一步。");
        }
        if q == FalseOrder && kills == 0 {
            return Some("校尉握着半张封关令。先击败他，再查验令纸。");
        }
        let next = previous + 1;
        if target.is_some_and(|step| step != next) {
            return Some(match next {
                1 => "从一烽台开始，沿旗杆的指向依次查验。",
                2 => "一烽的铜索向北牵去，下一处是二烽台。",
                _ => "循着火光去三烽台，最后一块遮火板还未查验。",
            });
        }
        self.credit(q, 0, Some(next));
        Some(match (q, next) {
            (EmptyBags, 1) => "一封 · 袋口蜡封完好，底线却换了。再查第二封。",
            (EmptyBags, 2) => "二封 · 针脚里藏着黑松针。再查第三封。",
            (EmptyBags, _) => "三封 · 缝里落下半片铜羽。找陆遥核对。",
            (SnowTracks, _) => "车轴上没有重载的压痕，驿车出关时是空的。",
            (MirrorSeal, _) => "薄冰下藏着一枚铜印，羽纹竟是反刻的。",
            (SwordLedger, _) => "账册夹页 · 废剑入炉，改铸铜令三十面。",
            (Beacons, 1) => "一烽 · 遮火板被细索锁住了。沿索找二烽台。",
            (Beacons, 2) => "二烽 · 索头被割断，去三烽台查看另一端。",
            (Beacons, _) => "三烽 · 遮火板打开了，火光照出一面倒旗。",
            (FalseOrder, _) => "封关令 · 铜羽朝向倒置，落款处却盖着官印。",
            (BronzeBells, 1) => "一铃 · 单羽纹，短响一声。再辨第二组。",
            (BronzeBells, 2) => "二铃 · 双羽纹，短响两声。再辨第三组。",
            (BronzeBells, _) => "三铃 · 逆羽纹，余音绵长。假令来自内殿！",
            _ => unreachable!("unmapped investigation"),
        })
    }

    pub(super) fn beiming_status(&self, q: Quest, level: u16) -> String {
        let d = q.details();
        if let Some(prior) = self.missing(q) {
            let (name, site, _) = prior.details().npc.at(Beiming);
            return format!("先交「{}」 · {site}找{name}", prior.name());
        }
        if level < d.level {
            let area = match level {
                0..=99 => "日轮遗址",
                100..=109 => "寒松林",
                110..=119 => "冰镜湖",
                120..=129 => "断剑矿窟",
                130..=139 => "伏龙雪岭",
                _ => "玄冰地宫",
            };
            return format!("还差 {} 级 · {area}", d.level - level);
        }
        if self.complete(q) {
            let (name, site, _) = d.npc.at(Beiming);
            return format!("回北溟关 · {site}找{name}");
        }
        let kills = self.active.get(&q).copied().unwrap_or_default();
        let steps = self.inspected.get(&q).copied().unwrap_or_default();
        match q {
            EmptyBags => format!("归雁驿 · 陆遥左侧案台查袋 {steps}/3"),
            SnowTracks if steps == 0 => "寒松林 · 雪辙坡查验车轴".into(),
            SnowTracks => format!("寒松林 · 伐木匪 {kills}/8"),
            MirrorSeal if steps == 0 => "冰镜湖 · 冰眼浅滩找回铜印".into(),
            MirrorSeal => format!("冰镜湖 · 投网客 {kills}/6"),
            SwordLedger if steps == 0 => "断剑矿窟 · 旧磅房核账".into(),
            SwordLedger => "断剑矿窟 · 击败炉盔监工".into(),
            Beacons => match steps {
                0 => "伏龙雪岭 · 查一烽台".into(),
                1 => "伏龙雪岭 · 查二烽台".into(),
                _ => "伏龙雪岭 · 查三烽台".into(),
            },
            FalseOrder if kills == 0 => "伏龙雪岭 · 击败断旗校尉".into(),
            FalseOrder => "伏龙雪岭 · 校尉驻地验令".into(),
            BronzeBells if steps < 3 => format!("玄冰地宫 · 铜羽廊辨铃 {steps}/3"),
            BronzeBells => "玄冰地宫 · 击败镇门铜人".into(),
            NorthernFire => "玄冰地宫 · 内殿挑战守关偃师".into(),
            _ => unreachable!("not a northern contract"),
        }
    }

    pub(super) fn beiming_briefing(&self, q: Quest, level: u16) -> String {
        match self.stage(q, level) {
            Stage::Active(_) if q == NorthernFire => {
                "看旗避直线，越过双铃夹角，旋轮收势后贴身。".into()
            }
            Stage::Active(_) if q.details().inspections > 0 && q.details().quantity() > 0 => {
                let d = q.details();
                let kills = self.active.get(&q).copied().unwrap_or_default();
                let steps = self.inspected.get(&q).copied().unwrap_or_default();
                format!(
                    "查验 {steps}/{} · 击败 {kills}/{}   {}",
                    d.inspections,
                    d.quantity(),
                    self.status(q, level)
                )
            }
            Stage::Done => self.reply(q).into(),
            _ => self.status(q, level),
        }
    }
}
