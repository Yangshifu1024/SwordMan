//! Local control adapter. Combat, travel, loot and medicine run on the ordinary
//! character systems. Only an explicit start creates an in-memory anchor.
#[cfg(not(headless))]
pub(crate) mod background;
mod hunt;
pub(crate) mod navigation;
#[cfg(not(headless))]
mod overlay;
#[cfg(not(headless))]
pub(crate) mod preview;
mod recommend;
use crate::{
    character::Character,
    enemy::MobId,
    input::{Actions, InputCursor, InputQueue, Travel},
    inventory::Bag,
    movement::Hero,
    progression::Progress,
    quests::{Npc, Quests},
    save::Session,
    scene::{Arenas, Region, Scene},
    services::Customer,
    town::Visit,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Resource, Default)]
pub(crate) struct Halt(pub bool);

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Stats {
    pub ticks: u64,
    pub kills: u64,
    pub xp: u64,
    pub gold: u64,
    pub sand: u64,
    pub spent: u64,
    pub doses: u64,
    pub trips: u64,
    pub deaths: u64,
}
impl Stats {
    fn total(self, b: Self) -> Self {
        macro_rules! add { ($($k:ident),*)=>{ Self { $($k:self.$k.saturating_add(b.$k)),* } } }
        add!(ticks, kills, xp, gold, sand, spent, doses, trips, deaths)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct History {
    radius: u8,
    limit: u32,
    manual_ticks: u64,
    total: Stats,
}
impl Default for History {
    fn default() -> Self {
        Self {
            radius: 16,
            limit: 10,
            manual_ticks: 0,
            total: default(),
        }
    }
}
impl History {
    pub fn valid(&self) -> bool {
        [10, 16, 24, 32].contains(&self.radius) && [5, 10, 20, 50].contains(&self.limit)
    }
    pub(crate) fn purchase(&mut self, cost: u64) {
        self.total.spent = self.total.spent.saturating_add(cost);
        self.total.trips = self.total.trips.saturating_add(1);
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
enum Phase {
    #[default]
    Hunt,
    Leave,
    Shop,
    Gate,
    Return,
}
const ROUTE_TIMEOUT: u64 = 90 * 60;

fn restock_error(reason: &str) -> &'static str {
    match reason {
        "金币不足" => "金币不足，已在药铺停机",
        "行囊已满" => "行囊已满，已在药铺停机",
        _ => "本城无此药，已停机",
    }
}

fn needs_restock(bag: &Bag) -> bool {
    bag.auto > 0 && bag.count(bag.quick) == 0
}

#[derive(Clone, Copy)]
struct Camp {
    region: Region,
    pos: Vec2,
}

#[derive(Component)]
pub(crate) struct Pilot {
    active: bool,
    pub radius: u8,
    pub limit: u32,
    pub stats: Stats,
    pub overflow: bool,
    prior: Stats,
    manual_ticks: u64,
    recent_input: u16,
    quarry: Option<(&'static str, u16)>,
    stage_start: u64,

    camp: Option<Camp>,
    phase: Phase,
    notice: &'static str,
    retreat: Option<&'static str>,
    route: Option<navigation::Route>,
    goal: Vec2,
    checkpoint: Vec2,
    blocked: u16,
    target: Option<MobId>,
    skip: Option<(MobId, u64)>,
    last_hit: u64,
}
impl Default for Pilot {
    fn default() -> Self {
        Self::from(History::default())
    }
}
impl From<History> for Pilot {
    fn from(h: History) -> Self {
        Self {
            active: false,
            radius: h.radius,
            limit: h.limit,
            stats: default(),
            overflow: false,
            prior: h.total,
            manual_ticks: h.manual_ticks,
            recent_input: 0,
            quarry: None,
            stage_start: 0,
            camp: None,
            phase: Phase::Hunt,
            notice: "尚未开启",
            retreat: None,
            route: None,
            goal: Vec2::ZERO,
            checkpoint: Vec2::ZERO,
            blocked: 0,
            target: None,
            skip: None,
            last_hit: 0,
        }
    }
}

impl Pilot {
    pub fn history(&self) -> History {
        History {
            radius: self.radius,
            limit: self.limit,
            manual_ticks: self.manual_ticks,
            total: self.prior.total(self.stats),
        }
    }
    pub(crate) fn manual_input(&mut self) {
        self.recent_input = 60 * 60;
    }
    pub(crate) fn restocked(&mut self, spent: u64, error: Option<&str>) {
        if self.active && self.phase == Phase::Shop {
            if let Some(reason) = error {
                self.stop(restock_error(reason));
            } else {
                self.stats.spent += spent;
                self.stats.trips += 1;
                self.switch(Phase::Gate);
            }
        }
    }
    pub fn enabled(&self) -> bool {
        self.active
    }
    pub fn status(&self) -> &'static str {
        self.notice
    }
    pub fn toggle(&mut self) {
        if self.active {
            self.stop("已手动停止");
        } else {
            *self = Self::from(self.history());
            self.active = true;
            self.notice = "准备巡猎";
        }
    }
    pub fn stop(&mut self, reason: &'static str) {
        self.active = false;
        self.notice = reason;
        self.camp = None;
        self.route = None;
        self.target = None;
        self.quarry = None;
    }
    fn switch(&mut self, phase: Phase) {
        // A new target can reset its local route, but it cannot extend a
        // stalled hunt indefinitely by alternating between blocked targets.
        if self.phase != phase {
            self.stage_start = self.stats.ticks;
        }
        self.phase = phase;
        self.route = None;
        self.blocked = 0;
        self.target = None;
        self.quarry = None;
    }
    fn leave(&mut self, reason: Option<&'static str>) {
        self.retreat = reason;
        self.switch(Phase::Leave);
        self.notice = if reason.is_some() {
            "撤回城内"
        } else {
            "缺药回城"
        };
    }
    fn defeated(&mut self) {
        self.stats.deaths += 1;
        self.stop("败北停机，等待复活");
    }
    fn pause(&mut self, why: &'static str, queue: &mut InputQueue, halt: &mut Halt) {
        self.stop(why);
        queue.paused = true;
        halt.0 = true;
    }
    pub(crate) fn save_failed(&mut self, queue: &mut InputQueue, halt: &mut Halt) {
        if self.enabled() {
            self.pause("存档异常，挂机暂停", queue, halt)
        }
    }
}

#[derive(SystemSet, Hash, Debug, Clone, Eq, PartialEq)]
pub(crate) struct AutoControl;

pub(crate) fn simulation(app: &mut App) {
    app.init_resource::<Halt>()
        .add_systems(
            FixedUpdate,
            control.in_set(AutoControl).before(crate::input::consume),
        )
        .add_systems(FixedUpdate, after_combat.after(crate::loot::settle));
}
#[cfg(not(headless))]
pub(crate) fn install(app: &mut App) {
    overlay::install(app);
}

fn after_combat(mut actor: Query<(&mut Pilot, &mut Hero)>) {
    for (mut pilot, mut hero) in &mut actor {
        if pilot.enabled() && hero.combat.life <= 0 {
            pilot.defeated();
            hero.release_input();
        }
    }
}

type ControlledActor<'a> = (
    &'a mut Pilot,
    &'a mut Character,
    &'a InputCursor,
    &'a mut Visit,
    &'a mut Hero,
    &'a mut Progress,
    &'a mut Quests,
    &'a mut Bag,
);

#[derive(Resource)]
pub(crate) struct SharedSimulation;

fn control(
    server: Option<Res<SharedSimulation>>,
    #[cfg(not(headless))] mut network: Option<ResMut<crate::multiplayer::Network>>,
    mut queue: ResMut<InputQueue>,
    mut halt: ResMut<Halt>,
    mut arenas: ResMut<Arenas>,
    mut session: Option<ResMut<Session>>,
    mut actor: Query<ControlledActor<'_>>,
) {
    for (mut bot, mut character, cursor, mut visit, mut hero, mut progress, mut quests, mut bag) in
        &mut actor
    {
        let mut drive = || {
            if !bot.active {
                if !queue.paused && !halt.0 && hero.combat.life > 0 && bot.recent_input > 0 {
                    bot.manual_ticks = bot.manual_ticks.saturating_add(1);
                    bot.recent_input -= 1;
                }
                return;
            }
            if session.as_ref().is_some_and(|s| s.error.is_some()) {
                bot.save_failed(&mut queue, &mut halt);
                hero.release_input();
                return;
            }
            if queue.paused || halt.0 {
                return;
            }
            if hero.combat.life <= 0 {
                bot.defeated();
                hero.release_input();
                return;
            }
            let scene = visit.scene;
            let pos = visit.position(&hero);
            if bot.camp.is_none() {
                let Scene::Field(region) = scene else {
                    bot.stop("请在野外开启");
                    return;
                };
                if hero.recall.ticks > 0
                    || navigation::protected(scene, pos, &arenas.get_mut(scene).mobs)
                {
                    bot.stop("请远离精英和机关再开启");
                    return;
                }
                bot.camp = Some(Camp { region, pos });
                bot.checkpoint = pos;
            }
            #[cfg(not(headless))]
            if network.as_deref().is_some_and(|net| net.restock_pending()) {
                return;
            }
            #[cfg(not(headless))]
            if network.is_some() {
                bot.stats.ticks += 1;
            }
            let camp = bot.camp.unwrap();
            let field = Scene::Field(camp.region);
            if scene != field && scene != camp.region.city() {
                bot.pause("场景已改变，挂机暂停", &mut queue, &mut halt);
                return;
            }
            if bot.overflow && bot.retreat.is_none() {
                if scene.is_city() {
                    bot.stop("行囊已满，已在城内停机");
                    hero.release_input();
                    return;
                }
                bot.leave(Some("行囊已满，已回城"));
            } else if bot.phase == Phase::Hunt && needs_restock(&bag) {
                bot.leave(None);
            }
            if bot.phase == Phase::Leave && scene.is_city() {
                if let Some(why) = bot.retreat {
                    bot.stop(why);
                    hero.release_input();
                    return;
                }
                bot.switch(Phase::Shop);
            }
            // Loot on the way out or a paused bag edit can remove the shortage.
            // Check again even on the tick that would otherwise commit the purchase.
            if bot.phase == Phase::Shop && !needs_restock(&bag) {
                bot.switch(Phase::Gate);
            }
            if bot.phase == Phase::Gate && scene == field {
                bot.switch(Phase::Return);
            }
            let mobs = &arenas.get_mut(scene).mobs;
            let mut actions = Actions::default();
            if bot.phase == Phase::Hunt {
                actions = bot.hunt(camp, pos, &hero, progress.level, mobs);
            } else {
                let (goal, notice) = match bot.phase {
                    Phase::Hunt => unreachable!(),
                    Phase::Leave => (camp.region.entry(), bot.notice),
                    Phase::Shop => (Npc::Herbalist.position(), "前往药铺"),
                    Phase::Gate => (camp.region.gate(), "返回城门"),
                    Phase::Return => (camp.pos, "返回练级点"),
                };
                bot.notice = notice;
                // A winding detour must not mask a loop forever, even if the actor
                // moves far enough each second to reset the local obstacle timer.
                let step = if bot.stats.ticks - bot.stage_start > ROUTE_TIMEOUT {
                    bot.blocked = 180;
                    None
                } else {
                    bot.steer(scene, pos, goal, 0.9, mobs)
                };
                match step {
                    None if bot.blocked < 180 => {}
                    None if scene.is_city() => bot.stop("道路受阻，已在城内停机"),
                    None if bot.phase == Phase::Return => bot.leave(Some("返回受阻，已回城")),
                    None => bot.pause("无法安全撤离，挂机暂停", &mut queue, &mut halt),
                    Some(direction) if direction != Vec2::ZERO => actions.direction = direction,
                    Some(_) => match bot.phase {
                        Phase::Leave | Phase::Gate => {
                            if bot.phase == Phase::Gate && scene.gate_at(pos) != Some(camp.region) {
                                bot.stop("无法找到原城门");
                            } else if bot.phase == Phase::Gate
                                && camp.region == Region::Gorge
                                && !quests.north_open()
                            {
                                bot.stop("北闸未开，已停机");
                            } else {
                                actions.travel = Some(Travel::Interact);
                            }
                        }
                        Phase::Return => {
                            bot.switch(Phase::Hunt);
                            bot.notice = "抵达练级点";
                        }
                        Phase::Shop => {
                            let mut customer = Customer {
                                character: &mut character,
                                hero: &mut hero,
                                visit: &mut visit,
                                progress: &mut progress,
                                quests: &mut quests,
                                bag: &mut bag,
                            };
                            #[cfg(not(headless))]
                            if let Some(net) = network.as_deref_mut() {
                                match customer.restock_order(customer.bag.quick, bot.limit) {
                                    Ok(order) => {
                                        net.restock(order, customer.bag.gold);
                                        bot.notice = "等待药铺确认";
                                    }
                                    Err(reason) => bot.stop(restock_error(&reason)),
                                }
                                queue.submit_auto(character.id, cursor, Actions::default());
                                return;
                            }
                            if server.is_some() {
                                let before = customer.bag.gold;
                                let bought = customer
                                    .restock_order(customer.bag.quick, bot.limit)
                                    .and_then(|order| {
                                        let ticket = customer.prepare(None, order);
                                        customer.execute(None, &mut arenas, &ticket)
                                    });
                                bot.restocked(
                                    before.saturating_sub(customer.bag.gold),
                                    bought.err().as_deref(),
                                );
                                return;
                            }
                            let Some(s) = session.as_deref_mut() else {
                                bot.save_failed(&mut queue, &mut halt);
                                hero.release_input();
                                return;
                            };
                            let before = customer.bag.gold;
                            match customer.restock(s, customer.bag.quick, bot.limit) {
                                Err(m) => bot.stop(restock_error(&m)),
                                Ok(ticket) => {
                                    match customer.buy_for_pilot(
                                        s,
                                        &mut arenas,
                                        &ticket,
                                        bot.history(),
                                    ) {
                                        Ok(_) => {
                                            bot.stats.spent += before - customer.bag.gold;
                                            bot.stats.trips += 1;
                                            bot.switch(Phase::Gate);
                                        }
                                        Err(error) => {
                                            s.error = Some(error);
                                            bot.save_failed(&mut queue, &mut halt);
                                        }
                                    }
                                }
                            }
                        }
                        Phase::Hunt => unreachable!(),
                    },
                }
            }
            if bot.active {
                queue.submit_auto(character.id, cursor, actions)
            } else {
                hero.release_input();
            }
        };
        drive();
        // A failed route can only pause its own character in a shared world.
        if server.is_some() && halt.0 {
            halt.0 = false;
            queue.paused = false;
        }
    }
}

#[cfg(not(headless))]
#[test]
fn save_preserves_preferences_and_totals_but_never_restarts_or_doubles_a_run() {
    let mut p = Pilot {
        radius: 32,
        limit: 5,
        manual_ticks: 125,
        ..default()
    };
    p.toggle();
    p.stats.ticks = 3600;
    p.stats.gold = 120;
    let save = p.history();
    let mut restored = Pilot::from(
        serde_json::from_slice::<History>(&serde_json::to_vec(&save).unwrap()).unwrap(),
    );
    assert!(!restored.enabled());
    assert_eq!((restored.radius, restored.limit), (32, 5));
    assert_eq!(restored.history(), save);
    restored.toggle();
    restored.stats.ticks += 42;
    restored.defeated();
    let after = restored.history();
    assert_eq!(after.manual_ticks, 125);
    assert_eq!(
        (after.total.ticks, after.total.gold, after.total.deaths),
        (3642, 120, 1)
    );
    assert!(!History { limit: 0, ..after }.valid());
}

#[cfg(not(headless))]
#[test]
fn connected_resupply_waits_for_a_receipt_without_opening_a_local_session() {
    use crate::{
        character::{CharacterId, WeaponId},
        multiplayer::Network,
    };
    let mut app = App::new();
    app.init_resource::<Network>()
        .init_resource::<InputQueue>()
        .init_resource::<Halt>()
        .init_resource::<Arenas>()
        .add_systems(Update, control);
    let mut bot = Pilot::default();
    bot.toggle();
    bot.phase = Phase::Shop;
    bot.camp = Some(Camp {
        region: Region::Chama,
        pos: Vec2::ZERO,
    });
    let bag = Bag {
        auto: 30,
        gold: 10000,
        ..default()
    };
    let id = app
        .world_mut()
        .spawn((
            Character::swordsman(CharacterId(1), "隼", WeaponId(1)),
            crate::character::LocalPlayer,
            bot,
            bag,
            Visit::start(),
            Hero::in_town(Npc::Herbalist.position()),
        ))
        .id();
    app.update();
    app.update();
    assert!(app.world().resource::<Network>().restock_pending());
    let e = app.world().entity(id);
    assert_eq!(e.get::<Bag>().unwrap().gold, 10000);
    assert_eq!(e.get::<Pilot>().unwrap().stats.trips, 0);
    let mut pilot = app.world_mut().get_mut::<Pilot>(id).unwrap();
    pilot.restocked(10, None);
    pilot.restocked(10, None);
    assert_eq!(pilot.phase, Phase::Gate);
    assert_eq!((pilot.stats.trips, pilot.stats.spent), (1, 10));
}
