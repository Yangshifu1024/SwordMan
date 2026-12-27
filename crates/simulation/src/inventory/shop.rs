//! Merchant products and bundles. The interaction system checks the merchant,
//! distance and active quote before applying one of these inventory changes.
use super::{Bag, CAPACITY, Item, Stack};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Product {
    Cake,
    Jinchuang,
    SmallPill,
    LargePill,
    TravelPack,
    JourneyPack,
    Tassel,
    FishSeal,
    PineSeal,
    JadePill,
    RevivePill,
}

impl Product {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cake => Item::Cake.name(),
            Self::Jinchuang => Item::Jinchuang.name(),
            Self::SmallPill => Item::SmallPill.name(),
            Self::LargePill => Item::LargePill.name(),
            Self::JadePill => Item::JadePill.name(),
            Self::RevivePill => Item::RevivePill.name(),
            Self::TravelPack => "行脚药包",
            Self::JourneyPack => "远行药包",
            Self::Tassel => "靛青兵穗",
            Self::FishSeal => "双鱼印",
            Self::PineSeal => "松烟山水印",
        }
    }

    pub fn contents(self) -> &'static [(Item, u32)] {
        match self {
            Self::Cake => &[(Item::Cake, 1)],
            Self::Jinchuang => &[(Item::Jinchuang, 1)],
            Self::SmallPill => &[(Item::SmallPill, 1)],
            Self::LargePill => &[(Item::LargePill, 1)],
            Self::JadePill => &[(Item::JadePill, 1)],
            Self::RevivePill => &[(Item::RevivePill, 1)],
            Self::TravelPack => &[(Item::Jinchuang, 10)],
            Self::JourneyPack => &[(Item::Jinchuang, 10), (Item::SmallPill, 5)],
            Self::Tassel | Self::FishSeal | Self::PineSeal => &[],
        }
    }

    pub fn cosmetic(self) -> bool {
        self.contents().is_empty()
    }
}

impl Item {
    pub fn sell_price(self) -> Option<u64> {
        match self {
            Self::Fang => Some(2),
            Self::Arrow => Some(3),
            Self::Buckle => Some(5),
            Self::Sand => Some(10),
            Self::Cake => Some(Product::Cake.price() / 2),
            Self::Jinchuang => Some(Product::Jinchuang.price() / 2),
            Self::SmallPill => Some(Product::SmallPill.price() / 2),
            Self::LargePill => Some(Product::LargePill.price() / 2),
            Self::JadePill => Some(Product::JadePill.price() / 2),
            Self::RevivePill => Some(Product::RevivePill.price() / 2),
            Self::Gold | Self::Quest => None,
        }
    }
}

impl Bag {
    /// Number of additional slots this whole order needs after filling stacks.
    pub fn needed_slots(&self, product: Product, qty: u32) -> u64 {
        product
            .contents()
            .iter()
            .map(|&(item, n)| {
                let free: u64 = self
                    .slots
                    .iter()
                    .filter(|s| s.item == item)
                    .map(|s| u64::from(item.limit() - s.count))
                    .sum();
                (u64::from(qty) * u64::from(n))
                    .saturating_sub(free)
                    .div_ceil(u64::from(item.limit()))
            })
            .sum()
    }

    pub fn max_buy(&self, product: Product, pine_unlocked: bool) -> u32 {
        if self.gold < product.price()
            || self.unlocked.contains(&product)
            || product == Product::PineSeal && !pine_unlocked
        {
            return 0;
        }
        if product.cosmetic() {
            return 1;
        }
        let available = (CAPACITY - self.slots.len()) as u64;
        let mut lower = 0;
        let mut upper = (self.gold / product.price()).min(u64::from(u32::MAX)) as u32;
        // Bundle components compete for the same free slots.
        while lower < upper {
            let mid = lower + (upper - lower).div_ceil(2);
            if self.needed_slots(product, mid) <= available {
                lower = mid;
            } else {
                upper = mid - 1;
            }
        }
        lower
    }

    pub fn buy(&mut self, product: Product, qty: u32, pine_unlocked: bool) -> Result<(), String> {
        if qty == 0 || product.cosmetic() && qty != 1 {
            return Err("购买数量无效".into());
        }
        if product == Product::PineSeal && !pine_unlocked {
            return Err("松烟尚未恢复供应".into());
        }
        if self.unlocked.contains(&product) {
            return Err("已拥有这款装饰".into());
        }
        let cost = product.price() * u64::from(qty);
        if self.gold < cost {
            return Err("金币不足".into());
        }
        if product.cosmetic() {
            self.unlocked.insert(product);
        } else {
            if self.needed_slots(product, qty) > (CAPACITY - self.slots.len()) as u64 {
                return Err("行囊已满".into());
            }
            let order: Vec<_> = product
                .contents()
                .iter()
                .map(|&(item, count)| Stack::new(item, count * qty))
                .collect();
            self.grant(0, &order)?;
        }
        self.gold -= cost;
        Ok(())
    }

    pub fn supply_value(&self, selected: &[Stack]) -> Result<u64, String> {
        if selected.is_empty() {
            return Err("请先选择出售数量".into());
        }
        let mut total = 0;
        for (i, &Stack { item, count }) in selected.iter().enumerate() {
            if count == 0
                || !(item == Item::Sand || Item::MEDICINES.contains(&item))
                || selected[..i].iter().any(|s| s.item == item)
            {
                return Err("出售清单无效".into());
            }
            if self.locked.contains(&item) {
                return Err(format!("{}已锁定", item.name()));
            }
            total += item.sell_price().ok_or("无法出售此物品")? * u64::from(count);
        }
        Ok(total)
    }

    pub fn sell_supplies(&mut self, selected: &[Stack]) -> Result<u64, String> {
        let proceeds = self.supply_value(selected)?;
        let balance = self.gold.checked_add(proceeds).ok_or("金币已达上限")?;
        // spend 在副本上逐项核对并跨堆扣除，任一库存不足则整单作废。
        self.spend(0, selected)?;
        self.gold = balance;
        Ok(proceeds)
    }

    fn sale_price(&self, item: Item, selected: &[Item]) -> Option<u64> {
        if !selected.contains(&item) || self.locked.contains(&item) {
            return None;
        }
        item.sell_price()
    }

    pub fn sale_value(&self, selected: &[Item]) -> u64 {
        self.slots
            .iter()
            .filter_map(|s| Some(self.sale_price(s.item, selected)? * u64::from(s.count)))
            .sum()
    }

    pub fn sell(&mut self, selected: &[Item]) -> Result<u64, String> {
        let proceeds = self.sale_value(selected);
        if proceeds == 0 {
            return Err("请先选择未锁定的物品".into());
        }
        self.gold = self.gold.checked_add(proceeds).ok_or("金币已达上限")?;
        let locked = &self.locked;
        self.slots.retain(|s| {
            !selected.contains(&s.item) || locked.contains(&s.item) || s.item.sell_price().is_none()
        });
        Ok(proceeds)
    }
}

#[cfg(test)]
mod test_support;
