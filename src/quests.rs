//! First-chapter quest state. Kill credit, collected quantities, permanent
//! story flags and one-time reward claims have separate lifetimes.
mod story;
use crate::{
    inventory::{Bag, Item, Stack},
    progression::Progress,
    scene::Region,
    wild::Kind,
};
use bevy::prelude::Component;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Npc {
    Inn,
    Clerk,
    Keeper,
    Coach,
    Smith,
    Granny,
    Ink,
    Herbalist,
    Trader,
    Boatman,
    Driver,
}

impl Npc {
    pub const ALL: [Self; 10] = [
        Self::Inn,
        Self::Clerk,
        Self::Keeper,
        Self::Coach,
        Self::Smith,
        Self::Granny,
        Self::Ink,
        Self::Herbalist,
        Self::Trader,
        Self::Boatman,
    ];

    fn identity(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Inn => ("顾三娘", "听雨客栈", "掌柜"),
            Self::Clerk => ("许知白", "砚心坪", "书吏"),
            Self::Keeper => ("石伯", "望水楼", "守闸人"),
            Self::Coach => ("裴照", "青岚庭", "教头"),
            Self::Smith => ("鲁九锤", "鸣铁铺", "铁匠"),
            Self::Granny => ("槐婆婆", "槐荫里", "街坊"),
            Self::Ink => ("岑墨生", "松烟墨坊", "制墨师"),
            Self::Herbalist => ("白芷", "百草集", "药师"),
            Self::Trader => ("钱有余", "百草集", "行商"),
            Self::Boatman => ("伍长篙", "归帆埠", "船工"),
            Self::Driver => ("马夫", "落铃驿", "商队车夫"),
        }
    }
    pub fn at(self, city: crate::scene::City) -> (&'static str, &'static str, &'static str) {
        use Npc::*;
        if city == crate::scene::City::Qingmo {
            return (self.name(), self.site(), self.role());
        }
        match self {
            Inn => ("桑娘", "迎沙客栈", "掌柜"),
            Clerk => ("沈驿", "赤霞驿", "驿丞"),
            Keeper => ("乌老", "日轮关", "守闸人"),
            Coach => ("卫烈", "飞沙武馆", "教头"),
            Smith => ("铁昆", "赤炉坊", "铁匠"),
            Granny => ("枣婆婆", "胡杨里", "街坊"),
            Ink => ("迟衡", "量水台", "量水师"),
            Herbalist => ("苏木", "绿洲药市", "药师"),
            Trader => ("陆百川", "绿洲药市", "行商"),
            Boatman => ("骆九", "行商栈", "驼队长"),
            Driver => self.identity(),
        }
    }
    pub fn level_at(self, city: crate::scene::City) -> u16 {
        self.display_level()
            + if city == crate::scene::City::Chixia {
                50
            } else {
                0
            }
    }
    pub fn name(self) -> &'static str {
        self.identity().0
    }
    pub fn site(self) -> &'static str {
        self.identity().1
    }
    /// Display only. Meeting, buying from or turning in to an NPC is never
    /// gated by the level shown in their nameplate or conversation.
    pub fn display_level(self) -> u16 {
        match self {
            Self::Inn => 12,
            Self::Clerk => 8,
            Self::Keeper => 40,
            Self::Coach => 50,
            Self::Smith => 35,
            Self::Granny => 6,
            Self::Ink => 25,
            Self::Herbalist => 28,
            Self::Trader => 16,
            Self::Boatman => 20,
            Self::Driver => 10,
        }
    }

    pub fn role(self) -> &'static str {
        self.identity().2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Quest {
    Wolves,
    Caravan,
    Cargo,
    Pine,
    Reed,
    Gorge,
}

pub(crate) struct Details {
    pub name: &'static str,
    pub level: u16,
    pub task: &'static str,
    pub target: u16,
    pub npc: Npc,
    pub xp: u64,
    pub gold: u64,
    pub goods: Stack,
}

