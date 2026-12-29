//! Lv.50 -> 100 from the same M10 sword, purse, sand and training allocation.
//! Start with empty medicine slots, zero surplus XP and no chapter-one claims.
//! Omit walking between city service desks and gates, menu time, loading and
//! rendering. Every field metre, recall, resurrection, kill and pickup runs
//! through ordinary 60 Hz commands. Every transaction is saved and reloaded.
use super::*;
use crate::{
    character::{Character, CharacterId, LocalPlayer, WeaponId},
    enemy::MobId,
    input::{Actions, InputQueue, PlayerCommand, SlotInput, Travel},
    inventory::{Bag, EnemyRank, Item, MEDICINE_TICKS, Product, Stack},
    progression::{MAX_RANK, Progress},
    quests::{Npc, Quest, Quests, Stage},
    residents,
    save::{Profile, Session},
    scene::{City::Chixia, Region, Scene},
    services::{Customer, Order},
    terrain,
    town::Visit,
    wild::Kind,
};
use std::{collections::HashSet, time::Instant};

const ACTOR: CharacterId = CharacterId(1);
const GOLD: u64 = 18_594;
const SAND: u32 = 121;
const SECOND: u32 = 60;
const MINUTE: u32 = 60 * SECOND;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Hunt,
    // Four-chapter baseline takes the ordinary loop and skips the gate boss.
    Bypass,
    Mixed,
    Smoke,
}

pub(super) fn progress(app: &App) -> &Progress {
    app.world().get::<Progress>(local_entity(app)).unwrap()
}
pub(super) fn quests(app: &App) -> &Quests {
    app.world().get::<Quests>(local_entity(app)).unwrap()
}
pub(super) fn bag(app: &App) -> &Bag {
    app.world().get::<Bag>(local_entity(app)).unwrap()
}

fn setup(full_updates: bool) -> App {
    let p = Progress {
        level: 50,
        enhancement: 46,
        qigong: [20, 0, 0, 0, 0, 0, 3, 0, 16, 0, 0, 0, 0, 0, 20, 0],
        ..default()
    };
    loaded(full_updates, p, GOLD, SAND)
}

pub(super) fn loaded(full_updates: bool, p: Progress, gold: u64, sand: u32) -> App {
    let mut app = simulation();
    if !full_updates {
        app.edit_schedule(FixedUpdate, |s| {
            s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
        });
    }
    app.add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    p.validate().unwrap();
    let mut h = Hero::in_town(town::SPAWN);
    h.combat.life = p.stats().max_life;
    let b = Bag {
        gold,
        slots: vec![Stack::new(Item::Sand, sand)],
        auto: 50,
        ..default()
    };
    app.world_mut().spawn((
        LocalPlayer,
        Character::swordsman(ACTOR, "隼", WeaponId(1)),
        h,
        p,
        b,
        Visit::start(),
    ));
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    app
}

// City relocations retain life, cooldowns and tick. Training can be ordered
// from the field and never changes the hero's position.
pub(super) fn order(app: &mut App, s: &mut Session, npc: Option<Npc>, order: Order) {
    let actor = local_entity(app);
    app.world_mut()
        .resource_scope(|world, mut arenas: Mut<Arenas>| {
            let mut query = world.query::<(
                &mut Character,
                &mut Hero,
                &mut Visit,
                &mut Progress,
                &mut Bag,
                &mut Quests,
            )>();
            let (mut character, mut hero, mut visit, mut progress, mut bag, mut quests) =
                query.get_mut(world, actor).unwrap();
            if let Some(npc) = npc {
                assert!(visit.in_town());
                hero.relocate(Hero::in_city(visit.scene, npc.position()));
                assert_eq!(residents::nearby(&hero, &visit), Some(npc));
            } else {
                assert!(matches!(order, Order::Train(_)));
            }
            let mut c = Customer {
                character: &mut character,
                hero: &mut hero,
                visit: &mut visit,
                progress: &mut progress,
                bag: &mut bag,
                quests: &mut quests,
            };
            let ticket = c.prepare(Some(s), order);
            let revision = s.revision();
            c.execute(Some(s), &mut arenas, &ticket)
                .unwrap_or_else(|e| panic!("{ticket:?}: {e}"));
            let staged = s.snapshot();
            s.reload();
            assert_eq!(s.error, None);
            assert_eq!(s.revision(), revision + 1);
            assert_eq!(s.snapshot(), staged);
            let mut live = c.snapshot(Some(s));
            // Converting a city-local coordinate to world space and back
            // can lose a few ulps at Chixia's origin, x=768.
            assert!(Vec2::from(live.safe).distance(staged.safe.into()) < 0.001);
            live.safe = staged.safe;
            assert_eq!(live, staged);
        });
}

