use super::*;
use crate::inventory::{Item, Stack};
use game_core::economy::{Action, Parcel, Wallet};
pub(super) fn now() -> u64 {
    std::time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_secs()
}

fn product(name: &str) -> Result<Item, String> {
    Item::MEDICINES
        .into_iter()
        .chain(Item::JUNK)
        .chain([Item::Sand])
        .find(|i| i.name() == name)
        .ok_or_else(|| "仅可交易未绑定的药品与材料".into())
}
impl Wallet for Bag {
    fn debit(&mut self, gold: u64, item: &str, quantity: u32) -> Result<(), String> {
        if quantity == 0 {
            return self.spend(gold, &[]);
        }
        let item = product(item)?;
        if self.locked.contains(&item) {
            return Err("物品已锁定".into());
        }
        self.spend(gold, &[Stack::new(item, quantity)])
    }
    fn credit(&mut self, p: &Parcel) -> Result<(), String> {
        if self.gold.saturating_add(p.gold) > i64::MAX as u64 {
            return Err("金币超限".into());
        }
        if p.quantity == 0 {
            self.grant(p.gold, &[])
        } else {
            self.grant(p.gold, &[Stack::new(product(&p.item)?, p.quantity)])
        }
    }
}

impl District {
    fn near(&self, id: u64, other: u64) -> bool {
        let line = self.routes[&id];
        if self.routes.get(&other) != Some(&line)
            || self.scene(other) != self.scene(id)
            || self.directory.blocks(other, id)
            || self.directory.blocks(id, other)
            || self.hosts.contains_key(&other)
        {
            return false;
        }
        let at = |who| {
            self.lines[&line]
                .app
                .world()
                .get::<Hero>(self.player(who).entity)
                .unwrap()
                .feet(1.)
        };
        at(id).distance_squared(at(other)) <= 25.
    }
    pub(super) fn market(
        &mut self,
        id: u64,
        nonce: u64,
        action: Action,
    ) -> Result<&'static str, String> {
        if !self.scene(id).is_city() || self.hosts.contains_key(&id) {
            return Err("请在城内手动交易".into());
        }
        let peer = match &action {
            Action::Offer { to, .. } if !to.is_empty() => self.find(to),
            Action::Buy(n) => self.book.lots.get(n).map(|lot| lot.seller),
            _ => None,
        }
        .filter(|&p| self.near(id, p));
        let entity = self.player(id).entity;
        let mut bag = self
            .lines
            .get_mut(&self.routes[&id])
            .unwrap()
            .app
            .world_mut()
            .get_mut::<Bag>(entity)
            .unwrap();
        let before = bag.gold;
        let text = self.book.apply(id, nonce, now(), action, peer, &mut *bag)?;
        self.book
            .journal
            .push(format!("角色{id} 请求{nonce} 金币{before}→{}", bag.gold));
        self.wallets.insert((id, self.player(id).binding.epoch));
        if let Some(p) = peer {
            self.edit(p).social.note("交易有更新，请刷新交易行")
        }
        Ok(text)
    }
    pub(super) fn browse(&mut self, id: u64, page: usize) {
        // 即使本步没有写入，也可能读到正在提交或尚未启动的交易。
        self.market_readers.insert(id);
        let now = now();
        let mut lines = vec![];
        for (&n, l) in self
            .book
            .lots
            .iter()
            .rev()
            .filter(|(_, l)| l.recipient.is_none() || l.recipient == Some(id) || l.seller == id)
            .skip(page.saturating_mul(3))
            .take(3)
        {
            let who = if l.seller == id {
                "我的"
            } else if l.recipient.is_some() {
                "面交"
            } else {
                "拍卖"
            };
            lines.push(format!(
                "#{n} {who} {}×{} {}金 买{} {}秒",
                l.item,
                l.quantity,
                l.price,
                l.buyout,
                l.end.saturating_sub(now)
            ));
        }
        let count = self.book.pending.get(&id).map_or(0, |p| p.len());
        let detail = format!(
            "第{}页 · 待领{count}笔 · 买0仅竞价\n{}",
            page.saturating_add(1),
            lines.join("\n")
        );
        self.edit(id).social.market = detail;
    }
}