impl Quest {
    pub const ALL: [Self; 6] = [
        Self::Wolves,
        Self::Caravan,
        Self::Cargo,
        Self::Pine,
        Self::Reed,
        Self::Gorge,
    ];
    pub fn details(self) -> Details {
        let (name, level, task, target, npc, xp, gold, item, count) = match self {
            Self::Wolves => (
                "古道狼患",
                1,
                "茶马古道 · 灰脊狼",
                10,
                Npc::Inn,
                150,
                80,
                Item::Jinchuang,
                5,
            ),
            Self::Caravan => (
                "商队的下落",
                5,
                "落铃驿 · 救出马夫",
                1,
                Npc::Inn,
                450,
                120,
                Item::Jinchuang,
                10,
            ),
            Self::Cargo => (
                "茶田遗货",
                5,
                "云脚茶田 · 拾取商队货签",
                3,
                Npc::Boatman,
                250,
                60,
                Item::Jinchuang,
                3,
            ),
            Self::Pine => (
                "松烟马铃",
                12,
                "松烟岭 · 击败敌人",
                8,
                Npc::Ink,
                5200,
                300,
                Item::SmallPill,
                5,
            ),
            Self::Reed => (
                "空船红绳",
                15,
                "白芦渡 · 击败敌人",
                8,
                Npc::Boatman,
                6000,
                360,
                Item::SmallPill,
                5,
            ),
            Self::Gorge => (
                "望水晨钟",
                30,
                "沉砚峡 · 击败首领",
                1,
                Npc::Keeper,
                24_000,
                800,
                Item::LargePill,
                5,
            ),
        };
        Details {
            name,
            level,
            task,
            target,
            npc,
            xp,
            gold,
            goods: Stack::new(item, count),
        }
    }
    pub fn name(self) -> &'static str {
        self.details().name
    }
    pub fn reward(self) -> String {
        let d = self.details();
        format!(
            "经验 {}    金币 {}    {} × {}",
            d.xp,
            d.gold,
            d.goods.item.name(),
            d.goods.count
        )
    }
}

#[derive(Component, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quests {
    active: BTreeMap<Quest, u16>,
    claimed: BTreeSet<Quest>,
    tracked: Option<Quest>,
    muted: bool,
    iron_down: bool,
    rescued: bool,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Stage {
    Locked,
    Training,
    Active(u16),
    Deliver,
    Done,
}
impl Quests {
    pub fn validate(&self) -> Result<(), String> {
        if self.rescued && !self.iron_down
            || self
                .active
                .iter()
                .any(|(&q, &n)| n > q.details().target || self.claimed.contains(&q))
            || self
                .claimed
                .iter()
                .chain(self.active.keys())
                .any(|&q| !self.available(q))
            || self.claimed.contains(&Quest::Caravan) && !self.rescued
            || self
                .active
                .get(&Quest::Caravan)
                .is_some_and(|&n| n != u16::from(self.rescued))
        {
            return Err("任务记录与剧情进度不符".into());
        }
        Ok(())
    }

    fn available(&self, q: Quest) -> bool {
        match q {
            Quest::Pine | Quest::Reed => self.rescued,
            Quest::Gorge => self.north_open(),
            _ => true,
        }
    }
    pub fn pine_unlocked(&self) -> bool {
        self.claimed.contains(&Quest::Pine)
    }
    pub fn ferry_open(&self) -> bool {
        self.claimed.contains(&Quest::Reed)
    }
    pub fn north_open(&self) -> bool {
        self.pine_unlocked() && self.ferry_open()
    }
    pub fn rescued(&self) -> bool {
        self.rescued
    }
    pub fn needs_cargo(&self) -> bool {
        self.cargo_remaining() > 0
    }
    pub(crate) fn cargo_remaining(&self) -> u32 {
        self.active.get(&Quest::Cargo).map_or(0, |&n| {
            u32::from(Quest::Cargo.details().target.saturating_sub(n))
        })
    }

