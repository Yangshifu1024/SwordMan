//! Local transactions. A request is bound to the current character, scene
//! and save revision. The live components change only after a successful write.
use super::{Effect, FARE};
use crate::{
    character::{Character, CharacterId},
    inventory::{Bag, Item, Product, Stack},
    movement::Hero,
    progression::Progress,
    quests::{Npc, Quest, Quests},
    recall, residents,
    save::{Profile, Session},
    scene::{Arenas, City, Region, Scene},
    town::Visit,
};
use bevy::prelude::vec2;

#[cfg(all(test, not(headless)))]
mod tests;

pub(crate) fn snapshot(
    c: &Character,
    h: &Hero,
    v: &Visit,
    p: &Progress,
    b: &Bag,
    q: &Quests,
    session: Option<&Session>,
) -> Profile {
    let mut data = session.map_or_else(Profile::default, Session::snapshot);
    data.id = c.id;
    data.name = c.name.clone();
    data.inn = c.inn;
    data.school = c.school;
    data.weapon = c.weapon;
    data.life = h.combat.life.max(1);
    data.progress = p.clone();
    data.bag = b.clone();
    data.quests = q.clone();
    data.city = v.home();
    if v.in_town() && h.grounded && h.support_y.abs() < 0.15 {
        data.city = v.scene.home();
        data.safe = v.position(h).to_array();
    }
    data.region = if let Scene::Field(r) = v.scene {
        Some(r)
    } else {
        None
    };
    data
}