fn train(app: &mut App, s: &mut Session) {
    while progress(app).points() > 0 && hero(app).combat.life > 0 {
        let i = [8, 13, 12, 5, 1, 3]
            .into_iter()
            .find(|&i| progress(app).qigong[i] < MAX_RANK)
            .unwrap();
        order(app, s, None, Order::Train(i));
    }
}

pub(super) fn act(travel: Travel) -> Actions {
    Actions {
        travel: Some(travel),
        ..default()
    }
}

fn desired(app: &App, route: Route) -> Region {
    let lv = progress(app).level;
    let pending = |q| route == Route::Mixed && quests(app).stage(q, lv) != Stage::Done;
    if lv < 65 || pending(Quest::WaterMap) {
        Region::Canyon
    } else if lv < 80 || pending(Quest::Oasis) {
        Region::Dunes
    } else {
        Region::Sun
    }
}

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
struct Account {
    opening_xp: u64,
    opening_gold: u64,
    opening_sand: u32,
    opening_drugs: [u32; 2],
    xp: [u64; 4],
    kills: [u32; 4],
    claims: u32,
    task_xp: u64,
    task_gold: u64,
    sale: u64,
    smith: u64,
    spent_sand: u32,
    gifted_sand: u32,
    pharmacy: u64,
    purchased: [u32; 2],
    gifted: [u32; 2],
    used: [u32; 2],
    deaths: u32,
    returns: u32,
    rest: u32,
    field: [u32; 3],
}

fn medicine_slot(i: Item) -> usize {
    match i {
        Item::LargePill => 0,
        Item::JadePill => 1,
        _ => panic!("unexpected second chapter medicine {i:?}"),
    }
}

impl Account {
    fn audit(
        &mut self,
        app: &App,
        seen: &mut HashSet<MobId>,
        before: Scene,
        hp: i32,
        level: u16,
    ) -> bool {
        let scene = visit(app).scene;
        self.returns += u32::from(matches!(before, Scene::Field(_)) && scene == Scene::Chixia);
        self.deaths += u32::from(hp > 0 && hero(app).combat.life == 0);
        let b = bag(app);
        if b.medicine_cd == MEDICINE_TICKS {
            self.used[medicine_slot(b.quick)] += 1;
        }
        let Scene::Field(r) = scene else { return false };
        let map = match r {
            Region::Canyon => 0,
            Region::Dunes => 1,
            Region::Sun => 2,
            _ => unreachable!(),
        };
        self.field[map] += 1;
        let mut credit = false;
        for m in mobs(app).iter().filter(|m| m.hp == 0 && m.fallen == 20) {
            if !seen.insert(m.id()) {
                continue;
            }
            let rank = m.kind.rank();
            let i = match rank {
                EnemyRank::Normal => 0,
                EnemyRank::Enhanced => 1,
                EnemyRank::Elite | EnemyRank::Leader => 2,
                EnemyRank::Boss => 3,
            };
            if crate::balance::field_rewards_allowed(level, m.level) {
                self.xp[i] += rank.experience(m.level);
            }
            self.kills[i] += 1;
            credit = true;
        }
        credit
    }

    fn claim(&mut self, app: &mut App, s: &mut Session, route: Route, tick: u32) {
        if matches!(route, Route::Hunt | Route::Bypass) {
            return;
        }
        for task in Quest::at(Chixia) {
            let d = task.details();
            if quests(app).ready_at(Chixia, d.npc) != Some(task) {
                continue;
            }
            let before = bag(app).gold;
            order(app, s, Some(d.npc), Order::Claim(task));
            assert_eq!(quests(app).stage(task, progress(app).level), Stage::Done);
            assert_eq!(bag(app).gold, before + d.gold);
            self.claims += 1;
            self.task_xp += d.xp;
            self.task_gold += d.gold;
            if d.goods.item == Item::Sand {
                self.gifted_sand += d.goods.count;
            } else {
                self.gifted[medicine_slot(d.goods.item)] += d.goods.count;
            }
            println!(
                "sun-claim {route:?} tick={tick} task={task:?} xp={} gold={} level={}",
                d.xp,
                d.gold,
                progress(app).level
            );
        }
    }