    /// Returns the first newly accepted quest for a short notification.
    pub fn refresh(&mut self, level: u16) -> Option<Quest> {
        let mut first = None;
        for q in Quest::ALL {
            if level >= q.details().level
                && self.available(q)
                && !self.claimed.contains(&q)
                && !self.active.contains_key(&q)
            {
                self.active
                    .insert(q, u16::from(q == Quest::Caravan && self.rescued));
                first.get_or_insert(q);
            }
        }
        first
    }

    fn add(&mut self, q: Quest, amount: u32) {
        if let Some(count) = self.active.get_mut(&q) {
            *count = count
                .saturating_add(amount.min(u16::MAX as u32) as u16)
                .min(q.details().target);
        }
    }

    pub fn kill(&mut self, region: Region, kind: Kind) {
        match (region, kind) {
            (_, Kind::Guard) => {}
            (Region::Chama, Kind::Wolf) => self.add(Quest::Wolves, 1),
            (Region::Chama, Kind::Iron) => self.iron_down = true,
            (Region::Pine, _) => self.add(Quest::Pine, 1),
            (Region::Reed, _) => self.add(Quest::Reed, 1),
            (Region::Gorge, Kind::Boss) => self.add(Quest::Gorge, 1),
            _ => {}
        }
    }

    /// This amount comes from Bag::pickup, never the original drop size.
    pub fn collect(&mut self, item: Item, amount: u32) {
        if item == Item::Quest {
            self.add(Quest::Cargo, amount);
        }
    }

    pub fn rescue(&mut self) -> Result<(), String> {
        if self.rescued {
            return Err("马夫已经获救".into());
        }
        if !self.iron_down {
            return Err("先击败守在落铃驿的铁辕".into());
        }
        self.rescued = true;
        self.add(Quest::Caravan, 1);
        Ok(())
    }

    fn complete(&self, q: Quest) -> bool {
        self.active.get(&q) == Some(&q.details().target)
    }