/// The menu and the transaction validator consult the same merchant catalogue.
pub(super) fn stock(npc: Npc, scene: Scene) -> &'static [Product] {
    use Product::*;
    match npc {
        Npc::Inn => &[Cake],
        Npc::Smith => &[Tassel],
        Npc::Ink => &[FishSeal, PineSeal],
        Npc::Herbalist if matches!(scene, Scene::Beiming | Scene::Tianque) => {
            &[Jinchuang, SmallPill, LargePill, JadePill, RevivePill]
        }
        Npc::Herbalist if scene == Scene::Chixia => &[Jinchuang, SmallPill, LargePill, JadePill],
        Npc::Herbalist => &[Jinchuang, SmallPill, LargePill],
        Npc::Trader => &[TravelPack, JourneyPack],
        _ => &[],
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Order {
    Buy(Product, u32),
    Quick(Product),
    Sell(Vec<Item>),
    Claim(Quest),
    Bind,
    Rest,
    Respec,
    Enhance,
    Ferry,
    Rescue,
    SouthGate,
    CoachRide(City),
    Train(usize),
    SellSupplies(Vec<Stack>),
}

impl Order {
    fn available(&self, npc: Npc, scene: Scene) -> bool {
        // The boatman at the crossing only operates the return ferry.
        if scene == Scene::Field(Region::Reed) {
            return npc == Npc::Boatman && *self == Self::Ferry;
        }
        match *self {
            Self::Buy(product, _) | Self::Quick(product) => stock(npc, scene).contains(&product),
            Self::Sell(_) | Self::SellSupplies(_) => npc == Npc::Trader,
            Self::Claim(q) => scene.is_city() && q.city() == scene.home() && npc == q.details().npc,
            Self::Bind | Self::Rest => npc == Npc::Inn,
            Self::Respec => npc == Npc::Coach,
            Self::Enhance => npc == Npc::Smith,
            Self::CoachRide(_) => npc == Npc::Clerk && scene.is_city(),
            Self::Ferry => npc == Npc::Boatman && scene == Scene::Town,
            Self::Rescue | Self::SouthGate => npc == Npc::Driver,
            Self::Train(_) => false,
        }
    }

    pub(super) fn apply(&self, p: &mut Profile) -> Result<Effect, String> {
        use Order::*;
        let text = match *self {
            Buy(product, count) => {
                p.bag.buy(product, count, p.quests.pine_unlocked())?;
                format!("购得 {} × {count}", product.name())
            }
            Quick(product) => {
                let &[(item, 1)] = product.contents() else {
                    return Err("请选择单份药品".into());
                };
                p.bag.quick = item;
                format!("快捷药品已设为{}", item.name())
            }
            Sell(ref selected) => {
                let received = p.bag.sell(selected)?;
                format!("出售物品获得 {received} 金")
            }
            SellSupplies(ref selected) => {
                let received = p.bag.sell_supplies(selected)?;
                format!("出售物品获得 {received} 金")
            }
            Claim(q) => {
                p.quests
                    .deliver_at(p.city, q, q.details().npc, &mut p.progress, &mut p.bag)?;
                format!("{}    {}", q.name(), q.reward())
            }
            Bind => {
                if p.inn == p.city.inn() {
                    return Err("已在此落脚".into());
                }
                recall::bind(&mut p.inn, p.city.inn(), true)?;
                format!("已登记{}", p.inn.destination().unwrap().0)
            }
            Rest => {
                if p.life <= 0 {
                    return Err("败北后无法歇脚".into());
                }
                let max = p.progress.stats().max_life;
                if p.life >= max {
                    return Err("气血已满".into());
                }
                p.life = max;
                "气血已回满".into()
            }
            Respec => {
                let returned = p.progress.respec(&mut p.bag.gold, &mut p.life)?;
                format!("已返还 {returned} 点气功")
            }
            Enhance => {
                p.bag.enhance(&mut p.progress)?;
                p.quests.note_enhancement(p.progress.enhancement);
                format!("{}已强化至 +{}", p.weapon.name(), p.progress.enhancement)
            }
            Ferry => {
                if !p.quests.ferry_open() {
                    return Err("渡船尚未复航".into());
                }
                p.bag.spend(FARE, &[])?;
                return Ok(Effect::Ferry);
            }
            Rescue => {
                p.quests.rescue()?;
                p.quests.refresh(p.progress.level);
                "救出马夫    红绳指向白芦渡，马铃沾了松烟岭的烟灰".into()
            }
            CoachRide(to) => {
                super::coach::Ride::check(p, to)?;
                p.city = to;
                p.quests.refresh_at(p.city, p.progress.level);
                p.safe = to.arrival().to_array();
                return Ok(Effect::CoachRide);
            }
            SouthGate => {
                if !p.quests.rescued() {
                    return Err("请先解救马夫".into());
                }
                return Ok(Effect::SouthGate);
            }
            Train(i) => {
                p.progress.train(i)?;
                format!("{}   修炼成功", p.school.definition().qigong[i])
            }
        };
        Ok(Effect::Save(text))
    }
}

pub(crate) struct Customer<'a> {
    pub character: &'a mut Character,
    pub hero: &'a mut Hero,
    pub visit: &'a mut Visit,
    pub progress: &'a mut Progress,
    pub bag: &'a mut Bag,
    pub quests: &'a mut Quests,
}

/// Retain this ticket across retries. Preparing a new one starts a separate
/// transaction. Only isolated simulations run without a persistent session.
#[derive(Debug)]
pub(crate) struct Ticket {
    actor: CharacterId,
    revision: Option<u64>,
    scene: Scene,
    order: Order,
}

