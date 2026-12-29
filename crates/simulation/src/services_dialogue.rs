#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sale {
    Junk,
    Supplies,
}

impl Sale {
    fn items(self) -> Vec<Item> {
        match self {
            Self::Junk => Item::JUNK.to_vec(),
            Self::Supplies => Item::MEDICINES.into_iter().chain([Item::Sand]).collect(),
        }
    }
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
    Sell(Sale),
    Mark(Region),
    Ferry,
    Rescue,
    SouthGate,
    CoachRide(coach::Ride),
    LockedCoach(crate::scene::City),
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
    amounts: [u32; Item::MEDICINES.len() + 1],
    typing: bool,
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
            amounts: [0; Item::MEDICINES.len() + 1],
            typing: false,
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
            Enter | NumpadEnter | ArrowLeft | ArrowRight | ArrowUp | ArrowDown
        )
    }

    fn menu(&self, p: &Profile) -> Vec<Action> {
        use Action::*;
        use Region::*;
        if self.returning {
            return vec![Ferry];
        }
        let mut options = Vec::with_capacity(6);
        let home = p.city == crate::scene::City::Qingmo;
        options.extend(p.quests.deliveries_at(p.city, self.npc).map(Claim));
        match self.npc {
            Npc::Inn => options.extend([Bind, Rest]),
            Npc::Clerk => {
                options.extend(coach::Ride::available(p).map(CoachRide));
                if home {
                    let regions = match p.progress.level {
                        0..=11 => [Chama, Pine],
                        12..=14 => [Pine, Chama],
                        15..=29 => [Pine, Reed],
                        _ if !p.quests.rescued() => [Chama, Pine],
                        _ if !p.quests.pine_unlocked() && p.quests.ferry_open() => [Pine, Reed],
                        _ if !p.quests.north_open() => [Reed, Pine],
                        30..=35 => [Reed, Gorge],
                        _ => [Gorge, Reed],
                    };
                    options.extend(regions.map(Mark));
                } else {
                    options.extend(p.city.scene().gates().map(Mark));
                }
                if let Some(to) = coach::Ride::next_locked(p) {
                    options.push(LockedCoach(to));
                }
            }
            Npc::Keeper | Npc::Granny => {}
            Npc::Coach => options.extend([Skills, Respec]),
            Npc::Smith => options.extend([Enhance, Preview]),
            Npc::Ink | Npc::Boatman if !home => {}
            Npc::Ink => options.push(Mark(Pine)),
            Npc::Herbalist => {}
            Npc::Trader => options.push(Sell(Sale::Junk)),
            Npc::Boatman => options.push(Ferry),
            Npc::Driver => options.push(if p.quests.rescued() {
                SouthGate
            } else {
                Rescue
            }),
        }
        options.extend(
            transaction::stock(self.npc, p.city.scene())
                .iter()
                .copied()
                .filter(|product| *product != Product::PineSeal || p.quests.pine_unlocked())
                .map(Buy),
        );
        if self.npc == Npc::Trader {
            options.push(Sell(Sale::Supplies));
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
            Some(Action::Sell(sale)) => {
                self.row = index % sale.items().len();
                self.typing = false;
            }
            _ => {}
        }
    }

    fn supply_order(&self) -> Vec<crate::inventory::Stack> {
        Sale::Supplies
            .items()
            .into_iter()
            .zip(self.amounts)
            .filter(|&(_, count)| count > 0)
            .map(|(item, count)| crate::inventory::Stack::new(item, count))
            .collect()
    }

    fn edit_supplies(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        p: &Profile,
        vertical: isize,
        horizontal: isize,
        confirm: bool,
    ) -> bool {
        use KeyCode::*;
        let digit = [
            Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        ]
        .into_iter()
        .zip([
            Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8,
            Numpad9,
        ])
        .position(|(a, b)| keys.any_just_pressed([a, b]));
        let editing = vertical != 0
            || horizontal != 0
            || digit.is_some()
            || keys.any_just_pressed([Home, End, Delete, Backspace]);
        if !editing && !confirm {
            return false;
        }

        self.row = wrap(self.row, vertical, self.amounts.len());
        // 库存减少或锁定时收紧上限。新增库存不扩大之前确认的数量。
        for (i, item) in Sale::Supplies.items().into_iter().enumerate() {
            let max = if p.bag.locked.contains(&item) {
                0
            } else {
                p.bag.count(item)
            };
            let amount = &mut self.amounts[i];
            if i == self.row && editing {
                let step = if keys.any_pressed([ShiftLeft, ShiftRight]) {
                    10
                } else {
                    1
                };
                if let Some(n) = digit {
                    let prefix = if self.typing && vertical == 0 {
                        *amount
                    } else {
                        0
                    };
                    *amount = prefix * 10 + n as u32;
                } else if keys.just_pressed(Backspace) {
                    *amount /= 10;
                } else if keys.just_pressed(End) {
                    *amount = max;
                } else if keys.any_just_pressed([Home, Delete]) {
                    *amount = 0;
                } else {
                    *amount = amount.saturating_add_signed(horizontal as i32 * step);
                }
            }
            *amount = (*amount).min(max);
        }
        self.typing = digit.is_some() || keys.just_pressed(Backspace);
        editing
    }

    fn order_size(&self, p: &Profile, product: Product) -> u32 {
        match self.quantity {
            0 => 1,
            1 => 10,
            _ => p.bag.max_buy(product, p.quests.pine_unlocked()),
        }
    }

    pub(crate) fn dispatch(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        staged: &Profile,
        confirm_order: impl FnOnce(Order) -> Result<Effect, String>,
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
        let confirm = keys.any_just_pressed([Enter, NumpadEnter]);
        let quick = keys.just_pressed(self.medicine)
            && (!self.medicine_conflicts() || keys.any_pressed([ShiftLeft, ShiftRight]));
        if self.detail == Some(Sell(Sale::Supplies))
            && self.edit_supplies(keys, staged, vertical, horizontal, confirm)
        {
            self.quote = self.terms(Sell(Sale::Supplies), staged);
            return Ok(Effect::None);
        }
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
                LockedCoach(to) => {
                    let req = staged.city.coach_level().max(to.coach_level());
                    return Err(format!(
                        "需达 Lv.{req} 方可乘驿车前往{}（还差 {} 级）",
                        to.name(),
                        req.saturating_sub(staged.progress.level)
                    ));
                }
                Respec if staged.progress.spent() == 0 => return Err("尚未分配气功点".into()),
                Buy(product) if staged.bag.unlocked.contains(&product) => {
                    return Err("已拥有这款装饰".into());
                }
                _ => {}
            }
            self.detail = Some(action);
            self.quantity = 0;
            self.row = 0;
            self.amounts.fill(0);
            self.typing = false;
            self.selling.clear();
            if action == Sell(Sale::Supplies) {
                self.row = Sale::Supplies
                    .items()
                    .iter()
                    .position(|i| !staged.bag.locked.contains(i) && staged.bag.count(*i) > 0)
                    .unwrap_or(0);
            } else if action == Sell(Sale::Junk) {
                self.selling.extend(
                    Item::JUNK
                        .into_iter()
                        .filter(|i| !staged.bag.locked.contains(i) && staged.bag.count(*i) > 0),
                );
            }
            self.quote = self.terms(action, staged);
            return Ok(Effect::None);
        };

        if !menu.contains(&action) {
            self.detail = None;
            return Err("服务有变，请重新选择".into());
        }
        if quick
            && let Buy(product) = action
            && matches!(product.contents(), [(_, 1)])
        {
            return confirm_order(Order::Quick(product));
        }
        if vertical != 0 || horizontal != 0 {
            match action {
                Buy(product) if !product.cosmetic() => {
                    self.quantity = wrap(self.quantity, horizontal, 3)
                }
                Sell(Sale::Junk) => {
                    let items = Item::JUNK;
                    self.row = wrap(self.row, vertical, items.len());
                    let item = items[self.row];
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
        let order = match action {
            Claim(q) => Order::Claim(q),
            Bind => Order::Bind,
            Rest => Order::Rest,
            Respec => Order::Respec,
            Enhance => Order::Enhance,
            Buy(product) => Order::Buy(product, self.order_size(staged, product)),
            Sell(Sale::Junk) => Order::Sell(self.selling.clone()),
            Sell(Sale::Supplies) => Order::SellSupplies(self.supply_order()),
            Ferry => Order::Ferry,
            Rescue => Order::Rescue,
            CoachRide(ride) => Order::CoachRide(ride.to),
            SouthGate => Order::SouthGate,
            Talk | Preview => {
                self.detail = None;
                return Ok(Effect::None);
            }
            Mark(_) | Skills | LockedCoach(_) => {
                unreachable!("immediate actions never open a detail page")
            }
        };
        let result = confirm_order(order)?;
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