    pub(crate) fn deliveries(&self, npc: Npc) -> impl Iterator<Item = Quest> + '_ {
        Quest::ALL
            .into_iter()
            .filter(move |&q| self.complete(q) && q.details().npc == npc)
    }

    pub fn ready(&self, npc: Npc) -> Option<Quest> {
        self.deliveries(npc).next()
    }

    pub fn deliver(
        &mut self,
        q: Quest,
        npc: Npc,
        progress: &mut Progress,
        bag: &mut Bag,
    ) -> Result<(), String> {
        let d = q.details();
        if self.claimed.contains(&q) {
            return Err("这份酬谢已经领取".into());
        }
        if !self.complete(q) || npc != d.npc || progress.level < d.level {
            return Err("请先完成任务并找到交付人".into());
        }
        let mut next = bag.clone();
        if q == Quest::Cargo {
            next.spend(0, &[Stack::new(Item::Quest, d.target.into())])?;
        }
        next.grant(d.gold, &[d.goods])?;
        *bag = next;
        progress.gain(d.xp);
        self.active.remove(&q);
        self.claimed.insert(q);
        if self.tracked == Some(q) {
            self.tracked = None;
        }
        self.refresh(progress.level);
        Ok(())
    }

    fn pending(&self) -> impl Iterator<Item = Quest> + '_ {
        Quest::ALL
            .into_iter()
            .filter(|&q| self.available(q) && !self.claimed.contains(&q))
    }

    pub fn current(&self) -> Option<Quest> {
        if self.muted {
            return None;
        }
        self.tracked
            .filter(|&q| self.available(q) && !self.claimed.contains(&q))
            .or_else(|| self.pending().find(|&q| self.active.contains_key(&q)))
            .or_else(|| self.pending().next())
    }

    pub fn cycle(&mut self) {
        let next = if let Some(current) = self.current() {
            self.pending().skip_while(|&q| q != current).nth(1)
        } else {
            self.pending().next()
        };
        self.muted = next.is_none();
        self.tracked = next;
    }

    pub fn destination(&self) -> Option<Npc> {
        self.current()
            .filter(|&q| self.complete(q))
            .map(|q| q.details().npc)
    }

    pub fn status(&self, q: Quest, level: u16) -> String {
        let d = q.details();
        if self.claimed.contains(&q) {
            return "已完成".into();
        }
        if !self.available(q) {
            return if q == Quest::Gorge {
                "先查明松烟与红绳两条线索"
            } else {
                "先救出落铃驿马夫"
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
        if q == Quest::Caravan && !self.iron_down {
            return "落铃驿 · 击败铁辕后救出马夫".into();
        }
        if q == Quest::Gorge {
            return self.gorge_route(level).into();
        }
        format!(
            "{}   {} / {}",
            d.task,
            self.active.get(&q).copied().unwrap_or(0),
            d.target
        )
    }

    pub fn tracker(&self, level: u16) -> Option<(&'static str, String)> {
        match self.current() {
            Some(q) => Some((q.name(), self.status(q, level))),
            None if self.muted => None,
            None => Some(("第一章委托已全部完成", String::new())),
        }
    }

    #[cfg(test)]
    fn summary(&self, level: u16) -> String {
        self.tracker(level)
            .map_or_else(String::new, |(name, detail)| {
                if detail.is_empty() {
                    name.into()
                } else {
                    format!("{name}   ·   {detail}")
                }
            })
    }

    pub fn stage(&self, q: Quest, level: u16) -> Stage {
        if self.claimed.contains(&q) {
            Stage::Done
        } else if !self.available(q) {
            Stage::Locked
        } else if level < q.details().level {
            Stage::Training
        } else if self.complete(q) {
            Stage::Deliver
        } else {
            Stage::Active(self.active.get(&q).copied().unwrap_or_default())
        }
    }

    pub fn follow(&mut self, q: Quest) {
        if self.pending().any(|p| p == q) {
            self.muted = self.current() == Some(q);
            self.tracked = (!self.muted).then_some(q);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::CAPACITY;

    #[test]
    fn wolves_only_count_in_chama_and_full_bag_keeps_reward_available() {
        let mut q = Quests::default();
        assert_eq!(q.refresh(1), Some(Quest::Wolves));
        q.kill(Region::Pine, Kind::Wolf);
        q.kill(Region::Chama, Kind::WolfKing);
        for _ in 0..9 {
            q.kill(Region::Chama, Kind::Wolf);
        }
        assert!(q.summary(1).contains("9 / 10"));
        assert_eq!(q.ready(Npc::Inn), None);
        q.kill(Region::Chama, Kind::Wolf);
        assert_eq!(q.destination(), Some(Npc::Inn));
        let mut p = Progress::default();
        let mut bag = Bag {
            slots: vec![Stack::new(Item::RareGear, 1); CAPACITY],
            ..Bag::default()
        };
        let before = (q.clone(), p.clone(), bag.clone());
        assert!(
            q.deliver(Quest::Wolves, Npc::Trader, &mut p, &mut bag)
                .is_err()
        );
        assert!(
            q.deliver(Quest::Wolves, Npc::Inn, &mut p, &mut bag)
                .is_err()
        );
        assert_eq!((q.clone(), p.clone(), bag.clone()), before);
        bag.slots.pop();
        q.deliver(Quest::Wolves, Npc::Inn, &mut p, &mut bag)
            .unwrap();
        let mut expected = Progress::default();
        expected.gain(150);
        assert_eq!(p, expected);
        assert_eq!((bag.gold, bag.count(Item::Jinchuang)), (80, 5));
        let mut loaded: Quests = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
        loaded.validate().unwrap();
        loaded.kill(Region::Chama, Kind::Wolf);
        assert_eq!(loaded.refresh(3), None);
        assert!(
            loaded
                .deliver(Quest::Wolves, Npc::Inn, &mut p, &mut bag)
                .is_err()
        );
        assert_eq!(loaded, q);
        assert_eq!(p, expected);
        assert_eq!((bag.gold, bag.count(Item::Jinchuang)), (80, 5));
        assert!(loaded.summary(3).contains("还差 2 级"));
        assert!(loaded.summary(3).contains("云脚茶田"));
        assert_eq!(loaded.refresh(5), Some(Quest::Caravan));
        assert!(loaded.summary(5).contains("铁辕"));
    }

    #[test]
    fn cargo_counts_collected_items_and_can_reuse_the_slot_freed_on_delivery() {
        let mut q = Quests::default();
        q.refresh(5);
        let mut p = Progress {
            level: 5,
            ..Progress::default()
        };
        let mut bag = Bag {
            slots: vec![Stack::new(Item::RareGear, 1); CAPACITY],
            ..Bag::default()
        };
        let mut cargo = Stack::new(Item::Quest, 3);
        q.collect(Item::Quest, bag.pickup(&mut cargo, false));
        q.collect(Item::Fang, 3);
        assert!(q.needs_cargo());
        assert_eq!(q.active[&Quest::Cargo], 0);
        bag.slots.pop();
        q.collect(Item::Quest, bag.pickup(&mut cargo, true));
        assert!(!q.needs_cargo());
        assert_eq!(q.ready(Npc::Boatman), Some(Quest::Cargo));
        bag.grant(0, &[Stack::new(Item::Quest, 1)]).unwrap();
        let before = (q.clone(), p.clone(), bag.clone());
        assert!(
            q.deliver(Quest::Cargo, Npc::Boatman, &mut p, &mut bag)
                .is_err()
        );
        assert_eq!((q.clone(), p.clone(), bag.clone()), before);
        bag.spend(0, &[Stack::new(Item::Quest, 1)]).unwrap();
        q.deliver(Quest::Cargo, Npc::Boatman, &mut p, &mut bag)
            .unwrap();
        assert_eq!((bag.count(Item::Quest), bag.count(Item::Jinchuang)), (0, 3));
        assert_eq!(bag.slots.len(), CAPACITY);
        assert_eq!(q.ready(Npc::Boatman), None);
    }

    #[test]
    fn early_rescue_survives_respawn_and_branch_order_does_not_matter() {
        for west_first in [true, false] {
            let mut q = Quests::default();
            let mut p = Progress {
                level: 30,
                ..Progress::default()
            };
            let mut bag = Bag::default();
            q.refresh(1);
            assert!(q.rescue().is_err());
            q.kill(Region::Chama, Kind::Iron);
            q.rescue().unwrap();
            q.kill(Region::Chama, Kind::Iron);
            assert!(q.rescue().is_err());
            assert!(q.rescued());
            q.refresh(p.level);
            assert_eq!(q.ready(Npc::Inn), Some(Quest::Caravan));
            q.kill(Region::Gorge, Kind::Boss);
            for _ in 0..8 {
                q.kill(Region::Reed, Kind::Beast);
                q.kill(Region::Pine, Kind::Guard);
            }
            assert_eq!(q.ready(Npc::Ink), None);
            for _ in 0..8 {
                q.kill(Region::Pine, Kind::Beast);
            }
            let mut branches = [(Quest::Pine, Npc::Ink), (Quest::Reed, Npc::Boatman)];
            if !west_first {
                branches.reverse();
            }
            for (i, (quest, npc)) in branches.into_iter().enumerate() {
                assert!(!q.north_open());
                q.deliver(quest, npc, &mut p, &mut bag).unwrap();
                assert_eq!(q.pine_unlocked(), west_first || i == 1);
                assert_eq!(q.ferry_open(), !west_first || i == 1);
                q.validate().unwrap();
            }
            assert!(q.north_open());
            assert_eq!(q.ready(Npc::Keeper), None);
            q.kill(Region::Gorge, Kind::Boss);
            q.deliver(Quest::Gorge, Npc::Keeper, &mut p, &mut bag)
                .unwrap();
            q.validate().unwrap();
            assert_eq!(q.ready(Npc::Keeper), None);
        }
    }

    #[test]
    fn tracking_can_be_disabled_without_losing_kills_or_quest_access() {
        let mut q = Quests::default();
        q.refresh(1);
        for _ in 0..3 {
            q.cycle();
        }
        assert!(q.summary(1).is_empty());
        for _ in 0..10 {
            q.kill(Region::Chama, Kind::Wolf);
        }
        assert_eq!(q.ready(Npc::Inn), Some(Quest::Wolves));
        assert_eq!(q.destination(), None);
        q.cycle();
        assert_eq!(q.destination(), Some(Npc::Inn));
        assert_eq!(q.current(), Some(Quest::Wolves));
        assert_eq!(q.stage(Quest::Wolves, 1), Stage::Deliver);
        q.claimed.insert(Quest::Wolves);
        assert!(q.validate().is_err());
    }

    #[test]
    fn full_chapter_survives_disk_reloads_in_either_clue_order() {
        use crate::{
            save::Profile,
            storage::{FileStore, Store},
        };
        use std::fs;

        fn turn_in(p: &mut Profile, q: Quest, npc: Npc) {
            assert_eq!(p.quests.ready(npc), Some(q));
            p.quests
                .deliver(q, npc, &mut p.progress, &mut p.bag)
                .unwrap();
            assert!(p.quests.claimed.contains(&q));
        }

        for west_first in [true, false] {
            let folder = std::env::temp_dir().join(format!(
                "swordman-chapter-{}-{west_first}",
                std::process::id()
            ));
            fs::create_dir(&folder).unwrap();
            let mut revision = 0;
            let mut reload = |p: &mut Profile| {
                revision = FileStore::new(folder.clone())
                    .commit(p.id, revision, p)
                    .unwrap();
                let record = FileStore::new(folder.clone()).load(p.id).unwrap().unwrap();
                assert_eq!(record.revision, revision);
                assert_eq!(record.data, *p);
                *p = record.data;
                p.quests.validate().unwrap();
                p.progress.validate().unwrap();
                p.bag.validate().unwrap();
            };

            let mut p = Profile {
                name: "沈听澜".into(),
                ..Profile::default()
            };
            assert_eq!(p.quests.refresh(p.progress.level), Some(Quest::Wolves));
            for _ in 0..10 {
                p.quests.kill(Region::Chama, Kind::Wolf);
            }
            // Batch the intervening hunting XP. The reward itself crosses Lv.5.
            p.progress.gain(1_200);
            assert_eq!(p.quests.refresh(p.progress.level), None);
            turn_in(&mut p, Quest::Wolves, Npc::Inn);
            assert_eq!((p.progress.level, p.progress.xp), (5, 50));
            assert!(p.quests.needs_cargo());
            p.quests.kill(Region::Chama, Kind::Iron);
            p.progress.gain(95);
            p.quests.rescue().unwrap();
            turn_in(&mut p, Quest::Caravan, Npc::Inn);
            for _ in 0..3 {
                p.quests.kill(Region::Chama, Kind::Fox);
                p.progress.gain(10);
                let mut sign = Stack::new(Item::Quest, 1);
                p.quests
                    .collect(Item::Quest, p.bag.pickup(&mut sign, false));
            }
            reload(&mut p);
            assert_eq!(p.bag.count(Item::Quest), 3);
            turn_in(&mut p, Quest::Cargo, Npc::Boatman);
            assert_eq!(p.bag.count(Item::Quest), 0);
            assert_eq!((p.progress.level, p.progress.xp), (6, 175));

            p.progress.gain(13_000);
            assert_eq!((p.progress.level, p.progress.xp), (15, 125));
            assert_eq!(p.quests.refresh(p.progress.level), Some(Quest::Pine));
            let mut clues = [
                (Quest::Pine, Region::Pine, Kind::Beast, 18, Npc::Ink),
                (Quest::Reed, Region::Reed, Kind::Raider, 10, Npc::Boatman),
            ];
            if !west_first {
                clues.reverse();
            }
            for (i, (q, region, kind, xp, npc)) in clues.into_iter().enumerate() {
                for _ in 0..8 {
                    p.quests.kill(region, kind);
                    p.progress.gain(xp);
                }
                assert!(!p.quests.north_open());
                turn_in(&mut p, q, npc);
                reload(&mut p);
                assert_eq!(p.quests.pine_unlocked(), west_first || i == 1);
                assert_eq!(p.quests.ferry_open(), !west_first || i == 1);
                assert_eq!(p.quests.north_open(), i == 1);
            }
            assert_eq!((p.progress.level, p.progress.xp), (19, 1249));
            assert!(!p.quests.active.contains_key(&Quest::Gorge));
            // The gate is already open, but the commission unlocks only at
            // Lv.30 (74,300 cumulative XP on the calibrated curve).
            p.progress.gain(47_700);
            assert_eq!(p.progress.level, 29);
            assert_eq!(p.quests.refresh(29), None);
            p.progress.gain(1);
            assert_eq!(p.progress.level, 30);
            assert_eq!(p.quests.refresh(p.progress.level), Some(Quest::Gorge));
            p.progress.gain(1_799);
            p.quests.kill(Region::Gorge, Kind::Boss);
            p.progress.gain(450);
            turn_in(&mut p, Quest::Gorge, Npc::Keeper);
            reload(&mut p);
            assert_eq!((p.progress.level, p.progress.xp), (34, 949));
            assert_eq!(p.bag.gold, 1_720);
            let items = [
                Item::Quest,
                Item::Jinchuang,
                Item::SmallPill,
                Item::LargePill,
            ];
            assert_eq!(items.map(|item| p.bag.count(item)), [0, 18, 10, 5]);
            assert!(p.quests.north_open() && p.quests.active.is_empty());
            assert_eq!(p.quests.claimed, BTreeSet::from(Quest::ALL));
            let completed = p.clone();
            assert_eq!(p.quests.refresh(p.progress.level), None);
            p.quests.kill(Region::Gorge, Kind::Boss);
            for q in Quest::ALL {
                let npc = q.details().npc;
                assert_eq!(p.quests.ready(npc), None);
                assert!(
                    p.quests
                        .deliver(q, npc, &mut p.progress, &mut p.bag)
                        .is_err()
                );
            }
            assert_eq!(p, completed);
            fs::remove_dir_all(folder).unwrap();
        }
    }
}

#[test]
fn inspecting_a_locked_quest_does_not_replace_the_tracked_goal() {
    let mut q = Quests::default();
    q.refresh(1);
    assert_eq!(q.current(), Some(Quest::Wolves));
    assert_eq!(q.stage(Quest::Wolves, 1), Stage::Active(0));
    assert_eq!(q.stage(Quest::Caravan, 1), Stage::Training);
    assert_eq!(q.stage(Quest::Pine, 1), Stage::Locked);
    q.follow(Quest::Pine);
    assert_eq!(q.current(), Some(Quest::Wolves));
    q.follow(Quest::Caravan);
    assert_eq!(q.current(), Some(Quest::Caravan));
    q.follow(Quest::Caravan);
    assert_eq!(q.current(), None);
    for _ in 0..10 {
        q.kill(Region::Chama, Kind::Wolf);
    }
    assert_eq!(q.stage(Quest::Wolves, 1), Stage::Deliver);
    q.cycle();
    assert_eq!(q.current(), Some(Quest::Wolves));
}
