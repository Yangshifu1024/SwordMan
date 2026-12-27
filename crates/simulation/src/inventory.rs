//! Inventory operations for a single character. The caller owns the world drop
//! and persists the staged profile before publishing a trade or quest reward.
mod loot;
mod shop;
#[cfg(test)]
mod tests;

use crate::progression::Progress;
use bevy::prelude::Component;
pub use loot::EnemyRank;
use serde::{Deserialize, Serialize};
pub use shop::Product;
use std::collections::BTreeSet;

pub const CAPACITY: usize = 100;
pub const MEDICINE_TICKS: u16 = 3 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Category {
    Currency,
    Consumable,
    Material,
    Quest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Quality {
    Common,
    Rare,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Item {
    Gold,
    Cake,
    #[default]
    Jinchuang,
    SmallPill,
    LargePill,
    JadePill,
    RevivePill,
    Sand,
    Fang,
    Arrow,
    Buckle,
    Quest,
}

impl Item {
    pub const MEDICINES: [Item; 6] = [
        Self::Cake,
        Self::Jinchuang,
        Self::SmallPill,
        Self::LargePill,
        Self::JadePill,
        Self::RevivePill,
    ];
    pub const JUNK: [Item; 3] = [Self::Fang, Self::Arrow, Self::Buckle];

    pub fn name(self) -> &'static str {
        match self {
            Self::Gold => "金币",
            Self::Cake => "桂花米糕",
            Self::Jinchuang => "金疮药",
            Self::SmallPill => "小还丹",
            Self::LargePill => "大还丹",
            Self::JadePill => "玉露丸",
            Self::RevivePill => "九转还魂丹",
            Self::Sand => "淬锋砂",
            Self::Fang => "旧狼牙",
            Self::Arrow => "破箭簇",
            Self::Buckle => "旧铜扣",
            Self::Quest => "商队货签",
        }
    }

    pub fn category(self) -> Category {
        match self {
            Self::Gold => Category::Currency,
            Self::Sand | Self::Fang | Self::Arrow | Self::Buckle => Category::Material,
            Self::Quest => Category::Quest,
            _ => Category::Consumable,
        }
    }

    pub fn quality(self) -> Quality {
        match self {
            Self::Sand => Quality::Rare,
            _ => Quality::Common,
        }
    }

    pub fn limit(self) -> u32 {
        match self.category() {
            Category::Currency | Category::Quest => 0,
            Category::Consumable => 99,
            Category::Material => 999,
        }
    }

    /// Healing before clamping to missing life, including the 长生诀 multiplier.
    pub fn recovery(self, max_life: i32, healing: f32) -> i32 {
        let base = match self {
            Self::Cake => 20.,
            Self::Jinchuang => 50.,
            Self::SmallPill => 200.,
            Self::LargePill => 800.,
            Self::JadePill => 2500.,
            Self::RevivePill => max_life as f32 * 0.6,
            _ => return 0,
        };
        (base * healing).round() as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stack {
    pub item: Item,
    pub count: u32,
}

impl Stack {
    pub const fn new(item: Item, count: u32) -> Self {
        Self { item, count }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub blocked_categories: BTreeSet<Category>,
    pub blocked_qualities: BTreeSet<Quality>,
}

impl Filter {
    pub fn allows(&self, item: Item) -> bool {
        !self.blocked_categories.contains(&item.category())
            && !self.blocked_qualities.contains(&item.quality())
    }
}

// 只在读旧存档时移除已下架物品。未知物品仍由正常反序列化报错。
// 旧版单品筛选字段由 Filter 忽略，锁定与拾取规则彼此独立。
pub(crate) fn migrate_bag(profile: &mut serde_json::Value) {
    let Some(bag) = profile.get_mut("bag") else {
        return;
    };
    if let Some(slots) = bag.get_mut("slots").and_then(|v| v.as_array_mut()) {
        slots.retain(|slot| slot["item"] != "RareGear");
    }
    if let Some(locked) = bag.get_mut("locked").and_then(|v| v.as_array_mut()) {
        locked.retain(|item| item != "RareGear");
    }
    if let Some(categories) = bag
        .pointer_mut("/filter/blocked_categories")
        .and_then(|v| v.as_array_mut())
    {
        categories.retain(|category| category != "Equipment");
    }
}

#[derive(Component, Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bag {
    pub gold: u64,
    /// Occupied slots only. All category views share this capacity.
    pub slots: Vec<Stack>,
    pub filter: Filter,
    pub locked: BTreeSet<Item>,
    pub unlocked: BTreeSet<Product>,
    pub quick: Item,
    /// Zero disables automatic use, other values are life percentages.
    pub auto: u8,
    pub medicine_cd: u16,
    pub pity: u16,
    pub rng: u64,
}

impl Bag {
    pub fn space_warning(&self) -> Option<&'static str> {
        match CAPACITY.saturating_sub(self.slots.len()) {
            0 => Some("已满"),
            1..=10 => Some("将满"),
            _ => None,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.slots.len() > CAPACITY
            || self
                .slots
                .iter()
                .any(|s| s.count == 0 || s.count > s.item.limit())
        {
            return Err("行囊容量或堆叠数量无效".into());
        }
        if !Item::MEDICINES.contains(&self.quick)
            || !matches!(self.auto, 0 | 20 | 30 | 40 | 50)
            || self.medicine_cd > MEDICINE_TICKS
        {
            return Err("快捷药品或自动服药设置无效".into());
        }
        if self.pity > crate::balance::PITY_LIMIT
            || self.unlocked.iter().any(|product| !product.cosmetic())
        {
            return Err("掉落保底或装饰记录无效".into());
        }
        Ok(())
    }

    /// For stack quantities. Use gold for the full 64-bit currency balance.
    pub fn count(&self, item: Item) -> u32 {
        if item == Item::Gold {
            return u32::try_from(self.gold).unwrap_or(u32::MAX);
        }
        self.slots
            .iter()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    pub fn can_accept(&self, item: Item) -> bool {
        if item == Item::Gold {
            return self.gold < u64::MAX;
        }
        if item.category() == Category::Quest {
            return false;
        }
        self.slots.len() < CAPACITY
            || self
                .slots
                .iter()
                .any(|s| s.item == item && s.count < item.limit())
    }

    /// Returns the amount collected. The same world drop keeps its remainder.
    pub fn pickup(&mut self, drop: &mut Stack, manual: bool) -> u32 {
        if drop.count == 0
            || drop.item.category() == Category::Quest
            || !manual && !self.filter.allows(drop.item)
        {
            return 0;
        }
        if drop.item == Item::Gold {
            let added = u64::from(drop.count).min(u64::MAX - self.gold);
            self.gold += added;
            drop.count -= added as u32;
            return added as u32;
        }
        let original = drop.count;
        let limit = drop.item.limit();
        for slot in self.slots.iter_mut().filter(|s| s.item == drop.item) {
            let added = drop.count.min(limit - slot.count);
            slot.count += added;
            drop.count -= added;
            if drop.count == 0 {
                return original;
            }
        }
        while drop.count > 0 && self.slots.len() < CAPACITY {
            let added = drop.count.min(limit);
            self.slots.push(Stack::new(drop.item, added));
            drop.count -= added;
        }
        original - drop.count
    }

    pub fn sort(&mut self) {
        self.slots.sort_unstable_by_key(|s| s.item);
        let mut sorted: Vec<Stack> = Vec::with_capacity(self.slots.len());
        for mut slot in self.slots.drain(..) {
            if let Some(last) = sorted.last_mut()
                && last.item == slot.item
            {
                let moved = slot.count.min(last.item.limit() - last.count);
                last.count += moved;
                slot.count -= moved;
            }
            if slot.count > 0 {
                sorted.push(slot);
            }
        }
        self.slots = sorted;
    }

    fn remove(&mut self, item: Item, mut count: u32) {
        for slot in self.slots.iter_mut().rev().filter(|s| s.item == item) {
            let taken = slot.count.min(count);
            slot.count -= taken;
            count -= taken;
            if count == 0 {
                break;
            }
        }
        debug_assert_eq!(count, 0);
        self.slots.retain(|s| s.count > 0);
    }

    pub fn grant(&mut self, gold: u64, items: &[Stack]) -> Result<(), String> {
        let mut next = self.clone();
        next.gold = next.gold.checked_add(gold).ok_or("金币已达上限")?;
        for mut stack in items.iter().copied() {
            if stack.count == 0 || stack.item.limit() == 0 {
                return Err("物品清单无效".into());
            }
            next.pickup(&mut stack, true);
            if stack.count != 0 {
                return Err("行囊已满".into());
            }
        }
        *self = next;
        Ok(())
    }

    pub fn spend(&mut self, gold: u64, items: &[Stack]) -> Result<(), String> {
        let mut next = self.clone();
        next.gold = next.gold.checked_sub(gold).ok_or("金币不足")?;
        for &stack in items {
            if stack.count == 0 || stack.item.limit() == 0 {
                return Err("物品清单无效".into());
            }
            if next.count(stack.item) < stack.count {
                return Err(format!("{}不足", stack.item.name()));
            }
            next.remove(stack.item, stack.count);
        }
        *self = next;
        Ok(())
    }

    pub fn enhance(&mut self, progress: &mut Progress) -> Result<(), String> {
        let sand = self.count(Item::Sand);
        let mut remaining = sand;
        progress.enhance(&mut self.gold, &mut remaining)?;
        self.remove(Item::Sand, sand - remaining);
        Ok(())
    }

    /// Call once per unpaused fixed tick. Both input sources share one use.
    pub fn tick_medicine(&mut self, manual: bool, life: &mut i32, max: i32, healing: f32) -> i32 {
        self.medicine_cd = self.medicine_cd.saturating_sub(1);
        if self.medicine_cd > 0 || *life <= 0 || *life >= max {
            return 0;
        }
        if !manual && i64::from(*life) * 100 >= i64::from(max) * i64::from(self.auto) {
            return 0;
        }
        let amount = self.quick.recovery(max, healing).min(max - *life);
        if amount <= 0 || self.count(self.quick) == 0 {
            return 0;
        }
        self.remove(self.quick, 1);
        self.medicine_cd = MEDICINE_TICKS;
        *life += amount;
        amount
    }
}