    fn supplies(&mut self, app: &mut App, s: &mut Session) {
        assert_eq!(visit(app).scene, Scene::Chixia);
        let sale = bag(app).sale_value(&Item::JUNK);
        if sale > 0 {
            order(app, s, Some(Npc::Trader), Order::Sell(Item::JUNK.to_vec()));
            self.sale += sale;
        }
        if hero(app).combat.life < progress(app).stats().max_life {
            order(app, s, Some(Npc::Inn), Order::Rest);
            self.rest += 1;
        }
        let item = if progress(app).level < 80 {
            Item::LargePill
        } else {
            Item::JadePill
        };
        let index = medicine_slot(item);
        let product = Product::ALL
            .into_iter()
            .find(|p| p.contents() == [(item, 1)])
            .unwrap();
        let target: u32 = if index == 0 { 10 } else { 5 };
        // Exercise each pharmacy tier once, then only refill a real shortage.
        let amount = if self.purchased[index] == 0 {
            target
        } else {
            target.saturating_sub(bag(app).count(item))
        };
        if amount > 0 {
            let amount = amount.min(bag(app).max_buy(product, false));
            assert!(
                amount > 0,
                "out of funds or space at Lv.{}",
                progress(app).level
            );
            order(app, s, Some(Npc::Herbalist), Order::Buy(product, amount));
            self.pharmacy += product.price() * u64::from(amount);
            self.purchased[index] += amount;
        }
        if bag(app).quick != item {
            order(app, s, Some(Npc::Herbalist), Order::Quick(product));
        }
        while let Some((fee, sand)) = progress(app).enhance_cost() {
            // Retain travel money for the second pharmacy.
            if bag(app).gold < fee + 2400 || bag(app).count(Item::Sand) < sand {
                break;
            }
            order(app, s, Some(Npc::Smith), Order::Enhance);
            self.smith += fee;
            self.spent_sand += sand;
        }
    }

    fn done(&self, app: &App, route: Route) -> bool {
        match route {
            Route::Smoke => self.kills[0] >= 6,
            Route::Bypass => progress(app).level >= 100,
            Route::Hunt => progress(app).level >= 100 && self.kills[3] > 0,
            Route::Mixed => progress(app).level >= 100 && quests(app).water_restored(),
        }
    }

    fn returning(&self, app: &App, r: Region, route: Route) -> bool {
        if self.done(app, route) || desired(app, route) != r {
            return true;
        }
        if bag(app).count(bag(app).quick) == 0
            && hero(app).combat.life * 2 < progress(app).stats().max_life
        {
            return true;
        }
        route == Route::Mixed && quests(app).destination_at(Chixia).is_some()
    }

    fn report(&self, app: &App, route: Route, tick: u32, previous: u32, wall: f32) {
        let p = progress(app);
        let b = bag(app);
        let earned = (50..p.level)
            .map(|level| Progress { level, ..default() }.needed())
            .sum::<u64>()
            + p.xp
            - self.opening_xp;
        assert_eq!(earned, self.xp.iter().sum::<u64>() + self.task_xp);
        let looted_gold =
            b.gold + self.smith + self.pharmacy - self.opening_gold - self.task_gold - self.sale;
        let looted_sand =
            b.count(Item::Sand) + self.spent_sand - self.opening_sand - self.gifted_sand;
        let held = [b.count(Item::LargePill), b.count(Item::JadePill)];
        let picked: [u32; 2] = std::array::from_fn(|i| {
            held[i] + self.used[i] - self.purchased[i] - self.gifted[i] - self.opening_drugs[i]
        });
        let seconds = tick as f64 / SECOND as f64;
        let segment = (tick - previous) as f64 / SECOND as f64;
        println!(
            "sun {route:?} tick={tick} seconds={seconds:.2} segment={segment:.2} wall={wall:.1} level={} xp={earned} kills={:?} combat={:?} task_xp={} claims={} gold={} looted={looted_gold} sales={} gifts={} smith={} drugs={} sand={} sand_looted={looted_sand} sand_spent={} held={held:?} meds_looted={picked:?} bought={:?} gifted={:?} used={:?} deaths={} returns={} rests={} region_ticks={:?} weapon={} qigong={:?}",
            p.level,
            self.kills,
            self.xp,
            self.task_xp,
            self.claims,
            b.gold,
            self.sale,
            self.task_gold,
            self.smith,
            self.pharmacy,
            b.count(Item::Sand),
            self.spent_sand,
            self.purchased,
            self.gifted,
            self.used,
            self.deaths,
            self.returns,
            self.rest,
            self.field,
            p.enhancement,
            p.qigong
        );
    }
}

