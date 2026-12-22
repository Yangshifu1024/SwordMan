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
            None => Self::new("预计余额", "金币不足", Tone::Alert),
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
                Action::Sell => Controls::Sell { row: self.row },
                Action::Enhance => Controls::Confirm("确认强化"),
                Action::Respec => Controls::Confirm("确认重修"),
                Action::Bind => Controls::Confirm("登记客栈"),
                Action::Rest => Controls::Confirm("歇脚"),
                Action::Ferry => Controls::Confirm("上船"),
                Action::Rescue => Controls::Confirm("解救马夫"),
                Action::SouthGate => Controls::Confirm("返回南门"),
                Action::Claim(_) => Controls::Confirm("交付委托"),
                Action::Mark(_) | Action::Skills => unreachable!("immediate actions have no offer"),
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
            Bind => Line::new("设为回城点", "听雨客栈", Jade),
            Rest => Line::new("歇脚，回满气血", "免费", Jade),
            Skills => Line::new("请教连招与武功进阶", "免费", Jade),
            Respec => Line::new(
                format!("重修气功    返还 {} 点", p.progress.spent()),
                format!("{} 金", p.progress.respec_cost()),
                if p.progress.spent() == 0 { Muted } else { Gold },
            ),
            Enhance => Line::new(
                "强化武器",
                format!("破晓  +{}", p.progress.enhancement),
                Gold,
            ),
            Preview => Line::new("预览下一档剑光与用料", "免费", Jade),
            Buy(product) if p.bag.unlocked.contains(&product) => {
                Line::new(product.name(), "已拥有", Muted).product(product)
            }
            Buy(product) => {
                Line::new(product.name(), format!("{} 金", product.price()), Gold).product(product)
            }
            Sell => Line::new("出售普通杂物", "收购", Jade),
            Mark(region) => {
                let gate = match region {
                    Region::Chama => "南门",
                    Region::Pine => "西门",
                    Region::Reed => "东门",
                    Region::Gorge => "北闸",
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
            Rescue => Line::new("救出马夫", "商队的下落", Jade),
            SouthGate => Line::new("随马夫回青墨镇南门", "免费", Jade),
            Talk => Line::new(
                match self.npc {
                    Npc::Inn => "打听南路商队与晨钟",
                    Npc::Clerk => "问问砚池铜鱼",
                    Npc::Keeper => "核对钟槌与北闸线索",
                    Npc::Coach => "询问演武规矩",
                    Npc::Smith => "辨认钟槌上的錾纹",
                    Npc::Granny => "打听船家、井水与上屋顶的近路",
                    Npc::Ink => "核对商队货箱封印",
                    Npc::Herbalist => "请教用药",
                    Npc::Trader => "打听白芦渡的消息",
                    Npc::Boatman => "调查空船与红绳",
                    Npc::Driver => "询问商队的下落",
                },
                "闲谈",
                Paper,
            ),
        }
    }

    fn purchase(&self, p: &Profile, product: Product) -> Quote {
        let bag = &p.bag;
        let qty = self.order_size(p, product);
        let price = product.price() * u64::from(qty);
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
                let stats = p.progress.stats();
                let full = item.recovery(stats.max_life, stats.healing);
                let actual = full.min((stats.max_life - p.life).max(0));
                rows.push(Line::new(
                    "每份药效",
                    format!("恢复 {full}     现可回 {actual}     溢出 {}", full - actual),
                    Tone::Jade,
                ));
            }
            let needed = bag.needed_slots(product, qty);
            let free = CAPACITY - bag.slots.len();
            rows.push(Line::new(
                "行囊空格",
                format!("需要 {needed} 格     剩余 {free} 格"),
                if needed > free as u64 {
                    Tone::Alert
                } else {
                    Tone::Paper
                },
            ));
        }
        rows.push(Line::new("总额", format!("{price} 金"), Tone::Gold));
        rows.push(Line::balance(bag.gold, price));
        Quote {
            rows,
            note: String::new(),
            quantity: qty,
        }
    }

    fn sale(&self, p: &Profile) -> Quote {
        let mut rows = Vec::new();
        for item in Item::JUNK {
            let (state, tone) = if p.bag.locked.contains(&item) {
                ("已锁", Tone::Muted)
            } else if self.selling.contains(&item) {
                ("出售", Tone::Jade)
            } else {
                ("保留", Tone::Paper)
            };
            rows.push(
                Line::new(
                    format!("{} × {}", item.name(), p.bag.count(item)),
                    format!("每件 {} 金        {state}", item.sell_price().unwrap()),
                    tone,
                )
                .item(item),
            );
        }
        let value = p.bag.junk_value(&self.selling);
        rows.push(Line::new("共得", format!("{value} 金"), Tone::Gold));
        rows.push(Line::new(
            "预计余额",
            format!("{} 金", p.bag.gold.saturating_add(value)),
            Tone::Jade,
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
                    rows.push(Line::new("交付物品", "商队货签 × 3", Gold).item(Item::Quest));
                }
                rows.push(Line::new("酬谢", q.reward(), Jade));
                Quote::new(rows, "确认后领取委托奖励。")
            }
            Bind => Quote::new(
                vec![
                    Line::new("当前", p.inn.destination().map_or("未登记", |d| d.0), Paper),
                    Line::new("目标", "听雨客栈", Jade),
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
            Sell => self.sale(p),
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
            Rescue => Quote::note("先击败铁辕，才能解救藏在草垛后的马夫。"),
            SouthGate => {
                Quote::note("驿道已经安全，这就回青墨镇南门？\n想留在这里也成，随时来找我。")
            }
            Talk => Quote::note(self.talk(p)),
            Mark(_) | Skills => unreachable!("map and skill actions open their own panels"),
        }
    }

    // Compact transcript of the screen data for headless service tests.
    #[cfg(test)]
    pub(super) fn body(&self, p: &Profile) -> String {
        let mut text = format!(
            "{} · {} {} {} {} 金\n",
            self.site(),
            self.npc.role(),
            self.npc.name(),
            p.name,
            p.bag.gold
        );
        let mut append = |line: &Line| text += &format!("{} {}\n", line.label, line.value);
        match self.screen(p) {
            Screen::Options { rows, .. } => rows.iter().for_each(append),
            Screen::Details(offer) => {
                append(&offer.title);
                offer.quote.rows.iter().for_each(append);
                text += &offer.quote.note;
                if let Controls::Buy { quantity, quick } = offer.controls {
                    if quantity == 2 {
                        text += &format!("最大 {}", offer.quote.quantity);
                    }
                    if let Some(key) = quick {
                        text += key;
                    }
                }
            }
        }
        text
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
    let mut next = p.progress.clone();
    let Some((fee, sand)) = next.enhance_cost() else {
        return Quote::note("破晓已达 +100，太玄神光已现。");
    };
    let (goal, coins, grains, change) = if preview {
        let tier = usize::from(next.glow());
        let goal = (next.glow() + 1) * 5;
        let mut total = (0, 0);
        while next.enhancement < goal {
            let (coins, grains) = next.enhance_cost().unwrap();
            total.0 += coins;
            total.1 += grains;
            next.enhancement += 1;
        }
        (
            goal,
            total.0,
            total.1,
            Line::new("剑光", GLOW[tier], Tone::Jade),
        )
    } else {
        next.enhancement += 1;
        (
            next.enhancement,
            fee,
            sand,
            Line::new(
                "攻击",
                format!("{}  →  {}", p.progress.stats().attack, next.stats().attack),
                Tone::Jade,
            ),
        )
    };
    let owned = p.bag.count(Item::Sand);
    Quote::new(
        vec![
            Line::new(
                "破晓",
                format!("+{}  →  +{goal}", p.progress.enhancement),
                Tone::Gold,
            ),
            change,
            Line::new(
                "淬锋砂",
                format!("需要 {grains} 份     持有 {owned} 份"),
                if owned < grains {
                    Tone::Alert
                } else {
                    Tone::Paper
                },
            )
            .item(Item::Sand),
            Line::new(
                if preview { "累计需" } else { "所需金币" },
                format!("{coins} 金"),
                Tone::Gold,
            ),
        ],
        if preview {
            "下一档剑光所需的总用料，仅供预览。"
        } else {
            "每次提升一级，必定成功。"
        },
    )
}
