//! City-specific quest state. Kill credit, collected quantities, permanent
//! story flags and one-time reward claims have separate lifetimes.
mod beiming;
mod chixia;
mod journal;
mod legacy;
mod story;
mod tianque;
use crate::{
    inventory::{Bag, Item, Stack},
    progression::Progress,
    scene::{City, Region},
    wild::Kind,
};
use bevy::prelude::Component;
use journal::Tracking;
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
        if city == City::Tianque {
            return tianque::identity(self);
        }
        if city == City::Beiming {
            return beiming::identity(self);
        }
        if city == City::Qingmo {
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
            + match city {
                City::Qingmo => 0,
                City::Chixia => 50,
                City::Beiming => 100,
                City::Tianque => 150,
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
    Letter,
    Cart,
    WaterMap,
    Oasis,
    Sluice,
    Sun,
    EmptyBags,
    SnowTracks,
    MirrorSeal,
    SwordLedger,
    Beacons,
    FalseOrder,
    BronzeBells,
    NorthernFire,
    Receipt,
    LastLetter,
    StarDial,
    LostNames,
    Ledgers,
    RedSeal,
    Covenant,
    SkyGate,
}

/// A chapter can present any number of tasks, with stable IDs independent
/// of where they appear in the journal.
#[derive(Clone, Copy)]
pub struct Chapter(&'static [Quest]);

impl std::ops::Deref for Chapter {
    type Target = [Quest];

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

impl IntoIterator for Chapter {
    type Item = Quest;
    type IntoIter = std::iter::Copied<std::slice::Iter<'static, Quest>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter().copied()
    }
}

pub(crate) struct Details {
    pub name: &'static str,
    pub level: u16,
    pub task: &'static str,
    /// Total of repeatable credits and ordered, one-time observations.
    pub target: u16,
    inspections: u16,
    pub npc: Npc,
    pub xp: u64,
    pub gold: u64,
    pub goods: Stack,
}

impl Details {
    fn quantity(&self) -> u16 {
        self.target - self.inspections
    }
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
    pub const fn at(city: City) -> Chapter {
        Chapter(match city {
            City::Qingmo => &Self::ALL,
            City::Beiming => beiming::QUESTS,
            City::Tianque => tianque::QUESTS,
            City::Chixia => &[
                Self::Letter,
                Self::Cart,
                Self::WaterMap,
                Self::Oasis,
                Self::Sluice,
                Self::Sun,
            ],
        })
    }
    pub const fn city(self) -> City {
        match self {
            Self::Wolves | Self::Caravan | Self::Cargo | Self::Pine | Self::Reed | Self::Gorge => {
                City::Qingmo
            }
            Self::Letter | Self::Cart | Self::WaterMap | Self::Oasis | Self::Sluice | Self::Sun => {
                City::Chixia
            }
            Self::EmptyBags
            | Self::SnowTracks
            | Self::MirrorSeal
            | Self::SwordLedger
            | Self::Beacons
            | Self::FalseOrder
            | Self::BronzeBells
            | Self::NorthernFire => City::Beiming,
            Self::Receipt
            | Self::LastLetter
            | Self::StarDial
            | Self::LostNames
            | Self::Ledgers
            | Self::RedSeal
            | Self::Covenant
            | Self::SkyGate => City::Tianque,
        }
    }
    fn prerequisites(self) -> &'static [Quest] {
        use Quest::*;
        match self {
            Gorge => &[Pine, Reed],
            SnowTracks | MirrorSeal => &[EmptyBags],
            SwordLedger => &[SnowTracks, MirrorSeal],
            Beacons => &[SwordLedger],
            FalseOrder => &[Beacons],
            BronzeBells => &[FalseOrder],
            NorthernFire => &[BronzeBells],
            LastLetter | StarDial => &[Receipt],
            LostNames => &[LastLetter, StarDial],
            Ledgers => &[LostNames],
            RedSeal => &[Ledgers],
            Covenant => &[RedSeal],
            SkyGate => &[Covenant],
            Cart => &[Letter],
            WaterMap => &[Cart],
            Oasis => &[WaterMap],
            Sluice => &[Oasis],
            Sun => &[Sluice],
            _ => &[],
        }
    }
    pub fn details(self) -> Details {
        let (name, level, task, target, npc, xp, gold, item, count) = match self {
            Self::EmptyBags
            | Self::SnowTracks
            | Self::MirrorSeal
            | Self::SwordLedger
            | Self::Beacons
            | Self::FalseOrder
            | Self::BronzeBells
            | Self::NorthernFire => return beiming::details(self),
            Self::Receipt
            | Self::LastLetter
            | Self::StarDial
            | Self::LostNames
            | Self::Ledgers
            | Self::RedSeal
            | Self::Covenant
            | Self::SkyGate => return tianque::details(self),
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
            Self::Letter => (
                "复航来信",
                50,
                "赤霞驿 · 交付来信",
                1,
                Npc::Clerk,
                4000,
                260,
                Item::LargePill,
                3,
            ),
            Self::Cart => (
                "断辕失货",
                51,
                "赤岩峡道 · 赤岩双刃客",
                12,
                Npc::Trader,
                12_000,
                480,
                Item::LargePill,
                5,
            ),
            Self::WaterMap => (
                "半卷水图",
                60,
                "赤岩峡道 · 崖哨掷矛手",
                5,
                Npc::Ink,
                18_000,
                620,
                Item::LargePill,
                6,
            ),
            Self::Oasis => (
                "绿洲盐痕",
                65,
                "流沙古道 · 绿洲吹箭客",
                12,
                Npc::Boatman,
                22_000,
                780,
                Item::LargePill,
                8,
            ),
            Self::Sluice => (
                "铜枢重启",
                80,
                "日轮遗址 · 铜枢卫",
                12,
                Npc::Ink,
                30_000,
                1050,
                Item::JadePill,
                5,
            ),
            Self::Sun => (
                "日轮开闸",
                95,
                "日轮遗址 · 日轮闸主",
                1,
                Npc::Keeper,
                42_000,
                1600,
                Item::JadePill,
                8,
            ),
        };
        Details {
            name,
            level,
            task,
            target,
            inspections: 0,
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
    /// One-based index of the last verified, consecutive observation.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    inspected: BTreeMap<Quest, u16>,
    claimed: BTreeSet<Quest>,
    #[serde(flatten)]
    tracking: Tracking,
    iron_down: bool,
    rescued: bool,
    sun_defeated: bool,
    /// Only verified observations and the final victory can predate a contract.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    archive: BTreeMap<Quest, u16>,
    arbiter_defeated: bool,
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
    /// Only the two northern gate clues and their rescue prerequisite.
    /// No quest rewards or later chapter progress are granted.
    pub(crate) fn tour() -> Self {
        Self {
            iron_down: true,
            rescued: true,
            claimed: Quest::Gorge.prerequisites().iter().copied().collect(),
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.rescued && !self.iron_down
            || self.archive.iter().any(|(&q, &n)| {
                q.city() != City::Tianque
                    || q == Quest::RedSeal
                    || n == 0
                    || n > q.details().inspections
                    || self.active.contains_key(&q)
                    || self.claimed.contains(&q)
            })
            || (self.claimed.contains(&Quest::SkyGate) && !self.arbiter_defeated)
            || self
                .active
                .get(&Quest::SkyGate)
                .is_some_and(|&n| n != u16::from(self.arbiter_defeated))
            || !self.tracking.valid()
            || self.active.get(&Quest::Letter).is_some_and(|&n| n != 1)
            || self.claimed.contains(&Quest::Sun) && !self.sun_defeated
            || self
                .active
                .get(&Quest::Sun)
                .is_some_and(|&n| n != u16::from(self.sun_defeated))
            || self
                .active
                .iter()
                .any(|(&q, &n)| n > q.details().quantity() || self.claimed.contains(&q))
            || self.inspected.iter().any(|(&q, &step)| {
                !self.active.contains_key(&q)
                    || step == 0
                    || step > q.details().inspections
                    || (matches!(q, Quest::FalseOrder | Quest::RedSeal)
                        && self.active.get(&q) != Some(&1))
            })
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
            _ => self.missing(q).is_none(),
        }
    }
    fn missing(&self, q: Quest) -> Option<Quest> {
        q.prerequisites()
            .iter()
            .copied()
            .find(|p| !self.claimed.contains(p))
    }

    pub fn pine_unlocked(&self) -> bool {
        self.claimed.contains(&Quest::Pine)
    }
    pub fn ferry_open(&self) -> bool {
        self.claimed.contains(&Quest::Reed)
    }
    pub fn north_open(&self) -> bool {
        self.available(Quest::Gorge)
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
        self.refresh_at(City::Qingmo, level)
    }

    pub fn refresh_at(&mut self, city: City, level: u16) -> Option<Quest> {
        let mut first = None;
        for q in Quest::at(city) {
            if level >= q.details().level
                && self.available(q)
                && !self.claimed.contains(&q)
                && !self.active.contains_key(&q)
            {
                // The letter travels with the player. Neither it nor the
                // water-map clues are first-chapter cargo inventory items.
                let met = match q {
                    Quest::Letter => true,
                    Quest::Caravan => self.rescued,
                    Quest::Sun => self.sun_defeated,
                    Quest::SkyGate => self.arbiter_defeated,
                    _ => false,
                };
                self.active.insert(q, u16::from(met));
                if let Some(step) = self.archive.remove(&q) {
                    self.inspected.insert(q, step);
                }
                first.get_or_insert(q);
            }
        }
        first
    }

    fn add(&mut self, q: Quest, amount: u32) {
        self.credit(q, amount, None);
    }

    /// Only accepted quests can receive credits. Quantities never substitute
    /// for a missing inspection. A repeated or skipped checkpoint is inert.
    fn credit(&mut self, q: Quest, amount: u32, step: Option<u16>) {
        let Some(count) = self.active.get_mut(&q) else {
            return;
        };
        let d = q.details();
        if let Some(index) = step {
            let previous = self.inspected.get(&q).copied().unwrap_or(0);
            if index <= d.inspections && previous.checked_add(1) == Some(index) {
                self.inspected.insert(q, index);
            }
        } else {
            *count = count
                .saturating_add(amount.min(u16::MAX as u32) as u16)
                .min(d.quantity());
        }
    }

    fn credited(&self, q: Quest) -> u16 {
        self.active
            .get(&q)
            .copied()
            .unwrap_or_default()
            .saturating_add(self.inspected.get(&q).copied().unwrap_or_default())
    }

    pub fn kill(&mut self, region: Region, kind: Kind) {
        match (region, kind) {
            (_, Kind::Guard) => {}
            (Region::Frost, Kind::Lumberjack) => self.add(Quest::SnowTracks, 1),
            (Region::Lake, Kind::Netter) => self.add(Quest::MirrorSeal, 1),
            (Region::Mine, Kind::ChainChief) => self.add(Quest::SwordLedger, 1),
            (Region::Ridge, Kind::BannerChief) => self.add(Quest::FalseOrder, 1),
            (Region::Palace, Kind::BronzeGiant) => self.add(Quest::BronzeBells, 1),
            (Region::Palace, Kind::Puppeteer) => self.add(Quest::NorthernFire, 1),
            (Region::Skyway, Kind::CliffSaber) => self.add(Quest::LastLetter, 1),
            (Region::Stars, Kind::StarSand) => self.add(Quest::StarDial, 1),
            (Region::Tombs, Kind::TabletSlave) => self.add(Quest::LostNames, 1),
            (Region::Citadel, Kind::Judge) => self.add(Quest::RedSeal, 1),
            (Region::Empyrean, Kind::MirrorBearer) => self.add(Quest::Covenant, 1),
            (Region::Empyrean, Kind::Arbiter) => {
                self.arbiter_defeated = true;
                self.add(Quest::SkyGate, 1);
            }
            (Region::Chama, Kind::Wolf) => self.add(Quest::Wolves, 1),
            (Region::Chama, Kind::Iron) => self.iron_down = true,
            (Region::Pine, _) => self.add(Quest::Pine, 1),
            (Region::Reed, _) => self.add(Quest::Reed, 1),
            (Region::Gorge, Kind::Boss) => self.add(Quest::Gorge, 1),
            (Region::Canyon, Kind::CliffBlade) => self.add(Quest::Cart, 1),
            (Region::Canyon, Kind::CliffDart) => self.add(Quest::WaterMap, 1),
            (Region::Dunes, Kind::Blowgun) => self.add(Quest::Oasis, 1),
            (Region::Sun, Kind::BronzeGuard) => self.add(Quest::Sluice, 1),
            (Region::Sun, Kind::SunLord) => {
                self.sun_defeated = true;
                self.add(Quest::Sun, 1);
            }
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
        self.active.contains_key(&q) && self.credited(q) == q.details().target
    }

    pub(crate) fn deliveries_at(&self, city: City, npc: Npc) -> impl Iterator<Item = Quest> + '_ {
        Quest::at(city)
            .into_iter()
            .filter(move |&q| self.complete(q) && q.details().npc == npc)
    }

    pub fn ready(&self, npc: Npc) -> Option<Quest> {
        self.ready_at(City::Qingmo, npc)
    }
    pub fn ready_at(&self, city: City, npc: Npc) -> Option<Quest> {
        self.deliveries_at(city, npc).next()
    }

    #[cfg(test)]
    pub fn deliver(
        &mut self,
        q: Quest,
        npc: Npc,
        progress: &mut Progress,
        bag: &mut Bag,
    ) -> Result<(), String> {
        self.deliver_at(City::Qingmo, q, npc, progress, bag)
    }
    pub fn deliver_at(
        &mut self,
        city: City,
        q: Quest,
        npc: Npc,
        progress: &mut Progress,
        bag: &mut Bag,
    ) -> Result<(), String> {
        let d = q.details();
        if q.city() != city {
            return Err(format!("请前往{}交付这份委托", q.city().name()));
        }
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
        self.inspected.remove(&q);
        self.claimed.insert(q);
        if self.tracking.selected(city) == Some(q) {
            self.tracking.reset(city);
        }
        self.refresh_at(city, progress.level);
        Ok(())
    }

    fn pending(&self, city: City) -> impl Iterator<Item = Quest> + '_ {
        Quest::at(city)
            .into_iter()
            .filter(|&q| self.available(q) && !self.claimed.contains(&q))
    }
    #[cfg(test)]
    pub fn current(&self) -> Option<Quest> {
        self.current_at(City::Qingmo)
    }
    pub fn current_at(&self, city: City) -> Option<Quest> {
        if self.tracking.muted(city) {
            return None;
        }
        self.tracking
            .selected(city)
            .filter(|&q| self.available(q) && !self.claimed.contains(&q))
            .or_else(|| self.pending(city).find(|&q| self.active.contains_key(&q)))
            .or_else(|| self.pending(city).next())
    }

    #[cfg(test)]
    pub fn cycle(&mut self) {
        self.cycle_at(City::Qingmo)
    }
    pub fn cycle_at(&mut self, city: City) {
        let next = if let Some(current) = self.current_at(city) {
            self.pending(city).skip_while(|&q| q != current).nth(1)
        } else {
            self.pending(city).next()
        };
        self.tracking.set(city, next);
    }
    #[cfg(test)]
    pub fn destination(&self) -> Option<Npc> {
        self.destination_at(City::Qingmo)
    }
    pub fn destination_at(&self, city: City) -> Option<Npc> {
        self.current_at(city)
            .filter(|&q| self.complete(q))
            .map(|q| q.details().npc)
    }

    pub fn status(&self, q: Quest, level: u16) -> String {
        let d = q.details();
        if self.claimed.contains(&q) {
            return "已完成".into();
        }
        if q.city() == City::Tianque {
            return self.sky_status(q, level);
        }
        if q.city() == City::Beiming {
            return self.beiming_status(q, level);
        }
        if q.city() == City::Chixia {
            return self.chixia_status(q, level);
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

    #[cfg(test)]
    pub fn tracker(&self, level: u16) -> Option<(&'static str, String)> {
        self.tracker_at(City::Qingmo, level)
    }
    pub fn tracker_at(&self, city: City, level: u16) -> Option<(&'static str, String)> {
        match self.current_at(city) {
            Some(q) => Some((q.name(), self.status(q, level))),
            None if self.tracking.muted(city) => None,
            None if city == City::Tianque => {
                Some(("第四章委托已全部完成", "天阙城 · 守关人复名".into()))
            }
            None if city == City::Beiming => {
                Some(("第三章委托已全部完成", "北溟关 · 军驿复通".into()))
            }
            None if city == City::Chixia => Some((
                "第二章委托已全部完成",
                if self.claimed.contains(&Quest::EmptyBags) {
                    "赤霞城 · 水渠复流"
                } else {
                    "赤霞驿 · 向沈驿打听北行空袋"
                }
                .into(),
            )),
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
            Stage::Active(self.credited(q))
        }
    }

    pub fn follow(&mut self, q: Quest) {
        let city = q.city();
        if self.pending(city).any(|p| p == q) {
            let muted = self.current_at(city) == Some(q);
            self.tracking.set(city, (!muted).then_some(q));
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