#[derive(Default)]
struct Patrol {
    next: usize,
    back: bool,
    level: u16,
    first: usize,
    last: usize,
    skip_boss: bool,
    since: u32,
}

impl Patrol {
    fn steer(&mut self, r: Region, level: u16, skip_boss: bool, local: Vec2, tick: u32) -> Actions {
        let road = terrain::routes(r)[0].0;
        if self.level != level || self.skip_boss != skip_boss {
            let band = match r {
                Region::Canyon if level < 56 => 51..=53,
                Region::Canyon => 53..=64,
                Region::Dunes if level < 73 => 65..=72,
                Region::Dunes => 72..=81,
                Region::Sun if level < 88 => 80..=87,
                Region::Sun if level < 95 => 87..=94,
                Region::Sun if level >= 99 && !skip_boss => 94..=100,
                Region::Sun => 90..=98,
                _ => unreachable!(),
            };
            (self.first, self.last) = regions::camp_span(r, band);
            self.level = level;
            self.skip_boss = skip_boss;
        }
        let mut d = road[self.next] - local;
        if d.length_squared() < 1.5 * 1.5 {
            if self.next >= self.last {
                self.back = true;
            } else if self.next <= self.first {
                self.back = false;
            }
            self.next = if self.back {
                self.next - 1
            } else {
                self.next + 1
            };
            self.since = tick;
            d = road[self.next] - local;
        }
        let elapsed = tick - self.since;
        Actions {
            direction: d.normalize_or_zero().round(),
            jump: elapsed > 8 * SECOND && elapsed.is_multiple_of(SECOND),
            ..default()
        }
    }

    fn hunt(
        &mut self,
        app: &App,
        r: Region,
        route: Route,
        tick: u32,
        account: &Account,
    ) -> Actions {
        let h = hero(app);
        if h.combat.life == 0 {
            return act(Travel::Interact);
        }
        if h.recall.ticks > 0 {
            return Actions::default();
        }
        let p = feet(app);
        let local = (p - r.origin()).xz();
        let mut uphill = false;
        let target = mobs(app)
            .iter()
            .filter(|m| m.hp > 0)
            .filter_map(|m| {
                let d = m.pos - p;
                if d.xz().length_squared() >= 8.9 * 8.9 || !r.clear_line(local, local + d.xz()) {
                    return None;
                }
                // The tower has two ramps. Follow the main path up the ramp
                // before turning to the nearest sentry on the deck.
                if m.kind == Kind::CliffDart && terrain::height(r, local) < 1.06 {
                    uphill = true;
                    return None;
                }
                Some((m, d.xz()))
            })
            .min_by(|a, b| a.1.length_squared().total_cmp(&b.1.length_squared()));
        if let Some((m, d)) = target {
            self.since = tick;
            return attack(h, m, d);
        }
        if !uphill && account.returning(app, r, route) {
            return act(Travel::ReturnToInn);
        }
        self.steer(
            r,
            progress(app).level,
            route == Route::Bypass || account.kills[3] > 0,
            local,
            tick,
        )
    }
}

