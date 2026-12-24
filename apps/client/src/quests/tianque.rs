//! Reconstruct the old dispatch in either order. Inspections and kills
//! are separate; only the former carry over from free exploration.
use super::{City::Tianque, Details, Item, Npc, Quest, Quest::*, Quests, Region, Stack, Stage};
use bevy::prelude::{Vec2, vec2};
pub(super) const QUESTS: &[Quest] = &[
    Receipt, LastLetter, StarDial, LostNames, Ledgers, RedSeal, Covenant, SkyGate,
];
pub(super) fn identity(npc: Npc) -> (&'static str, &'static str, &'static str) {
    use Npc::*;
    match npc {
        Clerk => ("苏澄", "迎云驿", "驿正"),
        Inn => ("云湘", "栖霞客栈", "掌柜"),
        Keeper => ("陆青", "掌牍阁", "掌牍人"),
        Coach => ("韩闻剑", "问剑坪", "教头"),
        Smith => ("桑铎", "铸剑台", "铸剑师"),
        Granny => ("闻笺", "寄书亭", "递书人"),
        Ink => ("简仪", "司星台", "司星官"),
        Herbalist => ("辛夷", "云芝堂", "药师"),
        Trader => ("罗真", "行商廊", "旧案证人"),
        Boatman => ("明渡", "飞舟埠", "舟师"),
        Driver => ("阿岑", "迎云驿", "驿车夫"),
    }
}
pub(super) fn details(q: Quest) -> Details {
    let (name, level, task, kills, inspections, npc, xp, gold, doses) = match q {
        Receipt => (
            "迟到的回执",
            150,
            "迎云驿西侧比对旧回执和账页",
            0,
            2,
            Npc::Clerk,
            22000,
            1900,
            5,
        ),
        LastLetter => (
            "栈外遗书",
            153,
            "查验封山碑，击退栈道刀客 8 名",
            8,
            1,
            Npc::Granny,
            26000,
            2050,
            6,
        ),
        StarDial => (
            "星盘逆行",
            160,
            "核对七星盘三处刻度，击退星砂使 6 名",
            6,
            3,
            Npc::Ink,
            29000,
            2200,
            7,
        ),
        LostNames => (
            "剑冢无名",
            170,
            "拓下残碑，击败负碑剑奴",
            1,
            1,
            Npc::Smith,
            34000,
            2350,
            8,
        ),
        Ledgers => (
            "禁庭两册",
            180,
            "依次查阅值夜房、照壁夹层的名册",
            0,
            2,
            Npc::Keeper,
            38500,
            2500,
            9,
        ),
        RedSeal => (
            "判笔偏锋",
            186,
            "击败掌刑判官，再核对朱批",
            1,
            1,
            Npc::Trader,
            44000,
            2650,
            10,
        ),
        Covenant => (
            "云上原盟",
            190,
            "读取天衡枢三面刻字，击败执镜人",
            1,
            3,
            Npc::Ink,
            50100,
            2800,
            11,
        ),
        SkyGate => (
            "重开天门",
            195,
            "在天外秘境击败天衡执令使",
            1,
            0,
            Npc::Clerk,
            72000,
            2950,
            12,
        ),

        _ => unreachable!("different chapter"),
    };
    Details {
        name,
        level,
        task,
        target: kills + inspections,
        inspections,
        npc,
        xp,
        gold,
        goods: Stack::new(Item::RevivePill, doses),
    }
}
fn clue(region: Option<Region>, p: Vec2) -> Option<(Quest, Option<u16>)> {
    use Region::*;
    let Some(r) = region else {
        return (p.distance(vec2(-14., -4.)) <= 3.).then_some((Receipt, None));
    };
    let at = |name| {
        crate::terrain::stops(r).iter().any(|&(n, pos)| {
            n == name && p.distance(pos) < 3.3 && r.walkable(p) && r.clear_line(p, pos)
        })
    };
    Some(match r {
        Skyway if at("封山碑") => (LastLetter, None),
        Stars if at("七星盘") => (StarDial, None),
        Tombs if at("残碑林") => (LostNames, None),
        Citadel if at("值夜房") => (Ledgers, Some(1)),
        Citadel if at("九重照壁") => (Ledgers, Some(2)),
        Citadel if at("朱批案") => (RedSeal, None),
        Empyrean if at("天衡枢") => (Covenant, None),
        _ => return None,
    })
}
impl Quests {
    fn archived(&self, q: Quest) -> u16 {
        self.inspected
            .get(&q)
            .or_else(|| self.archive.get(&q))
            .copied()
            .unwrap_or_default()
    }
    pub(crate) fn sky_prompt(&self, r: Option<Region>, p: Vec2) -> Option<&'static str> {
        let (q, order) = clue(r, p)?;
        let n = self.archived(q);
        if self.claimed.contains(&q) || n == q.details().inspections {
            return Some("回顾旧案");
        }
        if q == RedSeal && self.active.get(&q) != Some(&1) {
            return Some("先接取委托并击败掌刑判官");
        }
        if let Some(order) = order
            && order != n + 1
        {
            return Some(if n == 0 {
                "先查值夜房名册"
            } else {
                "再查九重照壁"
            });
        }
        Some(match (q, n) {
            (Receipt, 0) => "查验旧回执",
            (Receipt, _) => "比对驿站账页",
            (LastLetter, _) => "读封山碑背面",
            (StarDial, 0) => "校准天枢",
            (StarDial, 1) => "校准玉衡",
            (StarDial, _) => "校准摇光",
            (LostNames, _) => "拓印残碑",
            (Ledgers, 0) => "查阅值夜名册",
            (Ledgers, _) => "揭开照壁夹层",
            (RedSeal, _) => "核对朱批",
            (Covenant, 0) => "读盟书 · 首誓",
            (Covenant, 1) => "读盟书 · 守关",
            (Covenant, _) => "读盟书 · 开门",
            _ => unreachable!(),
        })
    }
    pub(crate) fn inspect_sky(&mut self, r: Option<Region>, p: Vec2) -> Option<&'static str> {
        let (q, order) = clue(r, p)?;
        let n = self.archived(q);
        if self.claimed.contains(&q) || n == q.details().inspections {
            return Some(self.reply(q));
        }
        if (q == RedSeal && self.active.get(&q) != Some(&1)) || order.is_some_and(|i| i != n + 1) {
            return self.sky_prompt(r, p);
        }
        if self.active.contains_key(&q) {
            self.credit(q, 0, Some(n + 1));
        } else {
            self.archive.insert(q, n + 1);
        }
        Some(match (q, n) {
            (Receipt, 0) => "故去十年的长老，竟在上月签了回执。",
            (StarDial, 0) => "天枢指北，铜针反转了一格。",
            (StarDial, 1) => "玉衡旁刻着旧历的闰月。",
            (Ledgers, 0) => "值夜簿只抄了一半，另一册藏在照壁里。",
            (Covenant, 0) => "执令者，持剑护关，勿向同袍。",
            (Covenant, 1) => "两衡相交，勿立其锋。",
            _ => self.reply(q),
        })
    }
    pub(super) fn sky_status(&self, q: Quest, level: u16) -> String {
        let d = q.details();
        match self.stage(q, level) {
            Stage::Done => "已完成".into(),
            Stage::Locked => format!("先完成「{}」", self.missing(q).unwrap().name()),
            Stage::Training => format!(
                "Lv.{} · 去{}练级",
                d.level,
                match level {
                    0..=159 => "云栈古道",
                    160..=169 => "悬星群岛",
                    170..=179 => "万剑冢",
                    180..=189 => "九霄禁庭",
                    _ => "天外秘境",
                }
            ),
            Stage::Deliver => format!("{} · 找{}", d.npc.at(Tianque).1, d.npc.at(Tianque).0),
            Stage::Active(n) => format!(
                "{}  {n}/{}",
                match q {
                    Receipt => "迎云驿西侧",
                    LastLetter => "云栈 · 碑文与刀客",
                    StarDial => "群岛 · 星盘与星砂使",
                    LostNames => "剑冢 · 拓碑与剑奴",
                    Ledgers => "禁庭 · 值夜房和照壁",
                    RedSeal => "禁庭 · 判官与朱批",
                    Covenant => "天衡枢 · 盟书与执镜人",
                    SkyGate => "击败天衡执令使",
                    _ => unreachable!(),
                },
                d.target
            ),
        }
    }
    pub(super) fn sky_briefing(&self, q: Quest, level: u16) -> String {
        if self.claimed.contains(&q) {
            return self.reply(q).into();
        }
        let d = q.details();
        let mut text = self.sky_status(q, level);
        if let Some(missing) = self.missing(q) {
            let (name, site, _) = missing.details().npc.at(Tianque);
            text.push_str(&format!(" · {site}找{name}"));
        } else if self.active.contains_key(&q) && d.inspections > 0 && d.quantity() > 0 {
            text.push_str(&format!(
                "\n查验 {}/{}   击退 {}/{}",
                self.archived(q),
                d.inspections,
                self.active[&q],
                d.quantity()
            ));
        }
        text
    }
    pub(crate) fn sky_greeting(&self, npc: Npc) -> &'static str {
        use Npc::*;
        match npc {
            Clerk if self.claimed.contains(&SkyGate) => "天门重开，北关的家书已全数发出。",
            Clerk if self.claimed.contains(&Receipt) => "栈外有遗书，群岛有星盘。哪头先走都成。",
            Clerk => "驿站西侧有封怪信，请你替我看看。",
            Granny => "碑背有封未寄出的家书。",
            Ink => "你见过会倒走的星盘么？",
            Keeper => "名册一式两份，少了哪本都不能定案。",
            Trader => "朱批未干时，我是唯一在场的人。",
            Smith => "人名磨得掉，剑灰里的刻痕却还在。",
            Coach => "问剑坪上，先学会让过剑锋。",
            Inn => "楼上能望见北天门，住一晚吧。",
            Herbalist => "九转还魂丹已装好。",
            Boatman => "索桥尽头便是群岛。",
            Driver => "下趟驿车即刻启程。",
        }
    }
    pub(crate) fn sky_talk(&self, npc: Npc, level: u16) -> String {
        if let Some(q) = self.pending(Tianque).find(|q| q.details().npc == npc) {
            return format!("{}\n{}", q.details().task, self.sky_briefing(q, level));
        }
        if let Some(&q) = QUESTS
            .iter()
            .rev()
            .find(|q| q.details().npc == npc && self.claimed.contains(q))
        {
            return self.reply(q).into();
        }
        format!(
            "{}\n西栈门通古道，东索桥通群岛。\n经北陵、东北廊，再往北天门。",
            self.sky_greeting(npc)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Bag, progression::Progress, wild::Kind};
    #[test]
    fn both_orders_reload_and_early_evidence() {
        for reversed in [false, true] {
            let mut q = Quests::default();
            let mut p = Progress {
                level: 200,
                ..Default::default()
            };
            let mut b = Bag::default();
            q.kill(Region::Empyrean, Kind::Arbiter);
            q.kill(Region::Skyway, Kind::CliffSaber);
            let inspect = |q: &mut Quests, r, name| {
                let pos = crate::terrain::stops(r)
                    .iter()
                    .find(|&&(n, _)| n == name)
                    .unwrap()
                    .1;
                assert!(q.sky_prompt(Some(r), pos).is_some());
                q.inspect_sky(Some(r), pos).unwrap();
            };
            inspect(&mut q, Region::Skyway, "封山碑");
            inspect(&mut q, Region::Citadel, "九重照壁");
            assert!(!q.archive.contains_key(&Ledgers));
            q.refresh_at(Tianque, 200);
            let mut order = QUESTS.to_vec();
            if reversed {
                order.swap(1, 2);
            }
            let mut total = 0;
            for task in order {
                let d = task.details();
                match task {
                    Receipt => {
                        for _ in 0..2 {
                            q.inspect_sky(None, vec2(-14., -4.)).unwrap();
                        }
                    }
                    LastLetter => {
                        assert_eq!(q.stage(task, 200), Stage::Active(1));
                        for _ in 0..8 {
                            q.kill(Region::Skyway, Kind::CliffSaber);
                        }
                    }
                    StarDial => {
                        for _ in 0..3 {
                            inspect(&mut q, Region::Stars, "七星盘");
                        }
                        for _ in 0..6 {
                            q.kill(Region::Stars, Kind::StarSand);
                        }
                    }
                    LostNames => {
                        inspect(&mut q, Region::Tombs, "残碑林");
                        q.kill(Region::Tombs, Kind::TabletSlave);
                    }
                    Ledgers => {
                        inspect(&mut q, Region::Citadel, "值夜房");
                        inspect(&mut q, Region::Citadel, "九重照壁");
                    }
                    RedSeal => {
                        inspect(&mut q, Region::Citadel, "朱批案");
                        assert_eq!(q.archived(task), 0);
                        q.kill(Region::Citadel, Kind::Judge);
                        inspect(&mut q, Region::Citadel, "朱批案");
                    }
                    Covenant => {
                        for _ in 0..3 {
                            inspect(&mut q, Region::Empyrean, "天衡枢");
                        }
                        q.kill(Region::Empyrean, Kind::MirrorBearer);
                    }
                    SkyGate => {}
                    _ => unreachable!(),
                }
                q.validate().unwrap();
                assert_eq!(q.stage(task, 200), Stage::Deliver);
                q.deliver_at(Tianque, task, d.npc, &mut p, &mut b).unwrap();
                total += d.xp;
                q = serde_json::from_slice(&serde_json::to_vec(&q).unwrap()).unwrap();
                q.validate().unwrap();
                let snapshot = (q.clone(), p.clone(), b.clone());
                assert!(q.deliver_at(Tianque, task, d.npc, &mut p, &mut b).is_err());
                assert_eq!(snapshot, (q.clone(), p.clone(), b.clone()));
            }
            assert_eq!(total, 315600);
            assert_eq!(p.points(), 239);
            assert_eq!(u64::from(p.prestige) * p.needed() + p.current_xp(), total);
        }
    }
}

