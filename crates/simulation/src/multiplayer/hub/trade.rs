use super::*;

impl PageView {
    pub(super) fn market(&mut self, h: &Hall, s: &Community, bag: &Bag, town: bool) {
        let f = &h.form;
        let direct = h.hub.mode == 2;
        self.modes(h, &["交易行", "上架拍卖", "当面交易"]);
        self.line(18, 263, 146, "可用金币", MUTED);
        self.title(18, 300, 146, bag.gold.to_string());
        let trade = |title: String, op: Order| Ask(title, Social::Market(s.nonce, op));
        if h.hub.mode != 0 && (!town || s.hosting) {
            self.title(172, 62, 490, "城内交易");
            self.line(172, 142, 486, "请结束托管并回城后操作。", MUTED);
            return;
        }
        if h.hub.mode == 0 {
            let mut lines = s.market.lines();
            let header = lines.next().unwrap_or("正在获取交易列表…");
            self.title(
                172,
                62,
                385,
                header.split(" · 买").next().unwrap_or_default(),
            );

            let page = header
                .strip_prefix('第')
                .and_then(|t| t.split_once('页'))
                .and_then(|(n, _)| n.parse::<usize>().ok())
                .unwrap_or(1)
                .saturating_sub(1);
            self.button(566, 62, 114, "刷新", Send(Social::Browse(page)));
            let lots: Vec<_> = lines.filter_map(market::Listing::parse).take(3).collect();
            if lots.is_empty() {
                self.line(172, 144, 482, "本页暂无挂单", MUTED);
            }
            for (i, l) in lots.iter().enumerate() {
                let y = 108 + i as i32 * 46;
                let buy = if l.buyout == 0 {
                    "竞价".into()
                } else {
                    format!("买断 {}", l.buyout)
                };
                let time = match l.remaining {
                    0..=59 => format!("{}秒", l.remaining),
                    60..=3599 => format!("{}分", l.remaining / 60),
                    _ => format!("{}小时", l.remaining / 3600),
                };
                self.button(
                    172,
                    y,
                    508,
                    format!(
                        "{}   {}    {} 金    {}    {}",
                        l.kind, l.goods, l.price, buy, time
                    ),
                    Lot(l.id, l.price),
                );
                self.0.last_mut().unwrap().size = 14.;
                if f.selected == Some(l.id) {
                    self.accent(ACTIVE);
                }
            }
            if page > 0 {
                self.button(172, 253, 96, "上一页", Send(Social::Browse(page - 1)));
            }
            if lots.len() == 3 {
                self.button(275, 253, 96, "下一页", Send(Social::Browse(page + 1)));
            }
            if !town || s.hosting {
                self.line(172, 334, 508, "仅可浏览，请结束托管并回城后交易。", GOLD);
                return;
            }
            self.button(
                487,
                253,
                193,
                "领取一笔款物",
                trade("领取第一笔待领物品或金币？".into(), Order::Claim),
            );
            let Some(l) = lots.iter().find(|l| Some(l.id) == f.selected) else {
                self.line(172, 334, 508, "点选挂单可查看出价、买断或撤单操作。", MUTED);
                return;
            };
            self.line(
                172,
                308,
                500,
                format!("已选    {}      当前 {} 金", l.goods, l.price),
                GOLD,
            );
            if l.kind == "我的" {
                self.button(
                    172,
                    366,
                    180,
                    "撤销挂单",
                    trade(format!("确认撤回 {}？", l.goods), Order::Cancel(l.id)),
                );
                self.accent(RED);
            } else {
                if l.kind == "拍卖" {
                    self.field([172, 366, 132], Field::Price, &f.price, h, "出价");
                    self.button(
                        312,
                        366,
                        64,
                        "+1",
                        Set(
                            Field::Price,
                            market::amount(&f.price).unwrap_or(l.price) + 1,
                        ),
                    );
                    if let Some(bid) = market::amount(&f.price)
                        .filter(|&bid| bid >= l.price && (l.buyout == 0 || bid < l.buyout))
                    {
                        self.button(
                            384,
                            366,
                            119,
                            "提交竞价",
                            trade(
                                format!("为 {} 出价 {bid} 金？", l.goods),
                                Order::Bid(l.id, bid),
                            ),
                        );
                    }
                }
                if l.buyout > 0 {
                    self.button(
                        510,
                        366,
                        170,
                        "一口价买断",
                        trade(
                            format!("支付 {} 金买下 {}？", l.buyout, l.goods),
                            Order::Buy(l.id),
                        ),
                    );
                    self.accent(ACTIVE);
                }
            }
            return;
        }
        self.title(
            172,
            62,
            504,
            if direct {
                "当面交易   ·   同线城内 5 米"
            } else {
                "上架拍卖   ·   24 小时"
            },
        );
        let items = Item::MEDICINES
            .into_iter()
            .chain(Item::JUNK)
            .chain([Item::Sand])
            .filter(|i| bag.count(*i) > 0 && !bag.locked.contains(i));
        let mut any = false;
        for (i, item) in items.enumerate() {
            any = true;
            self.button(
                172 + i as i32 % 3 * 172,
                104 + i as i32 / 3 * 37,
                164,
                format!("{} × {}", item.name(), bag.count(item)),
                Choose(item),
            );
            if f.item == Some(item) {
                self.accent(ACTIVE);
            }
        }
        let Some(item) = f
            .item
            .filter(|i| bag.count(*i) > 0 && !bag.locked.contains(i))
        else {
            self.line(
                172,
                270,
                505,
                if any {
                    "从背包中选择要出售的物品"
                } else {
                    "暂无可售物品，仅支持未锁定的药品和材料。"
                },
                MUTED,
            );
            return;
        };
        self.line(172, 254, 182, "数量", MUTED);
        self.line(
            356,
            254,
            118,
            if direct { "总价" } else { "起拍总价" },
            MUTED,
        );
        self.line(
            493,
            254,
            190,
            if direct {
                "交易对象"
            } else {
                "一口价（可留空）"
            },
            MUTED,
        );
        self.field([172, 289, 84], Field::Quantity, &f.quantity, h, "数量");
        self.button(
            262,
            289,
            82,
            "全部",
            Set(Field::Quantity, bag.count(item).min(999).into()),
        );
        self.field([356, 289, 125], Field::Price, &f.price, h, "金币");
        if direct {
            self.field([493, 289, 187], Field::Name, &h.hub.name, h, "角色名");
        } else {
            self.field([493, 289, 187], Field::Buyout, &f.buyout, h, "仅竞价");
        }
        if let Some(op) = f.offer(direct.then_some(&h.hub.name), bag.count(item)) {
            let detail = if direct {
                format!("面交给 {} · 60 秒内买断", h.hub.name)
            } else {
                format!(
                    "拍卖 24 小时 · 一口价 {}",
                    if f.buyout.is_empty() {
                        "未设"
                    } else {
                        &f.buyout
                    }
                )
            };
            self.button(
                172,
                366,
                508,
                "核对交易",
                trade(
                    format!(
                        "{detail}\n{} × {}    总价 {} 金",
                        item.name(),
                        f.quantity,
                        f.price
                    ),
                    op,
                ),
            );
            self.accent(ACTIVE);
        } else {
            self.line(
                172,
                364,
                508,
                if direct {
                    "请填写数量、总价和对方名号。"
                } else {
                    "数量最多 999，一口价不能低于起拍价。"
                },
                GOLD,
            );
        }
    }
}