pub(super) fn attack(h: &Hero, m: &Demon, d: Vec2) -> Actions {
    if m.kind.is_boss() && m.windup > 0 && m.windup < 19 && m.line_width().is_some() {
        return Actions {
            direction: m.face.perp().round(),
            ..default()
        };
    }
    let mut a = Actions {
        direction: d.normalize_or_zero().round(),
        ..default()
    };
    if d.length_squared() < 3.1 * 3.1 && h.combat.cooldown[1] == 0 && h.combat.swing.is_none() {
        if h.grounded {
            a.jump = true;
        } else {
            a.slots[1] = SlotInput {
                pressed: true,
                held: true,
            };
        }
    } else if d.length_squared() < 2.2 * 2.2 {
        a.slots[0].held = true;
    }
    a
}

pub(super) fn step(app: &mut App, tick: u32, actions: Actions, full_updates: bool) {
    app.world_mut()
        .resource_mut::<InputQueue>()
        .submit(PlayerCommand {
            actor: ACTOR,
            sequence: tick.into(),
            actions,
        });
    if full_updates {
        app.update();
    } else {
        let mut clock = app.world_mut().resource_mut::<Time<Fixed>>();
        let dt = clock.timestep();
        clock.advance_by(dt);
        app.world_mut().run_schedule(FixedUpdate);
    }
}

fn finish(app: &App, s: &mut Session, route: Route, account: Account, continuous: bool) -> Profile {
    let id = local_entity(app);
    let saved = crate::services::snapshot(
        app.world().get::<Character>(id).unwrap(),
        hero(app),
        visit(app),
        progress(app),
        bag(app),
        quests(app),
        Some(s),
    );
    s.write(saved.clone()).unwrap();
    s.reload();
    assert_eq!(s.error, None);
    assert_eq!(s.snapshot(), saved);
    assert_eq!(saved.city, Chixia);
    assert_eq!(saved.inn, Chixia.inn());
    assert!(saved.region.is_none());
    let p = &saved.progress;
    let q = &saved.quests;
    assert_eq!(p.points(), 0);
    assert!(
        Quest::ALL
            .iter()
            .all(|&task| (q.stage(task, p.level) == Stage::Done)
                == (continuous && route == Route::Mixed))
    );
    if route == Route::Smoke {
        assert_eq!(account.claims, 1);
    } else {
        assert!(p.level >= 100);
        assert_eq!(account.kills[3], u32::from(route != Route::Bypass));
        assert!(account.field.iter().all(|t| *t > 0));
        assert!(account.purchased.iter().all(|n| *n > 0));
        let mixed = route == Route::Mixed;
        assert_eq!(q.water_restored(), mixed);
        if mixed {
            assert!(
                [
                    Quest::Letter,
                    Quest::Cart,
                    Quest::WaterMap,
                    Quest::Oasis,
                    Quest::Sluice,
                    Quest::Sun,
                ]
                .into_iter()
                .all(|task| q.stage(task, p.level) == Stage::Done)
            );
            assert!(account.claims >= 6);
            assert_eq!(
                account.task_xp,
                Quest::at(Chixia)
                    .into_iter()
                    .filter(|&task| q.stage(task, p.level) == Stage::Done)
                    .map(|task| task.details().xp)
                    .sum::<u64>()
            );
        } else {
            assert_eq!(account.task_xp, 0);
            assert_eq!(account.claims, 0);
            assert!(
                Quest::at(Chixia)
                    .into_iter()
                    .all(|task| q.stage(task, p.level) != Stage::Done)
            );
        }
    }
    saved
}

type Sample = (Scene, Vec3, i32, u16, usize, u64, u64);

