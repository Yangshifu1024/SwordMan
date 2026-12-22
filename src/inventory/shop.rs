//! Qingmo prices and bundles. The interaction system checks the merchant,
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
}

impl Product {
    #[cfg(test)]
    pub const ALL: [Self; 9] = [
        Self::Cake,
        Self::Jinchuang,
        Self::SmallPill,
        Self::LargePill,
        Self::TravelPack,
        Self::JourneyPack,
        Self::Tassel,
        Self::FishSeal,
        Self::PineSeal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Cake => Item::Cake.name(),
            Self::Jinchuang => Item::Jinchuang.name(),
            Self::SmallPill => Item::SmallPill.name(),
            Self::LargePill => Item::LargePill.name(),
            Self::TravelPack => "行脚药包",
            Self::JourneyPack => "远行药包",
            Self::Tassel => "靛青兵穗",
            Self::FishSeal => "双鱼印",
            Self::PineSeal => "松烟山水印",
        }
    }

    pub fn price(self) -> u64 {
        match self {
            Self::Cake => 4,
            Self::Jinchuang => 8,
            Self::SmallPill => 28,
            Self::LargePill => 96,
            Self::TravelPack => 80,
            Self::JourneyPack => 220,
            Self::Tassel => 300,
            Self::FishSeal => 150,
            Self::PineSeal => 450,
        }
    }

    pub fn contents(self) -> &'static [(Item, u32)] {
        match self {
            Self::Cake => &[(Item::Cake, 1)],
            Self::Jinchuang => &[(Item::Jinchuang, 1)],
            Self::SmallPill => &[(Item::SmallPill, 1)],
            Self::LargePill => &[(Item::LargePill, 1)],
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
            _ => None,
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

    fn sale_price(&self, item: Item, selected: &[Item]) -> Option<u64> {
        if !selected.contains(&item) || self.locked.contains(&item) {
            return None;
        }
        item.sell_price()
    }

    pub fn junk_value(&self, selected: &[Item]) -> u64 {
        self.slots
            .iter()
            .filter_map(|s| Some(self.sale_price(s.item, selected)? * u64::from(s.count)))
            .sum()
    }

    pub fn sell(&mut self, selected: &[Item]) -> Result<u64, String> {
        let proceeds = self.junk_value(selected);
        if proceeds == 0 {
            return Err("没有可出售的杂物".into());
        }
        self.gold = self.gold.checked_add(proceeds).ok_or("金币已达上限")?;
        let locked = &self.locked;
        self.slots.retain(|s| {
            !selected.contains(&s.item) || locked.contains(&s.item) || s.item.sell_price().is_none()
        });
        Ok(proceeds)
    }
}
