//! Adapt the existing three-lot server page. Never build orders from free-form chat.
use crate::inventory::Item;
use game_core::economy::Action;

#[derive(Clone, Default)]
pub(super) struct Form {
    pub selected: Option<u64>,
    pub item: Option<Item>,
    pub quantity: String,
    pub price: String,
    pub buyout: String,
}

#[derive(Debug)]
pub(super) struct Listing<'a> {
    pub id: u64,
    pub kind: &'a str,
    pub goods: &'a str,
    pub price: u64,
    pub buyout: u64,
    pub remaining: u64,
}
impl<'a> Listing<'a> {
    pub fn parse(line: &'a str) -> Option<Self> {
        let mut words = line.split_whitespace();
        let id = words.next()?.strip_prefix('#')?.parse().ok()?;
        let kind = words.next()?;
        if !matches!(kind, "我的" | "面交" | "拍卖") {
            return None;
        }
        let goods = words.next()?;
        let price = words.next()?.strip_suffix('金')?.parse().ok()?;
        let buyout = words.next()?.strip_prefix('买')?.parse().ok()?;
        let remaining = words.next()?.strip_suffix('秒')?.parse().ok()?;
        if words.next().is_some() {
            return None;
        }
        Some(Self {
            id,
            kind,
            goods,
            price,
            buyout,
            remaining,
        })
    }
}
pub(super) fn amount(s: &str) -> Option<u64> {
    s.trim()
        .parse()
        .ok()
        .filter(|v| (1..=1_000_000_000).contains(v))
}
impl Form {
    pub fn offer(&self, target: Option<&str>, available: u32) -> Option<Action> {
        let quantity = self.quantity.parse::<u32>().ok()?;
        if quantity == 0 || quantity > available.min(999) {
            return None;
        }
        let price = amount(&self.price)?;
        let to = target.unwrap_or("").trim();
        let buyout = if target.is_some() {
            if to.is_empty() {
                return None;
            }
            price
        } else if self.buyout.is_empty() || self.buyout == "0" {
            0
        } else {
            amount(&self.buyout).filter(|v| *v >= price)?
        };
        Some(Action::Offer {
            item: self.item?.name().to_owned(),
            quantity,
            price,
            buyout,
            to: to.into(),
        })
    }
}