fn run(route: Route, full_updates: bool) -> (Account, u32, Profile, Vec<Sample>) {
    run_from(route, full_updates, setup(full_updates), 0)
}
pub(super) fn second(mixed: bool) -> (Profile, u32) {
    let (mut app, ticks) = if mixed {
        super::campaign::fresh()
    } else {
        super::journey::fresh()
    };
    let id = local_entity(&app);
    // Reload the first chapter at its recorded safe spot, preserving all rewards.
    let saved = crate::services::snapshot(
        app.world().get::<Character>(id).unwrap(),
        hero(&app),
        visit(&app),
        progress(&app),
        bag(&app),
        quests(&app),
        None,
    );
    let mut h = Hero::in_city(saved.city.scene(), saved.safe.into());
    h.combat.life = saved.life;
    app.world_mut()
        .entity_mut(id)
        .insert((h, Visit::in_city(saved.city)));
    let (_, duration, saved, _) = run_from(
        if mixed { Route::Mixed } else { Route::Bypass },
        false,
        app,
        ticks,
    );
    (saved, ticks + duration)
}
fn run_from(
    route: Route,
    full_updates: bool,
    mut app: App,
    offset: u32,
) -> (Account, u32, Profile, Vec<Sample>) {
    let mut trace = Vec::new();
    let folder = std::env::temp_dir().join(format!(
        "swordman-sun-{route:?}-{full_updates}-{}",
        std::process::id()
    ));
    std::fs::create_dir(&folder).unwrap();
    let mut s = Session::open(folder.clone());
    s.enter("隼").unwrap();
    let mut account = Account {
        opening_xp: progress(&app).xp,
        opening_gold: bag(&app).gold,
        opening_sand: bag(&app).count(Item::Sand),
        opening_drugs: [Item::LargePill, Item::JadePill].map(|i| bag(&app).count(i)),
        ..default()
    };
    let mut seen = HashSet::new();
    let mut patrol = Patrol::default();
    let start = app.world().resource::<Time<Fixed>>().elapsed();
    let clock = Instant::now();
    let mut previous = 0;
    let mut credit = 0;
    for tick in 1..=120 * 60 * MINUTE {
        let scene = visit(&app).scene;
        let hp = hero(&app).combat.life;
        let lv = progress(&app).level;
        let actions = match scene {
            Scene::Town => {
                assert_eq!(tick, 1);
                order(&mut app, &mut s, Some(Npc::Clerk), Order::CoachRide(Chixia));
                assert_eq!(visit(&app).scene, Scene::Chixia);
                assert_ne!(s.snapshot().inn, Chixia.inn());
                Actions::default()
            }
            Scene::Chixia => {
                if s.snapshot().inn != Chixia.inn() {
                    order(&mut app, &mut s, Some(Npc::Inn), Order::Bind);
                }
                account.claim(&mut app, &mut s, route, tick);
                train(&mut app, &mut s);
                if account.done(&app, route) {
                    let time = app.world().resource::<Time<Fixed>>();
                    let duration = tick - 1;
                    assert_eq!(time.elapsed() - start, time.timestep() * duration);
                    assert_eq!(seen.len(), account.kills.iter().sum::<u32>() as usize);
                    account.report(
                        &app,
                        route,
                        duration,
                        previous,
                        clock.elapsed().as_secs_f32(),
                    );
                    let saved = finish(&app, &mut s, route, account, offset != 0);
                    std::fs::remove_dir_all(folder).unwrap();
                    return (account, duration, saved, trace);
                }
                account.supplies(&mut app, &mut s);
                let r = desired(&app, route);
                println!(
                    "sun-gate {route:?} tick={tick} map={r:?} lv={} weapon={} hp={} money={}",
                    progress(&app).level,
                    progress(&app).enhancement,
                    hero(&app).combat.life,
                    bag(&app).gold
                );
                let id = local_entity(&app);
                app.world_mut()
                    .get_mut::<Hero>(id)
                    .unwrap()
                    .relocate(Hero::in_city(Scene::Chixia, r.gate()));
                patrol = Patrol {
                    next: 1,
                    since: tick,
                    ..default()
                };
                act(Travel::Interact)
            }
            Scene::Field(r) => patrol.hunt(&app, r, route, tick, &account),
            _ => unreachable!(),
        };
        step(&mut app, tick + offset, actions, full_updates);
        if scene == Scene::Chixia {
            assert!(matches!(visit(&app).scene, Scene::Field(_)));
        }
        if account.audit(&app, &mut seen, scene, hp, lv) {
            credit = tick;
        }
        if route == Route::Smoke {
            trace.push((
                visit(&app).scene,
                feet(&app),
                hero(&app).combat.life,
                hero(&app).recall.ticks,
                seen.len(),
                progress(&app).xp,
                bag(&app).gold,
            ));
        }
        if lv != progress(&app).level {
            train(&mut app, &mut s);
            account.report(&app, route, tick, previous, clock.elapsed().as_secs_f32());
            previous = tick;
        }
        if tick.is_multiple_of(5 * MINUTE) || tick - credit > 2 * MINUTE {
            let v = visit(&app);
            let pos = feet(&app).xz() - v.scene.origin().xz();
            let near = mobs(&app)
                .iter()
                .filter(|m| m.hp > 0)
                .min_by(|a, b| {
                    a.pos
                        .distance_squared(feet(&app))
                        .total_cmp(&b.pos.distance_squared(feet(&app)))
                })
                .map(|m| (m.kind, m.pos - v.scene.origin(), m.hp));
            println!(
                "sun-watch {route:?} tick={tick} lv={} scene={:?} pos={pos:?} hp={} post={} near={near:?} kills={} elapsed={:.1}s",
                progress(&app).level,
                v.scene,
                hero(&app).combat.life,
                patrol.next,
                seen.len(),
                clock.elapsed().as_secs_f32()
            );
            assert!(tick - credit <= 2 * MINUTE, "two minutes without a kill");
        }
    }
    panic!("second chapter did not finish in 120 simulated hours");
}

