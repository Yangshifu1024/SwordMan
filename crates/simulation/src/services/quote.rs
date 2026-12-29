//! The rows on screen are also the frozen quote used when confirming a trade.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    Paper,
    Jade,
    Gold,
    Alert,
    Muted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    pub label: String,
    pub value: String,
    pub tone: Tone,
    pub icon: Option<Icon>,
    // 冻结本次出售数量与可用库存，逐项核对，即使总价不变也须重新确认。
    pub sale: Option<(u32, u32)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Item(Item),
    Seal(Product),
    Pack,
}
impl Line {
    fn new(label: impl Into<String>, value: impl Into<String>, tone: Tone) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            tone,
            icon: None,
            sale: None,
        }
    }
    fn item(mut self, item: Item) -> Self {
        self.icon = Some(Icon::Item(item));
        self
    }
    fn product(mut self, product: Product) -> Self {
        self.icon = match product {
            Product::FishSeal | Product::PineSeal => Some(Icon::Seal(product)),
            Product::TravelPack | Product::JourneyPack => Some(Icon::Pack),
            _ => product
                .contents()
                .first()
                .map(|&(item, _)| Icon::Item(item)),
        };
        self
    }
    fn balance(current: u64, price: u64) -> Self {
        match current.checked_sub(price) {
            Some(left) => Self::new("预计余额", format!("{left} 金"), Tone::Jade),
            None => Self::new(
                "金币不足",
                format!("还差 {} 金", price - current),
                Tone::Alert,
            ),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Quote {
    pub rows: Vec<Line>,
    pub note: String,
    pub quantity: u32,
}
impl Quote {
    fn new(rows: Vec<Line>, note: impl Into<String>) -> Self {
        Self {
            rows,
            note: note.into(),
            quantity: 0,
        }
    }
    fn note(note: impl Into<String>) -> Self {
        Self::new(Vec::new(), note)
    }
}

pub(crate) enum Controls<'a> {
    Read,
    Confirm(&'static str),
    Buy {
        quantity: usize,
        quick: Option<&'a str>,
    },
    Sell {
        row: usize,
    },
    Supplies {
        row: usize,
    },
}

pub(crate) struct Offer<'a> {
    pub title: Line,
    pub quote: &'a Quote,
    pub controls: Controls<'a>,
}

pub(crate) enum Screen<'a> {
    Options { rows: Vec<Line>, selected: usize },
    Details(Offer<'a>),
}

impl Dialogue {
    pub fn site(&self) -> &'static str {
        if self.returning {
            "白芦渡"
        } else {
            self.npc.site()
        }
    }
    pub fn screen(&self, p: &Profile) -> Screen<'_> {
        if let Some(action) = self.detail {
            let mut title = self.label(action, p);
            let controls = match action {
                Action::Talk | Action::Preview => Controls::Read,
                Action::Buy(product) => {
                    title.value = format!("单价    {} 金", product.price());
                    if product.cosmetic() {
                        Controls::Confirm("确认购买")
                    } else {
                        Controls::Buy {
                            quantity: self.quantity,
                            quick: matches!(product.contents(), &[(_, 1)])
                                .then_some(self.medicine_label.as_str()),
                        }
                    }
                }
                Action::Sell(Sale::Supplies) => {
                    title.value = "按件出售 · 数量为 0 时保留".into();
                    Controls::Supplies { row: self.row }
                }
                Action::Sell(Sale::Junk) => {
                    title.value = "按所选种类全部出售".into();
                    Controls::Sell { row: self.row }
                }
                Action::Enhance => Controls::Confirm("确认强化"),
                Action::Respec => Controls::Confirm("确认重修"),
                Action::Bind => Controls::Confirm("登记客栈"),
                Action::Rest => Controls::Confirm("歇脚"),
                Action::Ferry => Controls::Confirm("上船"),
                Action::Rescue => Controls::Confirm("解救马夫"),
                Action::CoachRide(_) => Controls::Confirm("确认乘车"),
                Action::SouthGate => Controls::Confirm("返回南门"),
                Action::Claim(_) => Controls::Confirm("交付委托"),
                Action::Mark(_) | Action::Skills | Action::LockedCoach(_) => {
                    unreachable!("immediate actions have no offer")
                }
            };
            Screen::Details(Offer {
                title,
                quote: &self.quote,
                controls,
            })
        } else {
            let menu = self.menu(p);
            Screen::Options {
                selected: self.selected % menu.len(),
                rows: menu.into_iter().map(|a| self.label(a, p)).collect(),
            }
        }
    }

    fn label(&self, action: Action, p: &Profile) -> Line {
        use Action::*;
        use Tone::*;
        match action {
            Claim(q) => Line::new(q.name(), "交付委托", Jade).item(Item::Quest),
            Bind => Line::new("设为回城点", p.city.inn().destination().unwrap().0, Jade),
            Rest => Line::new("歇脚，回满气血", "免费", Jade),
            Skills => Line::new("请教连招与武功进阶", "免费", Jade),
            Respec => Line::new(
                format!("重修气功    返还 {} 点", p.progress.spent()),
                format!("{} 金", p.progress.respec_cost()),
                if p.progress.spent() == 0 { Muted } else { Gold },
            ),
            Enhance => Line::new(
                "强化武器",
                format!("{}  +{}", p.weapon.name(), p.progress.enhancement),
                Gold,
            ),
            Preview => Line::new("预览下一档剑光与用料", "免费", Jade),
            Buy(product) if p.bag.unlocked.contains(&product) => {
                Line::new(product.name(), "已拥有", Muted).product(product)
            }
            Buy(product) => {
                let price = if product == Product::RevivePill {
                    format!("推荐 Lv.120    ·    {} 金", product.price())
                } else {
                    format!("{} 金", product.price())
                };
                Line::new(product.name(), price, Gold).product(product)
            }
            Sell(Sale::Junk) => Line::new("出售普通杂物", "收购", Jade),
            Sell(Sale::Supplies) => Line::new("出售药品与淬锋砂", "收购", Jade),
            Mark(region) => {
                let gate = match region {
                    Region::Chama => "南门",
                    Region::Pine => "西门",
                    Region::Reed => "东门",
                    Region::Gorge => "北闸",
                    Region::Sun => "北门",
                    Region::Dunes => "东门",
                    Region::Canyon => "西门",
                    Region::Frost => "西门",
                    Region::Lake => "东埠",
                    Region::Mine => "西北矿道",
                    Region::Ridge => "北坡",
                    Region::Palace => "东北关隧",
                    Region::Skyway => "西栈门",
                    Region::Stars => "东索桥",
                    Region::Tombs => "北陵门",
                    Region::Citadel => "东北廊",
                    Region::Empyrean => "北天门",
                };
                let (low, high) = region.levels();
                let mut levels = format!("Lv.{low}～{high}");
                if p.progress.level < low {
                    levels += &format!("    差 {} 级", low - p.progress.level)
                } else if region == Region::Gorge && !p.quests.north_open() {
                    levels += "    闸未开";
                }
                Line::new(format!("标记 {gate}  →  {}", region.name()), levels, Jade)
            }
            Ferry => {
                let to = if self.returning {
                    "归帆埠"
                } else {
                    "白芦渡"
                };
                let service = if p.quests.ferry_open() {
                    ""
                } else {
                    "尚未复航    "
                };
                Line::new(format!("乘船前往{to}"), format!("{service}{FARE} 金"), Gold)
            }
            Rescue if p.quests.can_rescue() => Line::new("救出马夫", "铁辕已败", Jade),
            Rescue => Line::new("救出马夫", "先击败铁辕", Muted),
            CoachRide(ride) => Line::new(
                format!("乘驿车前往{}", ride.to.name()),
                format!("Lv.{}  ·  免费", ride.level()),
                Jade,
            ),
            LockedCoach(to) => {
                let req = p.city.coach_level().max(to.coach_level());
                Line::new(
                    format!("乘驿车前往{}", to.name()),
                    format!("Lv.{req} 开放    差 {} 级", req.saturating_sub(p.progress.level)),
                    Muted,
                )
            }
            SouthGate => Line::new("随马夫回青墨镇南门", "免费", Jade),
            Talk => Line::new(self.subject(p), "闲谈", Paper),
        }
    }

    fn purchase(&self, p: &Profile, product: Product) -> Quote {
        let bag = &p.bag;
        let qty = self.order_size(p, product);
        let price = product.price() * u64::from(qty);
        let maximum = bag.max_buy(product, p.quests.pine_unlocked());
        // "Maximum" can be zero. Explain the *first* pack's shortfall
        // instead of suggesting a zero-cost order that cannot succeed.
        let required = qty.max(1);
        let mut rows = Vec::new();
        if product.cosmetic() {
            rows.push(Line::new("永久装饰", "不占行囊，不影响属性", Tone::Paper).product(product));
        } else {
            for &(item, units) in product.contents() {
                rows.push(
                    Line::new(
                        item.name(),
                        format!("已有 {}     入包 {}", bag.count(item), units * qty),
                        Tone::Paper,
                    )
                    .item(item),
                );
            }
            if let &[(item, 1)] = product.contents() {
                let stats = p.school.stats(&p.progress);
                let full = item.recovery(stats.max_life, stats.healing);
                let actual = full.min((stats.max_life - p.life).max(0));
                rows.push(Line::new(
                    "每份药效",
                    format!("恢复 {full}     现可回 {actual}     溢出 {}", full - actual),
                    Tone::Jade,
                ));
            }
            let needed = bag.needed_slots(product, required);
            let free = CAPACITY - bag.slots.len();
            rows.push(Line::new(
                "行囊空格",
                if needed > free as u64 {
                    format!(
                        "需 {needed} 格     现有 {free} 格     缺 {} 格",
                        needed - free as u64
                    )
                } else {
                    format!("需 {needed} 格     购后剩余 {} 格", free as u64 - needed)
                },
                if needed > free as u64 {
                    Tone::Alert
                } else {
                    Tone::Paper
                },
            ));
        }
        let note = if qty == 0 {
            rows.push(Line::new(
                "一份需",
                format!("{} 金", product.price()),
                Tone::Gold,
            ));
            rows.push(Line::balance(bag.gold, product.price()));
            "当前可购 0 份，以上按一份核算缺额。".into()
        } else {
            rows.push(Line::new("总额", format!("{price} 金"), Tone::Gold));
            rows.push(Line::balance(bag.gold, price));
            if qty > maximum {
                format!("整单不足，当前最多可购 {maximum} 份。")
            } else if product.cosmetic() {
                "永久解锁，确认后立即生效。".into()
            } else {
                format!("整单可购    本次 {qty} 份    当前最多 {maximum} 份")
            }
        };
        Quote {
            rows,
            note,
            quantity: qty,
        }
    }

    fn sale(&self, p: &Profile, sale: Sale) -> Quote {
        let mut rows = Vec::new();
        for (i, item) in sale.items().into_iter().enumerate() {
            let count = p.bag.count(item);
            let (state, tone) = if p.bag.locked.contains(&item) {
                ("已锁", Tone::Muted)
            } else if count == 0 {
                ("未持有", Tone::Muted)
            } else if sale == Sale::Supplies {
                (
                    "",
                    if self.amounts[i] > 0 {
                        Tone::Jade
                    } else {
                        Tone::Paper
                    },
                )
            } else if self.selling.contains(&item) {
                ("出售", Tone::Jade)
            } else {
                ("保留", Tone::Paper)
            };
            let price = item.sell_price().unwrap();
            let value = match sale {
                Sale::Junk => format!("每件 {price} 金        {state}"),
                Sale::Supplies if tone == Tone::Muted => state.into(),
                Sale::Supplies => format!("{price} 金/件"),
            };
            let mut line = Line::new(format!("{} × {count}", item.name()), value, tone).item(item);
            if sale == Sale::Supplies {
                line.sale = Some((self.amounts[i], count));
            }
            rows.push(line);
        }
        let value = match sale {
            Sale::Junk => p.bag.sale_value(&self.selling),
            Sale::Supplies => p.bag.supply_value(&self.supply_order()).unwrap_or_default(),
        };
        rows.push(Line::new(
            format!("共得 {value} 金"),
            format!("预计余额 {} 金", p.bag.gold.saturating_add(value)),
            Tone::Gold,
        ));
        Quote::new(rows, "")
    }

    pub(super) fn terms(&self, action: Action, p: &Profile) -> Quote {
        use Action::*;
        use Tone::*;
        match action {
            Claim(q) => {
                let mut rows = Vec::new();
                if q == Quest::Cargo {
                    rows.push(
                        Line::new(
                            "任务进度",
                            format!("商队货签 × {}    交付后清除", q.details().target),
                            Gold,
                        )
                        .item(Item::Quest),
                    );
                }
                rows.push(Line::new("酬谢", q.reward(), Jade));
                let mut next = p.progress.clone();
                if next.gain(q.details().xp) > 0 {
                    rows.push(Line::new(
                        "交付后",
                        format!(
                            "Lv.{}  →  Lv.{}     气功 +{}",
                            p.progress.level,
                            next.level,
                            next.points() - p.progress.points()
                        ),
                        Gold,
                    ));
                    if next.tier() != p.progress.tier() {
                        rows.push(Line::new(
                            "武功进阶",
                            p.school
                                .definition()
                                .slots
                                .map(|s| s.skill(&next).name)
                                .join(" · "),
                            Jade,
                        ));
                    }
                } else if next.prestige > p.progress.prestige {
                    rows.push(Line::new(
                        "交付后",
                        format!("巅峰第 {} 阶", next.prestige),
                        Gold,
                    ));
                }
                Quote::new(rows, p.quests.reply(q))
            }
            Bind => Quote::new(
                vec![
                    Line::new("当前", p.inn.destination().map_or("未登记", |d| d.0), Paper),
                    Line::new("目标", p.city.inn().destination().unwrap().0, Jade),
                ],
                "登记后，归燕诀会送你回到客栈灯下。",
            ),
            Rest => Quote::new(
                vec![Line::new(
                    "气血",
                    format!("{}  →  {}", p.life, p.progress.stats().max_life),
                    Jade,
                )],
                "歇脚一会，药品与招式仍需调息。",
            ),
            Respec => Quote::new(
                vec![
                    Line::new("返还全部", format!("{} 点", p.progress.spent()), Jade),
                    Line::new("花费", format!("{} 金", p.progress.respec_cost()), Gold),
                ],
                "气血上限降低时，当前气血也会相应截断。",
            ),
            Enhance | Preview => forge(p, action == Preview),
            Buy(product) => self.purchase(p, product),
            Sell(sale) => self.sale(p, sale),
            Ferry if !p.quests.ferry_open() => {
                Quote::note("水路未通，请先查明空船红绳的来历。\n东门陆路照常通行。")
            }
            Ferry => Quote::new(
                vec![
                    Line::new("每程", format!("{FARE} 金"), Gold),
                    Line::balance(p.bag.gold, FARE),
                ],
                "乘船往返不会更改客栈登记。",
            ),
            Rescue => Quote::note("击败铁辕后，替马夫松绑，问问商队的下落。"),
            CoachRide(ride) => Quote::new(
                vec![
                    Line::new(
                        "驿路",
                        format!("{}  →  {}", ride.from.name(), ride.to.name()),
                        Jade,
                    ),
                    Line::new(
                        "当前等级",
                        format!("Lv.{}   /   {}", p.progress.level, ride.level()),
                        Gold,
                    ),
                    Line::new("归燕诀", p.inn.destination().unwrap().0, Paper),
                ],
                "驿车往返免费，客栈登记保持不变。",
            ),
            SouthGate => {
                Quote::note("驿道已经安全，这就回青墨镇南门？\n想留在这里也成，随时来找我。")
            }
            Talk => Quote::note(self.talk(p)),
            Mark(_) | Skills | LockedCoach(_) => {
                unreachable!("map and skill actions open their own panels")
            }
        }
    }
}

