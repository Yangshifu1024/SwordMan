//! Dialogue stages one operation on a caller-owned profile. The caller checks
//! reachability, resolves travel destinations and publishes only a saved result.
use crate::{
    character::InnId,
    inventory::{CAPACITY, Item, Product},
    quests::{Npc, Quest},
    recall,
    save::Profile,
    scene::Region,
    settings::Settings,
};
use bevy::prelude::{ButtonInput, KeyCode};

mod quote;
use quote::Quote;
pub(crate) use quote::{Controls, Icon, Line, Offer, Screen, Tone};

const FARE: u64 = 12;

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Close,
    Mark(Region),
    Skills,
    Ferry,
    SouthGate,
    Save(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Claim(Quest),
    Bind,
    Rest,
    Skills,
    Respec,
    Enhance,
    Preview,
    Buy(Product),
    Sell,
    Mark(Region),
    Ferry,
    Rescue,
    SouthGate,
    Talk,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Dialogue {
    pub npc: Npc,
    returning: bool,
    selected: usize,
    detail: Option<Action>,
    quantity: usize,
    row: usize,
    selling: Vec<Item>,
    medicine: KeyCode,
    medicine_label: String,
    // Freeze the displayed terms until confirmed, including a "max" order.
    quote: Quote,
}

impl Dialogue {
    pub fn new(npc: Npc) -> Self {
        Self {
            npc,
            returning: false,
            selected: 0,
            detail: None,
            quantity: 0,
            row: 0,
            selling: Vec::new(),
            medicine: KeyCode::KeyQ,
            medicine_label: "Q".into(),
            quote: Quote::default(),
        }
    }

    pub fn return_ferry() -> Self {
        Self {
            returning: true,
            ..Self::new(Npc::Boatman)
        }
    }

    pub fn sync_keys(&mut self, settings: &Settings) {
        self.medicine = settings.extra[0];
        self.medicine_label = settings.key_label(8);
        if self.medicine_conflicts() {
            self.medicine_label.insert_str(0, "Shift + ");
        }
    }

    fn medicine_conflicts(&self) -> bool {
        use KeyCode::*;
        matches!(
            self.medicine,
            Enter | ArrowLeft | ArrowRight | ArrowUp | ArrowDown
        )
    }

    fn menu(&self, p: &Profile) -> Vec<Action> {
        use Action::*;
        use Product::*;
        use Region::*;
        if self.returning {
            return vec![Ferry];
        }
        let mut options = Vec::with_capacity(5);
        if let Some(q) = p.quests.ready(self.npc) {
            options.push(Claim(q));
        }
        match self.npc {
            Npc::Inn => options.extend([Bind, Rest, Buy(Cake)]),
            Npc::Clerk => {
                let regions = match p.progress.level {
                    0..=11 => [Chama, Pine],
                    12..=14 => [Pine, Chama],
                    15..=29 => [Pine, Reed],
                    30..=35 => [Reed, Gorge],
                    _ => [Gorge, Reed],
                };
                options.extend(regions.map(Mark));
            }
            Npc::Keeper | Npc::Granny => {}
            Npc::Coach => options.extend([Skills, Respec]),
            Npc::Smith => options.extend([Enhance, Preview, Buy(Tassel)]),
            Npc::Ink => {
                options.extend([Mark(Pine), Buy(FishSeal)]);
                if p.quests.pine_unlocked() {
                    options.push(Buy(PineSeal));
                }
            }
            Npc::Herbalist => options.extend([Buy(Jinchuang), Buy(SmallPill), Buy(LargePill)]),
            Npc::Trader => options.extend([Sell, Buy(TravelPack), Buy(JourneyPack)]),
            Npc::Boatman => options.push(Ferry),
            Npc::Driver => options.push(if p.quests.rescued() {
                SouthGate
            } else {
                Rescue
            }),
        }
        options.push(Talk);
        options
    }

    // Pointer selection shares the same key-driven validation as the keyboard.
    // Quantities use the preceding index so the forwarded right arrow selects
    // the clicked value and refreshes the frozen quote exactly once.
    pub fn select(&mut self, index: usize) {
        match self.detail {
            None => self.selected = index,
            Some(Action::Buy(product)) if !product.cosmetic() => {
                self.quantity = (index % 3 + 2) % 3
            }
            Some(Action::Sell) => self.row = index % Item::JUNK.len(),
            _ => {}
        }
    }

    fn talk(&self, p: &Profile) -> String {
        match self.npc {
            Npc::Inn => "没听见钟，我还当是天亮早了。\n昨儿南路来的车队没进城，车辙还在南门外。\n若在落铃驿见着马夫，替我捎个平安信。".into(),
            Npc::Clerk => "昨日鱼头朝南，今早却指着北闸。\n从这儿过双鱼桥，顺着河岸往南走，\n归帆埠还有条逆水而来的空船。".into(),
            Npc::Keeper => {
                let mut lines = "空船上那根钟槌，正是望水楼丢的。\n".to_owned();
                if p.quests.north_open() {
                    lines += "马铃与红绳都已核清，北闸已开。\n沿上游进沉砚峡，提防沉砚妖王。";
                } else {
                    lines += "水势反常，眼下不能放人过闸。\n";
                    if !p.quests.rescued() {
                        lines += "去南路落铃驿找马夫，他见过劫车的人。\n";
                    }
                    if !p.quests.pine_unlocked() {
                        lines += "缺松烟马铃的来历，去墨坊找岑墨生。\n";
                    }
                    if !p.quests.ferry_open() {
                        lines += "缺空船红绳的来历，去归帆埠找伍长篙。";
                    }
                }
                lines
            }
            Npc::Coach => "庭门在旁边，可独自练招，也可挑战守卫。\n重剑虽沉，挑起对手后仍能跃起追斩。".into(),
            Npc::Smith => "铜箍上两尾鱼，尾鳍还刻着细浪。\n这是我给望水楼打的，去找石伯核对吧。".into(),
            Npc::Granny => "井水一夜漫过了旧水印，怪得很。\n井西头挂渔网那户，正是失踪船家的住处。\n沿小巷踩上矮墙，再借一步就能上屋顶。".into(),
            Npc::Ink => "这枚墨印是南路商队的，货箱沾了松烟。\n出西门，沿炭窑和栈道进松烟岭。\n等供料恢复，我就能刻松烟山水印了。".into(),
            Npc::Herbalist => format!("药力过盛，溢出的气血留不住。\n米糕、金疮药和还丹共用三息间隔。\n挑好药后按 {}，就能设作随身常用。", self.medicine_label),
            Npc::Trader => "去白芦渡走东门最稳妥。\n等水路通了，归帆埠有船往返。".into(),
            Npc::Boatman => "这条船昨夜给南路商队运过货。\n船舱里只剩一根湿透的钟槌，缠着三道红绳。\n那种红绳，只有白芦渡人用。".into(),
            Npc::Driver if !p.quests.rescued() => "铁辕堵着路，先制服他，咱们再说。".into(),
            Npc::Driver => "他们把红绳往钟槌上缠了三道，说要送去白芦渡。\n你瞧，马铃上还沾了西岭的松烟。\n东渡、西岭，两条路你先走哪边都成。".into(),
        }
    }

    fn order_size(&self, p: &Profile, product: Product) -> u32 {
        match self.quantity {
            0 => 1,
            1 => 10,
            _ => p.bag.max_buy(product, p.quests.pine_unlocked()),
        }
    }

    pub fn input(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        staged: &mut Profile,
    ) -> Result<Effect, String> {
        use Action::*;
        use KeyCode::*;
        if keys.just_pressed(Escape) {
            return Ok(if self.detail.take().is_some() {
                Effect::None
            } else {
                Effect::Close
            });
        }
        let vertical = axis(keys, ArrowUp, ArrowDown);
        let horizontal = axis(keys, ArrowLeft, ArrowRight);
        let confirm = keys.just_pressed(Enter);
        let quick = keys.just_pressed(self.medicine)
            && (!self.medicine_conflicts() || keys.any_pressed([ShiftLeft, ShiftRight]));
        if !confirm && !quick && horizontal == 0 && vertical == 0 {
            return Ok(Effect::None);
        }
        let menu = self.menu(staged);
        let Some(action) = self.detail else {
            self.selected = wrap(self.selected, vertical, menu.len());
            if !confirm || vertical != 0 {
                return Ok(Effect::None);
            }
            let action = menu[self.selected];
            match action {
                Mark(r) => return Ok(Effect::Mark(r)),
                Skills => return Ok(Effect::Skills),
                Respec if staged.progress.spent() == 0 => return Err("尚未分配气功点".into()),
                Buy(product) if staged.bag.unlocked.contains(&product) => {
                    return Err("已拥有这款装饰".into());
                }
                _ => {}
            }
            self.detail = Some(action);
            self.quantity = 0;
            self.row = 0;
            self.selling = Item::JUNK
                .into_iter()
                .filter(|i| !staged.bag.locked.contains(i) && staged.bag.count(*i) > 0)
                .collect();
            self.quote = self.terms(action, staged);
            return Ok(Effect::None);
        };

        if !menu.contains(&action) {
            self.detail = None;
            return Err("服务有变，请重新选择".into());
        }
        if quick
            && let Buy(product) = action
            && let &[(item, 1)] = product.contents()
        {
            staged.bag.quick = item;
            return Ok(Effect::Save(format!("快捷药品已设为{}", item.name())));
        }
        if vertical != 0 || horizontal != 0 {
            match action {
                Buy(product) if !product.cosmetic() => {
                    self.quantity = wrap(self.quantity, horizontal, 3)
                }
                Sell => {
                    self.row = wrap(self.row, vertical, Item::JUNK.len());
                    let item = Item::JUNK[self.row];
                    if horizontal != 0
                        && !staged.bag.locked.contains(&item)
                        && staged.bag.count(item) > 0
                    {
                        if self.selling.contains(&item) {
                            self.selling.retain(|&i| i != item);
                        } else {
                            self.selling.push(item);
                        }
                    }
                }
                _ => {}
            }
            self.quote = self.terms(action, staged);
            return Ok(Effect::None);
        }

        if !confirm {
            return Ok(Effect::None);
        }
        let current = self.terms(action, staged);
        if self.quote != current {
            self.quote = current;
            return Err("报价已更新，请再次确认".into());
        }
        let result = match action {
            Claim(q) => {
                staged
                    .quests
                    .deliver(q, self.npc, &mut staged.progress, &mut staged.bag)?;
                Effect::Save(format!("{}    {}", q.name(), q.reward()))
            }
            Bind => {
                if staged.inn == InnId::RAIN {
                    return Err("已在此落脚".into());
                }
                recall::bind(&mut staged.inn, InnId::RAIN, true)?;
                Effect::Save("已登记听雨客栈".into())
            }
            Rest => {
                if staged.life <= 0 {
                    return Err("败北后无法歇脚".into());
                }
                let max = staged.progress.stats().max_life;
                if staged.life >= max {
                    return Err("气血已满".into());
                }
                staged.life = max;
                Effect::Save("气血已回满".into())
            }
            Respec => {
                let returned = staged
                    .progress
                    .respec(&mut staged.bag.gold, &mut staged.life)?;
                Effect::Save(format!("已返还 {returned} 点气功"))
            }
            Enhance => {
                staged.bag.enhance(&mut staged.progress)?;
                Effect::Save(format!("破晓已强化至 +{}", staged.progress.enhancement))
            }
            Buy(product) => {
                let qty = self.order_size(staged, product);
                staged
                    .bag
                    .buy(product, qty, staged.quests.pine_unlocked())?;
                Effect::Save(format!("购得 {} × {qty}", product.name()))
            }
            Sell => {
                let received = staged.bag.sell(&self.selling)?;
                Effect::Save(format!("出售杂物得 {received} 金"))
            }
            Ferry => {
                if !staged.quests.ferry_open() {
                    return Err("渡船尚未复航".into());
                }
                staged.bag.spend(FARE, &[])?;
                Effect::Ferry
            }
            Rescue => {
                staged.quests.rescue()?;
                staged.quests.refresh(staged.progress.level);
                Effect::Save("救出马夫    红绳指向白芦渡，马铃沾了松烟岭的烟灰".into())
            }
            SouthGate => Effect::SouthGate,
            Talk | Preview => Effect::None,
            Mark(_) | Skills => unreachable!("immediate actions never open a detail page"),
        };
        self.detail = None;
        Ok(result)
    }
}

fn axis(keys: &ButtonInput<KeyCode>, negative: KeyCode, positive: KeyCode) -> isize {
    isize::from(keys.just_pressed(positive)) - isize::from(keys.just_pressed(negative))
}

fn wrap(value: usize, delta: isize, count: usize) -> usize {
    (value as isize + delta).rem_euclid(count as isize) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Stack, wild::Kind};
    use KeyCode::*;
    use quote::forge;

    fn press(d: &mut Dialogue, p: &mut Profile, key: KeyCode) -> Result<Effect, String> {
        let mut keys = ButtonInput::default();
        keys.press(key);
        d.input(&keys, p)
    }

    fn key(d: &mut Dialogue, p: &mut Profile, key: KeyCode) {
        assert_eq!(press(d, p, key), Ok(Effect::None));
    }

    fn save(d: &mut Dialogue, p: &mut Profile) {
        assert!(matches!(press(d, p, Enter), Ok(Effect::Save(_))));
    }

    #[test]
    fn all_ten_services_have_bounded_menus_and_reusable_clues() {
        let mut p = Profile {
            name: "沈听澜".into(),
            ..Profile::default()
        };
        let before = p.clone();
        for npc in Npc::ALL {
            let mut d = Dialogue::new(npc);
            assert!(d.body(&p).contains(&p.name));
            assert!(d.body(&p).contains(npc.name()));
            assert!(d.body(&p).lines().count() <= 13);
            key(&mut d, &mut p, ArrowUp);
            for _ in 0..2 {
                key(&mut d, &mut p, Enter);
                assert!(d.body(&p).lines().count() <= 13);
                assert_eq!(d.detail, Some(Action::Talk));
                key(&mut d, &mut p, Escape);
            }
            assert_eq!(press(&mut d, &mut p, Escape), Ok(Effect::Close));
        }
        let mut clerk = Dialogue::new(Npc::Clerk);
        assert!(clerk.body(&p).contains("差 11 级"));
        assert_eq!(
            press(&mut clerk, &mut p, Enter),
            Ok(Effect::Mark(Region::Chama))
        );
        let mut coach = Dialogue::new(Npc::Coach);
        assert_eq!(press(&mut coach, &mut p, Enter), Ok(Effect::Skills));
        assert_eq!(p, before);
    }

    #[test]
    fn quest_is_first_and_canceling_or_confirming_keeps_the_inn_open() {
        let mut p = Profile {
            inn: InnId(2),
            life: 1,
            ..Profile::default()
        };
        p.bag.medicine_cd = 77;
        p.quests.refresh(1);
        for _ in 0..10 {
            p.quests.kill(Region::Chama, Kind::Wolf);
        }
        let mut d = Dialogue::new(Npc::Inn);
        key(&mut d, &mut p, Enter);
        assert!(d.body(&p).contains("古道狼患"));
        key(&mut d, &mut p, Escape);
        assert_eq!(p.bag.gold, 0);
        key(&mut d, &mut p, Enter);
        save(&mut d, &mut p);
        assert_eq!(p.bag.gold, 80);
        assert!(!d.body(&p).contains("交付委托"));
        key(&mut d, &mut p, Enter);
        assert!(d.body(&p).contains("测试客栈"));
        save(&mut d, &mut p);
        assert_eq!(p.inn, InnId::RAIN);
        key(&mut d, &mut p, Enter);
        assert!(press(&mut d, &mut p, Enter).is_err());
        key(&mut d, &mut p, Escape);
        key(&mut d, &mut p, ArrowDown);
        key(&mut d, &mut p, Enter);
        save(&mut d, &mut p);
        assert_eq!(p.life, p.progress.stats().max_life);
        assert_eq!((p.bag.medicine_cd, p.bag.gold), (77, 80));
        p.life = 0;
        key(&mut d, &mut p, Enter);
        assert!(press(&mut d, &mut p, Enter).is_err());
        assert_eq!(p.life, 0);
    }

    #[test]
    fn bundle_capacity_and_changed_quote_require_a_new_confirmation() {
        let mut p = Profile::default();
        p.bag.gold = 440;
        p.bag.slots = vec![Stack::new(Item::RareGear, 1); CAPACITY - 1];
        let mut d = Dialogue::new(Npc::Trader);
        key(&mut d, &mut p, ArrowDown);
        key(&mut d, &mut p, ArrowDown);
        key(&mut d, &mut p, Enter);
        assert!(d.body(&p).contains("远行药包"));
        let before = p.clone();
        assert!(press(&mut d, &mut p, Enter).is_err());
        assert_eq!(p, before);
        p.bag.slots.pop();
        assert!(press(&mut d, &mut p, Enter).unwrap_err().contains("报价"));
        assert_eq!(p.bag.gold, 440);
        save(&mut d, &mut p);
        key(&mut d, &mut p, Enter);
        assert_eq!(p.bag.gold, 220);
        assert_eq!(
            (p.bag.count(Item::Jinchuang), p.bag.count(Item::SmallPill)),
            (10, 5)
        );
    }

    #[test]
    fn healer_previews_overflow_and_quick_selection_does_not_consume_the_order() {
        let mut p = Profile::default();
        p.life = p.progress.stats().max_life - 7;
        p.bag.gold = 308;
        let mut d = Dialogue::new(Npc::Herbalist);
        key(&mut d, &mut p, ArrowDown);
        key(&mut d, &mut p, Enter);
        assert!(d.body(&p).contains("溢出 193"));
        assert!(matches!(press(&mut d, &mut p, KeyQ), Ok(Effect::Save(_))));
        assert_eq!(p.bag.quick, Item::SmallPill);
        assert_eq!(p.bag.gold, 308);
        key(&mut d, &mut p, ArrowRight);
        assert!(d.body(&p).contains("总额 280"));
        key(&mut d, &mut p, ArrowRight);
        assert!(d.body(&p).contains("最大 11"));
        save(&mut d, &mut p);
        assert_eq!((p.bag.gold, p.bag.count(Item::SmallPill)), (0, 11));
    }

    #[test]
    fn pointer_orders_use_the_selected_quote_and_still_require_confirmation() {
        let mut p = Profile::default();
        p.bag.gold = 308;
        let mut d = Dialogue::new(Npc::Herbalist);
        d.select(1);
        key(&mut d, &mut p, Enter);
        for (index, quantity) in [(2, 11), (1, 10), (0, 1), (1, 10)] {
            d.select(index);
            key(&mut d, &mut p, ArrowRight);
            assert_eq!(d.quote.quantity, quantity);
            assert_eq!(p.bag.gold, 308);
        }
        save(&mut d, &mut p);
        assert_eq!((p.bag.gold, p.bag.count(Item::SmallPill)), (28, 10));
    }

    #[test]
    fn pointer_sales_only_toggle_the_clicked_unlocked_row() {
        let mut p = Profile::default();
        p.bag
            .grant(0, &Item::JUNK.map(|i| Stack::new(i, 1)))
            .unwrap();
        p.bag.locked.insert(Item::Buckle);
        let mut d = Dialogue::new(Npc::Trader);
        d.select(0);
        key(&mut d, &mut p, Enter);
        for index in [1, 2] {
            d.select(index);
            key(&mut d, &mut p, ArrowRight);
            assert_eq!(p.bag.gold, 0);
        }
        save(&mut d, &mut p);
        assert_eq!(Item::JUNK.map(|i| p.bag.count(i)), [0, 1, 1]);
    }

    #[test]
    fn rebinding_medicine_keeps_both_purchase_and_selection_available() {
        let mut p = Profile::default();
        p.bag.gold = 28;
        let mut d = Dialogue::new(Npc::Herbalist);
        let mut settings = Settings::default();
        settings.extra[0] = Enter;
        d.sync_keys(&settings);
        key(&mut d, &mut p, ArrowDown);
        key(&mut d, &mut p, Enter);
        assert!(d.body(&p).contains("Shift + Enter"));
        key(&mut d, &mut p, KeyQ);
        assert_eq!(p.bag.quick, Item::Jinchuang);
        let mut keys = ButtonInput::default();
        keys.press(ShiftLeft);
        keys.press(Enter);
        assert!(matches!(d.input(&keys, &mut p), Ok(Effect::Save(_))));
        assert_eq!(p.bag.quick, Item::SmallPill);
        assert_eq!(p.bag.gold, 28);
        save(&mut d, &mut p);
        assert_eq!((p.bag.gold, p.bag.count(Item::SmallPill)), (0, 1));
    }

    #[test]
    fn junk_rows_respect_locks_and_the_selected_subtotal() {
        let mut p = Profile::default();
        p.bag
            .grant(
                0,
                &[
                    Stack::new(Item::Fang, 2),
                    Stack::new(Item::Arrow, 3),
                    Stack::new(Item::Buckle, 4),
                    Stack::new(Item::Sand, 1),
                ],
            )
            .unwrap();
        p.bag.locked.insert(Item::Buckle);
        let mut d = Dialogue::new(Npc::Trader);
        key(&mut d, &mut p, Enter);
        key(&mut d, &mut p, ArrowRight);
        key(&mut d, &mut p, ArrowUp);
        key(&mut d, &mut p, ArrowRight);
        assert!(d.body(&p).contains("共得 9 金"));
        save(&mut d, &mut p);
        assert_eq!(p.bag.gold, 9);
        assert_eq!(Item::JUNK.map(|i| p.bag.count(i)), [2, 0, 4]);
        assert_eq!(p.bag.count(Item::Sand), 1);
    }

    #[test]
    fn trainer_and_forge_charge_for_exactly_one_confirmed_step() {
        let mut p = Profile::default();
        p.progress.level = 2;
        p.progress.train(4).unwrap();
        p.life = p.progress.stats().max_life;
        p.bag.gold = 4;
        let mut d = Dialogue::new(Npc::Coach);
        key(&mut d, &mut p, ArrowDown);
        key(&mut d, &mut p, Enter);
        let before = p.clone();
        assert!(press(&mut d, &mut p, Enter).is_err());
        assert_eq!(p, before);
        p.bag.gold = 25;
        save(&mut d, &mut p);
        assert_eq!(p.life, p.progress.stats().max_life);
        assert_eq!((p.bag.gold, p.progress.spent()), (20, 0));
        assert!(press(&mut d, &mut p, Enter).is_err());
        let mut d = Dialogue::new(Npc::Smith);
        key(&mut d, &mut p, ArrowDown);
        key(&mut d, &mut p, Enter);
        assert!(d.body(&p).contains("累计需 300 金"));
        key(&mut d, &mut p, Enter);
        key(&mut d, &mut p, ArrowUp);
        key(&mut d, &mut p, Enter);
        assert!(press(&mut d, &mut p, Enter).is_err());
        assert_eq!((p.bag.gold, p.progress.enhancement), (20, 0));
        key(&mut d, &mut p, Escape);
        p.bag.grant(0, &[Stack::new(Item::Sand, 1)]).unwrap();
        key(&mut d, &mut p, Enter);
        save(&mut d, &mut p);
        assert_eq!((p.bag.gold, p.progress.enhancement), (0, 1));
        assert_eq!(p.bag.count(Item::Sand), 0);
        p.progress.enhancement = 99;
        assert!(
            forge(&p, true)
                .rows
                .iter()
                .any(|r| r.value.contains("太玄神光"))
        );
        p.progress.enhancement = 100;
        assert!(forge(&p, true).note.contains("已达 +100"));
    }

    #[test]
    fn driver_and_both_ferry_directions_obey_story_and_charge_only_on_staged_copy() {
        let mut p = Profile::default();
        p.progress.level = 15;
        p.quests.refresh(p.progress.level);
        p.bag.gold = 12;
        let mut d = Dialogue::new(Npc::Driver);
        key(&mut d, &mut p, Enter);
        assert!(press(&mut d, &mut p, Enter).is_err());
        p.quests.kill(Region::Chama, Kind::Iron);
        save(&mut d, &mut p);
        assert!(p.quests.rescued());
        key(&mut d, &mut p, Enter);
        assert_eq!(press(&mut d, &mut p, Enter), Ok(Effect::SouthGate));
        assert_eq!(p.bag.gold, 12);
        let mut d = Dialogue::new(Npc::Boatman);
        key(&mut d, &mut p, Enter);
        assert!(press(&mut d, &mut p, Enter).is_err());
        assert_eq!(p.bag.gold, 12);
        for _ in 0..8 {
            p.quests.kill(Region::Reed, Kind::Beast);
            p.quests.kill(Region::Pine, Kind::Beast);
        }
        let mut d = Dialogue::new(Npc::Boatman);
        key(&mut d, &mut p, Enter);
        save(&mut d, &mut p);
        let mut ink = Dialogue::new(Npc::Ink);
        assert!(!ink.body(&p).contains("松烟山水印"));
        key(&mut ink, &mut p, Enter);
        save(&mut ink, &mut p);
        assert!(ink.body(&p).contains("松烟山水印"));
        assert!(p.quests.north_open());

        p.bag.gold = 24;
        for mut ferry in [Dialogue::new(Npc::Boatman), Dialogue::return_ferry()] {
            let mut staged = p.clone();
            key(&mut ferry, &mut staged, Enter);
            assert_eq!(press(&mut ferry, &mut staged, Enter), Ok(Effect::Ferry));
            assert_eq!(p.bag.gold, staged.bag.gold + FARE);
            assert_eq!(staged.inn, p.inn);
            p = staged;
        }
        assert_eq!(p.bag.gold, 0);
        let mut d = Dialogue::return_ferry();
        key(&mut d, &mut p, Enter);
        assert!(press(&mut d, &mut p, Enter).is_err());
    }
}