#[test]
fn city_service_hunt_and_recall_match_full_updates() {
    let (a, t1, p, x) = run(Route::Smoke, true);
    let (b, t2, q, y) = run(Route::Smoke, false);
    assert_eq!((t1, x.len()), (t2, y.len()));
    assert_eq!(x.len(), t1 as usize);
    for (tick, (reference, accelerated)) in x.iter().zip(y.iter()).enumerate() {
        assert_eq!(
            reference,
            accelerated,
            "first divergent second chapter tick {}",
            tick + 1
        );
    }
    assert_eq!((a, p), (b, q));
}

#[test]
#[ignore = "Lv.50 to Lv.100 via three roads and the gate boss, without any quest claims"]
fn hunt_100() {
    run(Route::Hunt, false);
}

#[test]
#[ignore = "Lv.50 to Lv.100 via three roads, the gate boss and all six Chixia hand-ins"]
fn mixed_100() {
    run(Route::Mixed, false);
}

// The skilled hunting script may finish with no casualties. Stand still
// in the first pack until ordinary damage kills the character. Do not
// seed their life, grant a kill or alter the encounter to trigger this.
#[test]
fn defeat_returns_to_chixia_and_preserves_the_letter_and_bound_inn() {
    let mut app = setup(false);
    let folder = std::env::temp_dir().join(format!("swordman-sun-defeat-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let mut s = Session::open(folder.clone());
    s.enter("隼").unwrap();
    order(&mut app, &mut s, Some(Npc::Clerk), Order::CoachRide(Chixia));
    step(&mut app, 1, Actions::default(), false);
    order(&mut app, &mut s, Some(Npc::Inn), Order::Bind);
    let r = Region::Canyon;
    let id = local_entity(&app);
    app.world_mut()
        .get_mut::<Hero>(id)
        .unwrap()
        .relocate(Hero::in_city(Scene::Chixia, r.gate()));
    step(&mut app, 2, act(Travel::Interact), false);
    assert_eq!(visit(&app).scene, Scene::Field(r));
    let post = terrain::routes(r)[0].0[2];
    let original = quests(&app).clone();
    assert_eq!(original.ready_at(Chixia, Npc::Clerk), Some(Quest::Letter));
    let mut tick = 2;
    while hero(&app).combat.life > 0 {
        tick += 1;
        assert!(tick < 3 * MINUTE, "the first pack failed to engage");
        let delta = post - (feet(&app) - r.origin()).xz();
        let direction = if delta.length_squared() > 1. {
            delta.normalize().round()
        } else {
            Vec2::ZERO
        };
        step(
            &mut app,
            tick,
            Actions {
                direction,
                ..default()
            },
            false,
        );
    }
    step(&mut app, tick + 1, act(Travel::Interact), false);
    assert_eq!(visit(&app).scene, Scene::Chixia);
    assert_eq!(hero(&app).combat.life, progress(&app).stats().max_life);
    assert_eq!(quests(&app), &original);
    order(
        &mut app,
        &mut s,
        Some(Npc::Herbalist),
        Order::Buy(Product::LargePill, 1),
    );
    let recovered = s.snapshot();
    assert_eq!((recovered.city, recovered.inn), (Chixia, Chixia.inn()));
    assert_eq!(recovered.bag.count(Item::LargePill), 1);
    assert_eq!(recovered.quests, original);
    std::fs::remove_dir_all(folder).unwrap();
}