#[test]
fn delivery_through_level_cap_is_atomic_and_preserves_prestige_on_reload() {
    use crate::{
        inventory::{Bag, CAPACITY},
        progression::Progress,
    };
    let mut p = Progress {
        level: 199,
        enhancement: 100,
        ..Default::default()
    };
    p.xp = p.needed() - 1;
    let mut q = Quests::default();
    q.refresh_at(Tianque, p.level);
    for _ in 0..2 {
        q.inspect_sky(None, vec2(-14., -4.)).unwrap();
    }
    let mut b = Bag {
        slots: vec![Stack::new(Item::RareGear, 1); CAPACITY],
        ..Default::default()
    };
    let snapshot = (p.clone(), q.clone(), b.clone());
    assert!(
        q.deliver_at(Tianque, Receipt, Npc::Clerk, &mut p, &mut b)
            .is_err()
    );
    assert_eq!((p.clone(), q.clone(), b.clone()), snapshot);
    b.slots.clear();
    q.deliver_at(Tianque, Receipt, Npc::Clerk, &mut p, &mut b)
        .unwrap();
    assert_eq!(
        (p.level, p.points(), p.current_xp()),
        (200, 239, Receipt.details().xp - 1)
    );
    let stats = p.stats();
    p.gain(2 * p.needed() + 1);
    let bytes = serde_json::to_vec(&(q.clone(), p.clone(), b.clone())).unwrap();
    let (mut q2, mut p2, mut b2): (Quests, Progress, Bag) = serde_json::from_slice(&bytes).unwrap();
    p2.validate().unwrap();
    assert_eq!((p2.prestige, p2.current_xp()), (2, Receipt.details().xp));
    assert_eq!(p2.stats(), stats);
    assert!(
        q2.deliver_at(Tianque, Receipt, Npc::Clerk, &mut p2, &mut b2)
            .is_err()
    );
    assert_eq!((p2, q2, b2), (p, q, b));
}
