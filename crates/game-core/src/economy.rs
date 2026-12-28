//! Escrow ledger. Only the world worker supplies identities, balances and time.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Action {
    Offer {
        item: String,
        quantity: u32,
        price: u64,
        buyout: u64,
        to: String,
    },
    Bid(u64, u64),
    Buy(u64),
    Cancel(u64),
    Claim,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lot {
    pub seller: u64,
    pub recipient: Option<u64>,
    pub item: String,
    pub quantity: u32,
    pub price: u64,
    pub buyout: u64,
    pub bidder: Option<u64>,
    pub end: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Parcel {
    pub gold: u64,
    pub item: String,
    pub quantity: u32,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Book {
    #[serde(default)]
    pub usage: BTreeMap<u64, Quota>,
    #[serde(default)]
    pub reports: BTreeMap<u64, String>,
    serial: u64,
    pub lots: BTreeMap<u64, Lot>,
    pub pending: BTreeMap<u64, VecDeque<Parcel>>,
    pub nonce: BTreeMap<u64, u64>,
    #[serde(skip)]
    pub journal: Vec<String>,
    /// 本批交易改变的钱包、挂单和待领权益的所有参与者。与流水一起取走，不写入账本。
    #[serde(skip)]
    pub market_wait: BTreeSet<u64>,
}
pub trait Wallet {
    fn debit(&mut self, gold: u64, item: &str, quantity: u32) -> Result<(), String>;
    fn credit(&mut self, p: &Parcel) -> Result<(), String>;
}
impl Book {
    pub fn next(&self, id: u64) -> u64 {
        self.nonce.get(&id).copied().unwrap_or(0) + 1
    }
    fn pay(&mut self, id: u64, gold: u64) {
        self.market_wait.insert(id);
        self.pending.entry(id).or_default().push_back(Parcel {
            gold,
            ..Default::default()
        });
    }
    fn close(&mut self, key: u64, reason: &str) {
        let lot = self.lots.remove(&key).unwrap();
        self.market_wait.insert(lot.seller);
        self.market_wait.extend(lot.recipient);
        self.market_wait.extend(lot.bidder);
        if let Some(b) = lot.bidder {
            self.pay(lot.seller, lot.price);
            self.journal.push(format!(
                "成交 #{key} 卖{} 买{b} {}×{} {}金",
                lot.seller, lot.item, lot.quantity, lot.price
            ))
        } else {
            self.journal.push(format!(
                "{reason} #{key} 返还{} {}×{}",
                lot.seller, lot.item, lot.quantity
            ))
        }
        self.pending
            .entry(lot.bidder.unwrap_or(lot.seller))
            .or_default()
            .push_back(Parcel {
                gold: 0,
                item: lot.item,
                quantity: lot.quantity,
            });
    }
    pub fn expire(&mut self, now: u64, depart: Option<u64>) {
        let ids = self
            .lots
            .iter()
            .filter(|(_, l)| {
                l.end <= now
                    || l.recipient.is_some() && (depart == Some(l.seller) || depart == l.recipient)
            })
            .map(|(&k, _)| k)
            .collect::<Vec<_>>();
        for k in ids {
            self.close(k, "撤回")
        }
    }
    pub fn apply(
        &mut self,
        id: u64,
        nonce: u64,
        now: u64,
        op: Action,
        near: Option<u64>,
        wallet: &mut impl Wallet,
    ) -> Result<&'static str, String> {
        if nonce != self.next(id) {
            return Err("操作已过期，请刷新".into());
        }
        let msg = match &op {
            Action::Offer {
                item,
                quantity,
                price,
                buyout,
                to,
            } => {
                let recipient = if to.is_empty() {
                    None
                } else {
                    Some(near.filter(|&p| p != id).ok_or("请双方在同线城内靠近")?)
                };
                if *quantity == 0
                    || *quantity > 999
                    || *price == 0
                    || *price > 1_000_000_000
                    || *buyout > 1_000_000_000
                    || (*buyout > 0 && buyout < price)
                    || self.lots.values().filter(|l| l.seller == id).count() >= 12
                {
                    return Err("检查数量、价格或上架上限".into());
                }
                wallet.debit(0, item, *quantity)?;
                self.market_wait.extend(recipient);
                self.serial += 1;
                self.lots.insert(
                    self.serial,
                    Lot {
                        item: item.clone(),
                        quantity: *quantity,
                        price: *price,
                        buyout: if recipient.is_some() { *price } else { *buyout },
                        seller: id,
                        recipient,
                        end: now + if recipient.is_some() { 60 } else { 86400 },
                        bidder: None,
                    },
                );
                self.journal.push(format!(
                    "挂单 #{} 角色{id} {}×{} 起价{price} 指定{recipient:?}",
                    self.serial, item, quantity
                ));
                "物品已交保管"
            }
            Action::Cancel(k) => {
                let lot = self.lots.get(k).ok_or("已结束")?;
                if lot.seller != id || lot.bidder.is_some() || lot.end <= now {
                    return Err("不可撤单".into());
                }
                self.close(*k, "撤单");
                "已撤单，请领取"
            }
            Action::Claim => {
                let mail = self.pending.get_mut(&id).ok_or("暂无待领")?;
                let p = mail.front().ok_or("暂无待领")?;
                wallet.credit(p)?;
                self.journal
                    .push(format!("领取 {id} {}×{} {}金", p.item, p.quantity, p.gold));
                mail.pop_front();
                if mail.is_empty() {
                    self.pending.remove(&id);
                }
                "领取成功"
            }
            Action::Buy(k) | Action::Bid(k, _) => {
                let lot = self.lots.get_mut(k).ok_or("挂单已结束")?;
                if lot.end <= now
                    || lot.seller == id
                    || lot.recipient.is_some()
                        && (lot.recipient != Some(id) || near != Some(lot.seller))
                {
                    return Err("交易已失效或距离过远".into());
                }
                let bid = match op {
                    Action::Bid(_, amount) if lot.recipient.is_none() => amount,
                    Action::Buy(_) if lot.buyout > 0 => lot.buyout,
                    _ => return Err("请检查交易方式".into()),
                };
                if bid < lot.price + u64::from(lot.bidder.is_some())
                    || bid > 1_000_000_000
                    || (lot.buyout != 0 && bid > lot.buyout)
                {
                    return Err("出价过低或超过一口价".into());
                }
                let old = lot.bidder;
                let price = lot.price;
                wallet.debit(if old == Some(id) { bid - price } else { bid }, "", 0)?;
                self.market_wait.insert(lot.seller);
                lot.price = bid;
                lot.bidder = Some(id);
                let sold = lot.buyout == bid;
                self.journal.push(format!(
                    "出价 #{k} 买{id} {bid}金 前价{price} 前买家{old:?}"
                ));
                if let Some(other) = old.filter(|p| *p != id) {
                    self.pay(other, price)
                }
                if sold {
                    self.close(*k, "成交");
                    "成交，请领取"
                } else {
                    "出价成功，金币已冻结"
                }
            }
        };
        self.market_wait.insert(id);
        self.nonce.insert(id, nonce);
        Ok(msg)
    }
}

/// Half-open UTC intervals, rounded to seconds. Never reset at midnight.
#[derive(Default, Serialize, Deserialize)]
pub struct Quota(VecDeque<(u64, u64)>);
impl Quota {
    /// 清理滚动窗口之外的区间，返回是否仍有需要计量的托管时间。
    pub fn retain_recent(&mut self, now: u64) -> bool {
        let floor = now.saturating_sub(86400);
        while self.0.front().is_some_and(|&(_, end)| end <= floor) {
            self.0.pop_front();
        }
        !self.0.is_empty()
    }
    pub fn remaining(&self, now: u64) -> u64 {
        let floor = now.saturating_sub(86400);
        43200u64.saturating_sub(
            self.0
                .iter()
                .map(|&(s, e)| e.saturating_sub(s.max(floor)))
                .sum(),
        )
    }
    pub fn covers(&self, now: u64) -> bool {
        self.0
            .back()
            .is_some_and(|&(start, end)| start <= now && now < end)
    }
    pub fn reserve(&mut self, now: u64) -> bool {
        if self.remaining(now) == 0 {
            return false;
        }
        self.retain_recent(now);
        if let Some((_, end)) = self.0.back_mut() {
            if *end > now {
                return false;
            }
            if *end == now {
                *end += 1;
                return true;
            }
        }
        self.0.push_back((now, now + 1));
        true
    }
}

#[cfg(test)]
mod tests;