pub(super) fn forge(p: &Profile, preview: bool) -> Quote {
    const GLOW: [&str; 20] = [
        "微弱白色刃光",
        "银白剑锋",
        "淡蓝流光",
        "冰蓝剑芒",
        "青色流纹",
        "青玉剑气",
        "蓝白粒子",
        "雷光剑纹",
        "紫色剑芒",
        "紫电缠绕",
        "紫焰剑身",
        "赤红流光",
        "炽焰剑气",
        "金红烈焰",
        "金色剑芒",
        "金色符文环绕",
        "幽蓝星辉",
        "星辰剑域",
        "金白神焰",
        "太玄神光",
    ];
    use crate::progression::MAX_ENHANCEMENT;
    let current = &p.progress;
    let mut next = current.clone();
    let weapon = p.weapon.name();
    if current.enhance_cost().is_none() {
        return Quote::note(format!("{weapon}已达 +{MAX_ENHANCEMENT}，太玄神光已现。"));
    }
    let interval = p.school.definition().growth.glow_interval;
    let tier = current.enhancement / interval;
    let milestone = ((tier + 1) * interval).min(MAX_ENHANCEMENT);
    let goal = if preview {
        milestone
    } else {
        current.enhancement + 1
    };
    let (mut coins, mut grains) = (0, 0);
    while next.enhancement < goal {
        let (fee, materials) = next.enhance_cost().expect("goal within enhancement table");
        coins += fee;
        grains += materials;
        next.enhancement += 1;
    }
    let from = p.school.stats(current).attack;
    let to = p.school.stats(&next).attack;
    let owned = p.bag.count(Item::Sand);
    let sand = match owned.checked_sub(grains) {
        Some(left) => Line::new(
            "淬锋砂",
            format!("持有 {owned}    消耗 {grains}    剩余 {left}"),
            Tone::Paper,
        ),
        None => Line::new(
            "淬锋砂",
            format!("持有 {owned}    需要 {grains}    缺 {}", grains - owned),
            Tone::Alert,
        ),
    };
    let light = GLOW[usize::from(tier)];
    let appearance = if p.school == crate::character::School::Embroiderer {
        if goal == milestone {
            "点亮绷光"
        } else {
            "下档绷光"
        }
    } else if p.school == crate::character::School::Umbrella {
        if goal == milestone {
            "点亮伞光"
        } else {
            "下档伞光"
        }
    } else if p.school == crate::character::School::Archer {
        if goal == milestone {
            "点亮弓光"
        } else {
            "下档弓光"
        }
    } else if goal == milestone {
        "点亮剑光"
    } else {
        "下档剑光"
    };
    Quote::new(
        vec![
            Line::new(
                weapon,
                format!("+{}  →  +{goal}", current.enhancement),
                Tone::Gold,
            ),
            Line::new(
                "攻击",
                format!("{from}  →  {to}     +{}", to - from),
                Tone::Jade,
            ),
            Line::new(appearance, format!("+{milestone}    {light}"), Tone::Jade),
            sand.item(Item::Sand),
            Line::new(
                if preview { "累计需" } else { "所需金币" },
                format!("{coins} 金"),
                Tone::Gold,
            ),
            Line::balance(p.bag.gold, coins),
        ],
        if preview {
            "预览至下档的累计消耗，不扣除材料。"
        } else {
            "每次提升一级，必定成功。"
        },
    )
}

#[cfg(test)]
mod tests;
