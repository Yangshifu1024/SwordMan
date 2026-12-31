//! City-specific quest state. Kill credit, collected quantities, permanent
//! story flags and one-time reward claims have separate lifetimes.
mod beiming;
mod chixia;
mod journal;
mod legacy;
mod qingmo;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestKind {
    Main,
    Folk,
    Martial,
    Bounty,
}

impl QuestKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => "主线卷宗",
            Self::Folk => "市井烟火",
            Self::Martial => "百工武道",
            Self::Bounty => "除害悬赏",
        }
    }

    pub const fn is_main(self) -> bool {
        matches!(self, Self::Main)
    }
}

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
    MorningBell,
    Outpost,
    PlankBell,
    FakeSeal,
    SunkenBell,
    StoneStele,
    HerbAid,
    FordLedger,
    HomeBoat,
    OldKiln,
    FourGates,
    FirstForge,
    MistTrial,
    Breakthrough,
    ChainWolf,
    KilnBoar,
    RiverCroc,
    BrokenStele,
    Letter,
    Cart,
    WaterMap,
    Oasis,
    Sluice,
    Sun,
    DryCanal,
    CanyonLedger,
    DuneSluice,
    StoneDial,
    GateKey,
    PoplarRope,
    NightMarket,
    OasisSeeds,
    CamelBells,
    WindShelter,
    WaterAtlas,
    RedForge,
    SandTrial,
    SandMastery,
    RedRaiders,
    CanyonBlade,
    DuneScorpion,
    BronzeLion,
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
    #[cfg(any(test, headless))]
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
            City::Qingmo => qingmo::QUESTS,
            City::Chixia => chixia::QUESTS,
            City::Beiming => beiming::QUESTS,
            City::Tianque => tianque::QUESTS,
        })
    }
    pub const fn kind(self) -> QuestKind {
        match self.city() {
            City::Qingmo => qingmo::kind(self),
            City::Chixia => chixia::kind(self),
            _ => QuestKind::Main,
        }
    }
    pub const fn city(self) -> City {
        match self {
            Self::Wolves
            | Self::Caravan
            | Self::Cargo
            | Self::Pine
            | Self::Reed
            | Self::Gorge
            | Self::MorningBell
            | Self::Outpost
            | Self::PlankBell
            | Self::FakeSeal
            | Self::SunkenBell
            | Self::StoneStele
            | Self::HerbAid
            | Self::FordLedger
            | Self::HomeBoat
            | Self::OldKiln
            | Self::FourGates
            | Self::FirstForge
            | Self::MistTrial
            | Self::Breakthrough
            | Self::ChainWolf
            | Self::KilnBoar
            | Self::RiverCroc
            | Self::BrokenStele => City::Qingmo,
            Self::Letter
            | Self::Cart
            | Self::WaterMap
            | Self::Oasis
            | Self::Sluice
            | Self::Sun
            | Self::DryCanal
            | Self::CanyonLedger
            | Self::DuneSluice
            | Self::StoneDial
            | Self::GateKey
            | Self::PoplarRope
            | Self::NightMarket
            | Self::OasisSeeds
            | Self::CamelBells
            | Self::WindShelter
            | Self::WaterAtlas
            | Self::RedForge
            | Self::SandTrial
            | Self::SandMastery
            | Self::RedRaiders
            | Self::CanyonBlade
            | Self::DuneScorpion
            | Self::BronzeLion => City::Chixia,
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
            Outpost | HerbAid | FordLedger | ChainWolf => &[Wolves],
            PlankBell | OldKiln | KilnBoar => &[Pine],
            FakeSeal => &[PlankBell],
            SunkenBell | RiverCroc => &[Reed],
            Breakthrough => &[MistTrial],
            Gorge | StoneStele | FourGates | BrokenStele => &[Pine, Reed],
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
            Cart | DryCanal | PoplarRope | NightMarket | RedForge | SandTrial => &[Letter],
            WaterMap | RedRaiders | CanyonBlade => &[Cart],
            CanyonLedger | Oasis => &[WaterMap],
            DuneSluice | Sluice | OasisSeeds | CamelBells | WindShelter | DuneScorpion => &[Oasis],
            SandMastery => &[SandTrial],
            StoneDial | GateKey | Sun | WaterAtlas | BronzeLion => &[Sluice],
            _ => &[],
        }
    }
    pub fn details(self) -> Details {
        match self.city() {
            City::Qingmo => qingmo::details(self),
            City::Chixia => chixia::details(self),
            City::Beiming => beiming::details(self),
            City::Tianque => tianque::details(self),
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

fn is_zero(v: &u32) -> bool {
    *v == 0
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
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    gorge_defeated: bool,
    #[serde(skip_serializing_if = "is_zero")]
    qingmo_mask: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    forged_five: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    court_cleared: bool,
    #[serde(skip_serializing_if = "is_zero")]
    chixia_mask: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    forged_twenty_five: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    chixia_court_cleared: bool,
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
    #[cfg(headless)]
    pub(crate) fn reset_active(&mut self) {
        self.active.clear();
        self.inspected.clear();
        self.tracking = Tracking::default();
    }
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
            || !self.qingmo_valid()
            || !self.chixia_valid()
            || self.archive.iter().any(|(&q, &n)| {
                !matches!(q.city(), City::Qingmo | City::Chixia | City::Tianque)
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
            || (self.gorge_defeated && !self.north_open())
            || (self.gorge_defeated && self.active.get(&Quest::Gorge) == Some(&0))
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
            Quest::Pine | Quest::Reed | Quest::HomeBoat => self.rescued,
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
                    Quest::Gorge => self.gorge_defeated,
                    Quest::FirstForge => self.forged_five,
                    Quest::MistTrial => self.court_cleared,
                    Quest::RedForge => self.forged_twenty_five,
                    Quest::SandTrial => self.chixia_court_cleared,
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
        if kind != Kind::Guard
            && matches!(
                kind.rank(),
                crate::inventory::EnemyRank::Elite
                    | crate::inventory::EnemyRank::Leader
                    | crate::inventory::EnemyRank::Boss
            )
        {
            self.add(Quest::Breakthrough, 1);
            if matches!(region, Region::Canyon | Region::Dunes | Region::Sun) {
                self.add(Quest::SandMastery, 1);
            }
        }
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
            (Region::Chama, Kind::Bandit | Kind::Archer) => self.add(Quest::Outpost, 1),
            (Region::Chama, Kind::WolfKing) => self.add(Quest::HerbAid, 1),
            (Region::Chama, Kind::Chief) => self.add(Quest::FordLedger, 1),
            (Region::Chama, Kind::MoonWolf) => self.add(Quest::ChainWolf, 1),
            (Region::Chama, Kind::Iron) => self.iron_down = true,
            (Region::Pine, k) => {
                self.add(Quest::Pine, 1);
                if matches!(k, Kind::Charcoal | Kind::Tusk) {
                    self.add(Quest::PlankBell, 1);
                }
                if k == Kind::Tusk {
                    self.add(Quest::OldKiln, 1);
                }
                if k == Kind::AxeChief {
                    self.add(Quest::FakeSeal, 1);
                }
                if k == Kind::RockBoar {
                    self.add(Quest::KilnBoar, 1);
                }
            }
            (Region::Reed, k) => {
                self.add(Quest::Reed, 1);
                if matches!(k, Kind::Hook | Kind::HookArmor | Kind::ReefDeputy) {
                    self.add(Quest::HomeBoat, 1);
                }
                if k == Kind::Claw {
                    self.add(Quest::SunkenBell, 1);
                }
                if k == Kind::FloodDragon {
                    self.add(Quest::RiverCroc, 1);
                }
            }
            (Region::Gorge, Kind::Warden) => self.add(Quest::StoneStele, 1),
            (Region::Gorge, Kind::InkApe) => self.add(Quest::BrokenStele, 1),
            (Region::Gorge, Kind::Boss) => {
                if self.north_open() {
                    self.gorge_defeated = true;
                }
                self.add(Quest::Gorge, 1);
            }
            (Region::Canyon, k) => match k {
                Kind::CliffBlade => {
                    self.add(Quest::Cart, 1);
                    self.add(Quest::NightMarket, 1);
                }
                Kind::CliffDart => self.add(Quest::WaterMap, 1),
                Kind::CliffChief | Kind::CliffDeputy => self.add(Quest::CanyonLedger, 1),
                Kind::RedArmor => self.add(Quest::RedRaiders, 1),
                Kind::RedBlade => self.add(Quest::CanyonBlade, 1),
                _ => {}
            },
            (Region::Dunes, k) => match k {
                Kind::Blowgun => {
                    self.add(Quest::Oasis, 1);
                    self.add(Quest::CamelBells, 1);
                }
                Kind::SandRam => {
                    self.add(Quest::OasisSeeds, 1);
                    self.add(Quest::WindShelter, 1);
                }
                Kind::DuneChief | Kind::DuneDeputy => self.add(Quest::DuneSluice, 1),
                Kind::SandScorpion => self.add(Quest::DuneScorpion, 1),
                _ => {}
            },
            (Region::Sun, k) => match k {
                Kind::BronzeGuard => self.add(Quest::Sluice, 1),
                Kind::SunMirror => self.add(Quest::StoneDial, 1),
                Kind::SealKeeper | Kind::SealDeputy => self.add(Quest::GateKey, 1),
                Kind::SunLion => self.add(Quest::BronzeLion, 1),
                Kind::SunLord => {
                    self.sun_defeated = true;
                    self.add(Quest::Sun, 1);
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// 任务物品直接计入委托进度，只返回本次实际收下的数量。
    pub fn collect(&mut self, item: Item, amount: u32) -> u32 {
        if item != Item::Quest {
            return 0;
        }
        let accepted = amount.min(self.cargo_remaining());
        self.add(Quest::Cargo, accepted);
        accepted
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
        // 收集数量已由 complete 校验。奖励入包成功后才移除进度。
        bag.grant(d.gold, &[d.goods])?;
        progress.gain(d.xp);
        self.active.remove(&q);
        self.inspected.remove(&q);
        self.qingmo_mask &= !qingmo::spot_mask(q);
        self.chixia_mask &= !chixia::spot_mask(q);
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
    pub fn current_at(&self, city: City) -> Option<Quest> {
        if self.tracking.muted(city) {
            return None;
        }
        self.tracking
            .selected(city)
            .filter(|&q| self.available(q) && !self.claimed.contains(&q))
            .or_else(|| self.pending(city).find(|&q| self.complete(q)))
            .or_else(|| {
                self.pending(city)
                    .find(|&q| self.active.contains_key(&q) && q.kind().is_main())
            })
            .or_else(|| self.pending(city).find(|&q| self.active.contains_key(&q)))
            .or_else(|| self.pending(city).find(|&q| q.kind().is_main()))
            .or_else(|| self.pending(city).next())
    }

    pub fn cycle_at(&mut self, city: City) {
        let next = if let Some(current) = self.current_at(city) {
            self.pending(city).skip_while(|&q| q != current).nth(1)
        } else {
            self.pending(city).next()
        };
        self.tracking.set(city, next);
    }
    pub fn destination_at(&self, city: City) -> Option<Npc> {
        self.current_at(city)
            .filter(|&q| self.complete(q))
            .map(|q| q.details().npc)
    }

    pub fn status(&self, q: Quest, level: u16) -> String {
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
        self.qingmo_status(q, level)
    }

    pub fn unlocked_chapters(&self, current: City, level: u16) -> Vec<City> {
        City::ALL
            .into_iter()
            .filter(|&c| {
                c == current
                    || level >= c.coach_level()
                    || Quest::at(c)
                        .into_iter()
                        .any(|q| self.active.contains_key(&q) || self.claimed.contains(&q))
            })
            .collect()
    }

    pub fn unfinished_elsewhere(&self, current: City) -> Option<(City, usize)> {
        City::ALL.into_iter().find_map(|c| {
            if c == current {
                return None;
            }
            let started = c.coach_level() < current.coach_level()
                || Quest::at(c)
                    .into_iter()
                    .any(|q| self.active.contains_key(&q) || self.claimed.contains(&q));
            if !started {
                return None;
            }
            let rem = Quest::at(c)
                .into_iter()
                .filter(|q| !self.claimed.contains(q))
                .count();
            (rem > 0).then_some((c, rem))
        })
    }

    pub fn tracker_at(&self, city: City, level: u16) -> Option<(&'static str, String)> {
        match self.current_at(city) {
            Some(q) => Some((q.name(), self.status(q, level))),
            None if self.tracking.muted(city) => None,
            None if city == City::Tianque => {
                Some(("第四章委托已全部完成", "天阙城 · 守关人复名".into()))
            }
            None if city == City::Beiming => Some((
                "第三章委托已全部完成",
                if self.claimed.contains(&Quest::Receipt) {
                    "北溟关 · 军驿复通".into()
                } else if level < 150 {
                    format!(
                        "玄冰地宫练至 Lv.150（差 {} 级） · 归雁驿找陆遥乘车赴天阙城",
                        150 - level
                    )
                } else {
                    "归雁驿 · 找陆遥乘驿车前往天阙城".into()
                },
            )),
            None if city == City::Chixia => Some((
                "第二章委托已全部完成",
                if self.claimed.contains(&Quest::EmptyBags) {
                    "赤霞城 · 水渠复流".into()
                } else if level < 100 {
                    format!(
                        "赤霞驿 · 向沈驿打听北行空袋（Lv.100 乘车赴北溟关，差 {} 级）",
                        100 - level
                    )
                } else {
                    "赤霞驿 · 向沈驿打听北行空袋并乘车赴北溟关".into()
                },
            )),
            None => Some((
                "第一章委托已全部完成",
                if self.claimed.contains(&Quest::Letter) {
                    "青墨镇 · 商船复航".into()
                } else if level < 50 {
                    format!(
                        "沉砚峡练至 Lv.50（差 {} 级） · 砚心坪找许知白乘车赴赤霞城",
                        50 - level
                    )
                } else {
                    "砚心坪 · 找许知白乘驿车前往赤霞城".into()
                },
            )),
        }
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
mod tests;