impl Customer<'_> {
    pub fn snapshot(&self, session: Option<&Session>) -> Profile {
        snapshot(
            self.character,
            self.hero,
            self.visit,
            self.progress,
            self.bag,
            self.quests,
            session,
        )
    }

    pub fn prepare(&self, session: Option<&Session>, order: Order) -> Ticket {
        Ticket {
            actor: self.character.id,
            revision: session.map(Session::revision),
            scene: self.visit.scene,
            order,
        }
    }

    /// A resupply trip has a per-visit cap. A normal Buy order instead requires
    /// the exact requested quantity. No substitution, bundle or sale is allowed.
    pub fn restock(&self, session: &Session, medicine: Item, cap: u32) -> Result<Ticket, String> {
        Ok(self.prepare(Some(session), self.restock_order(medicine, cap)?))
    }
    pub fn restock_order(&self, medicine: Item, cap: u32) -> Result<Order, String> {
        let product = stock(Npc::Herbalist, self.visit.scene)
            .iter()
            .copied()
            .find(|product| product.contents() == [(medicine, 1)])
            .ok_or("药铺未出售该药品")?;
        if cap == 0 {
            return Err("购买数量无效".into());
        }
        let count = cap.min(self.bag.max_buy(product, self.quests.pine_unlocked()));
        if count == 0 {
            return Err(if self.bag.gold < product.price() {
                "金币不足"
            } else {
                "行囊已满"
            }
            .into());
        }
        Ok(Order::Buy(product, count))
    }

    pub fn execute(
        &mut self,
        session: Option<&mut Session>,
        arenas: &mut Arenas,
        ticket: &Ticket,
    ) -> Result<Effect, String> {
        self.commit_order(session, arenas, ticket, None)
    }
    pub fn buy_for_pilot(
        &mut self,
        s: &mut Session,
        arenas: &mut Arenas,
        ticket: &Ticket,
        history: crate::auto::History,
    ) -> Result<Effect, String> {
        self.commit_order(Some(s), arenas, ticket, Some(history))
    }
    fn commit_order(
        &mut self,
        mut session: Option<&mut Session>,
        arenas: &mut Arenas,
        ticket: &Ticket,
        auto: Option<crate::auto::History>,
    ) -> Result<Effect, String> {
        // 周期存档成功后修订号可能已变化，必须在核对交易凭据前收取结果。
        if let Some(s) = session.as_deref_mut()
            && let Err(error) = s.finish_checkpoint()
        {
            s.error = Some(error.clone());
            return Err(error);
        }
        if let Some(error) = session.as_deref().and_then(|s| s.error.as_ref()) {
            return Err(error.clone());
        }
        if self.character.id != ticket.actor
            || self.visit.scene != ticket.scene
            || ticket.revision != session.as_deref().map(Session::revision)
        {
            return Err("角色或存档已变更，请重新确认".into());
        }
        if self.hero.combat.life <= 0 {
            return Err("败北后无法办理".into());
        }
        if !matches!(ticket.order, Order::Train(_))
            && !residents::nearby(self.hero, self.visit)
                .is_some_and(|npc| ticket.order.available(npc, self.visit.scene))
        {
            return Err("请靠近办理此项服务的居民".into());
        }
        let mut staged = self.snapshot(session.as_deref());
        let mut effect = ticket.order.apply(&mut staged)?;
        if let Some(mut history) = auto {
            history.purchase(self.bag.gold - staged.bag.gold);
            staged.auto = history;
        }
        let destination = match effect {
            Effect::CoachRide => {
                let scene = staged.city.scene();
                let pos = staged.safe.into();
                if !crate::town::arrivals_clear(scene, pos) {
                    return Err("驿站道路不通".into());
                }
                Some((scene, Hero::in_city(scene, pos)))
            }
            Effect::Ferry if self.visit.in_town() => {
                let pos = vec2(5., 12.7);
                if !Region::Reed.walkable(pos) {
                    return Err("码头暂不可用".into());
                }
                staged.region = Some(Region::Reed);
                Some((Scene::Field(Region::Reed), Hero::field(Region::Reed, pos)))
            }
            Effect::Ferry | Effect::SouthGate => {
                let pos = if effect == Effect::Ferry {
                    vec2(48., 39.9)
                } else {
                    Region::Chama.gate()
                };
                staged.region = None;
                staged.safe = pos.to_array();
                Some((Scene::Town, Hero::in_town(pos)))
            }
            _ => None,
        };
        if let Some(s) = session {
            staged.leader_waits = arenas.leader_waits();
            s.write(staged.clone())?;
        }
        if let Effect::Save(message) = &mut effect
            && let Some(advanced) = self.character.level_notice(self.progress, &staged.progress)
        {
            message.push('\n');
            message.push_str(&advanced);
        }
        self.character.inn = staged.inn;
        self.hero.combat.life = staged.life;
        *self.bag = staged.bag;
        *self.progress = staged.progress;
        *self.quests = staged.quests;
        if let Some((scene, spawn)) = destination {
            arenas.get_mut(scene);
            self.visit.scene = scene;
            self.hero.relocate(spawn);
        }
        Ok(effect)
    }
}
