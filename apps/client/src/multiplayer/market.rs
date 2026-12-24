//! UI builds a typed, immutable quote. The server rechecks every field.
use super::*;
use game_core::economy::Action;

pub(super) const MARKET: [&str; 16] = [
    "面交",
    "上拍",
    "竞价",
    "买断",
    "撤单",
    "领一笔",
    "上一页",
    "下一页",
    "刷新",
    "清空",
    "确认",
    "取消",
    "角色名",
    "填参数",
    "帮助",
    "关闭",
];
pub(super) const HOST: [&str; 16] = [
    "准备托管",
    "确认开启",
    "手动接管",
    "关闭",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
];
#[derive(Default)]
pub(super) struct Form {
    pub page: usize,
    pub tip: String,
    pub pending: Option<(u64, Action)>,
    pub ready: bool,
}
impl Form {
    pub fn submit(&mut self, i: usize, name: &str, text: &str, net: &Network) -> Option<()> {
        let mut fields = text.split_whitespace();
        let mut number = || fields.next().and_then(|w| w.parse::<u64>().ok());
        let op = match i {
            0 | 1 => {
                let mut f = text.split_whitespace();
                let item = f.next()?.to_owned();
                let quantity = f.next()?.parse().ok()?;
                let price = f.next()?.parse().ok()?;
                let buyout = if i == 1 {
                    f.next().unwrap_or("0").parse().ok()?
                } else {
                    price
                };
                if f.next().is_some() || i == 0 && name.is_empty() {
                    return None;
                }
                Action::Offer {
                    item,
                    quantity,
                    price,
                    buyout,
                    to: if i == 0 { name.into() } else { String::new() },
                }
            }
            2 => Action::Bid(number()?, number()?),
            3 => Action::Buy(number()?),
            4 => Action::Cancel(number()?),
            5 => Action::Claim,
            _ => return None,
        };
        if (2..=4).contains(&i) && fields.next().is_some() {
            return None;
        }
        let listing = |key: &u64| {
            let prefix = format!("#{key} ");
            net.social
                .market
                .lines()
                .find(|line| line.starts_with(&prefix))
        };
        self.tip = match &op {
            Action::Offer {
                item,
                quantity,
                price,
                buyout,
                to,
            } => format!(
                "{} {item}×{quantity} {price}金 买{buyout}",
                if to.is_empty() { "上拍" } else { to }
            ),
            Action::Bid(k, g) => format!("{}\n确认竞价 {g}金？", listing(k)?),
            Action::Buy(k) => format!("{}\n确认按一口价购买？", listing(k)?),
            Action::Cancel(k) => format!("{}\n确认撤单？", listing(k)?),
            Action::Claim => "领取第一笔待领款物".into(),
        };
        self.pending = Some((net.social.nonce, op));
        Some(())
    }
}
