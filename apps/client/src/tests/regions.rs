//! Independent 30-minute field samples. All input goes through the normal
//! 60 Hz command queue. No teleporting to packs, forced respawns or quest XP.
use super::*;
use crate::{
    character::{Character, CharacterId, LocalPlayer, WeaponId},
    input::{Actions, InputQueue, PlayerCommand, SlotInput, Travel},
    inventory::{Bag, CAPACITY, EnemyRank, Item, MEDICINE_TICKS, Product, Stack},
    loot::Journal,
    progression::{MAX_RANK, Progress},
    quests::{Npc, Quest, Quests},
    scene::{Region, Scene},
    town::Visit,
    wild::Kind,
};
use std::collections::{BTreeMap, HashSet};

const ACTOR: CharacterId = CharacterId(1);
const TICKS: u32 = 30 * 60 * 60;
const DOSES: u32 = 10;

// Derive the turning points from the actual camps. Intermediate bends,
// bridge approaches and other non-combat waypoints stay on the walked route.
pub(super) fn camp_span(region: Region, levels: std::ops::RangeInclusive<u16>) -> (usize, usize) {
    let camps = crate::terrain::camps(region).expect("missing region plan");
    let road = crate::terrain::routes(region)[0].0;
    let mut stops = road.iter().enumerate().filter_map(|(i, point)| {
        camps
            .iter()
            .any(|camp| camp.center == *point && levels.contains(&camp.level))
            .then_some(i)
    });
    let first = stops.next().expect("no camps in hunting band");
    let last = stops.next_back().expect("hunting band has no return leg");
    assert!(first > 0 && last < road.len() - 1);
    (first, last)
}

// Set up completed prerequisites separately. The measured bag and progress
// never receive the rewards used to open the northern gate.
pub(crate) fn access(region: Region, level: u16) -> Quests {
    let mut q = Quests::default();
    if region == Region::Gorge {
        q.kill(Region::Chama, Kind::Iron);
        q.rescue().unwrap();
        q.refresh(level);
        let mut p = Progress { level, ..default() };
        for (quest, map, kind, npc) in [
            (Quest::Pine, Region::Pine, Kind::Beast, Npc::Ink),
            (Quest::Reed, Region::Reed, Kind::Raider, Npc::Boatman),
        ] {
            for _ in 0..quest.details().target {
                q.kill(map, kind);
            }
            q.deliver(quest, npc, &mut p, &mut Bag::default()).unwrap();
        }
        assert!(q.north_open());
    }
    q
}

fn train(p: &mut Progress) {
    // One rank of on-kill recovery, then power, armour and sword reach.
    for (skill, cap) in [(6, 1), (0, MAX_RANK), (5, MAX_RANK), (12, MAX_RANK)] {
        while p.points() > 0 && p.qigong[skill] < cap {
            p.train(skill).unwrap();
        }
    }
}

struct Patrol {
    region: Region,
    route: Vec<Vec2>,
    next: usize,
    back: bool,
    crossings: u32,
}

impl Patrol {
    fn new(region: Region) -> Self {
        let paths = crate::terrain::routes(region);
        let mut route = paths[0].0.to_vec();
        if region == Region::Chama {
            // Main road, stone bridge, then the station.
            route.extend(paths[3].0);
            route.extend(paths[5].0);
        }
        route.pop(); // The last point is on the outer map boundary.
        Self {
            region,
            route,
            next: 1,
            back: false,
            crossings: 0,
        }
    }

    fn input(&mut self, app: &App) -> Actions {
        let mut a = Actions::default();
        let h = hero(app);
        if h.combat.life == 0 {
            a.travel = Some(Travel::Interact);
        } else if visit(app).in_town() {
            self.next = 1;
            self.back = false;
            let pos = visit(app).position(h);
            let gate = self.region.gate();
            if gate.distance(pos) < 3. {
                a.travel = Some(Travel::Interact);
            } else {
                let waypoint = if self.region != Region::Chama && pos.y > 3. {
                    Vec2::ZERO
                } else {
                    gate
                };
                a.direction = (waypoint - pos).normalize_or_zero().round();
            }
        } else {
            let pos = h.feet(1.);
            let local = (pos - self.region.origin()).xz();
            let target = mobs(app)
                .iter()
                .filter(|m| m.hp > 0)
                .map(|m| (m.pos - pos).xz())
                .filter(|d| {
                    d.length_squared() < 7. * 7. && self.region.clear_line(local, local + *d)
                })
                .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
            let delta = if let Some(d) = target {
                if d.length() < 3.1 && h.combat.cooldown[1] == 0 && h.combat.swing.is_none() {
                    if h.grounded {
                        a.jump = true;
                    } else {
                        a.slots[1] = SlotInput {
                            pressed: true,
                            held: true,
                        };
                    }
                } else if d.length() < 2.2 {
                    a.slots[0].held = true;
                }
                d
            } else {
                if local.distance(self.route[self.next]) < 1.6 {
                    if self.next == self.route.len() - 1 {
                        self.back = true;
                        self.crossings += 1;
                    } else if self.next == 1 {
                        self.back = false;
                    }
                    if self.back {
                        self.next -= 1;
                    } else {
                        self.next += 1;
                    }
                }
                self.route[self.next] - local
            };
            a.direction = delta.normalize_or_zero().round();
        }
        a
    }
}

#[derive(Default)]
struct Drops {
    rolls: Bag,
    generated: BTreeMap<Item, u32>,
    pity_sand: u32,
    bosses: u32,
    elites: u32,
}

impl Drops {
    fn record(&mut self, rank: EnemyRank, level: u16) {
        // A natural success on the 151st roll should not count as extra sand.
        if rank == EnemyRank::Normal && self.rolls.pity == crate::balance::PITY_LIMIT {
            let mut natural = self.rolls.clone();
            natural.pity = 0;
            if !natural
                .field_loot(rank, level)
                .iter()
                .any(|s| s.item == Item::Sand)
            {
                self.pity_sand += 1;
            }
        }
        self.bosses += u32::from(rank == EnemyRank::Boss);
        self.elites += u32::from(rank == EnemyRank::Elite);
        for s in self.rolls.field_loot(rank, level) {
            *self.generated.entry(s.item).or_default() += s.count;
        }
    }

    fn count(&self, item: Item) -> u32 {
        self.generated.get(&item).copied().unwrap_or_default()
    }
}

// Exercise actual inventory transactions on a copy. An unaffordable next
// upgrade must be atomic, even when the cost crosses a ten-level tier.
fn forge(stock: &Bag, actor: &Progress) -> (u8, u64, u32) {
    let (mut b, mut p) = (stock.clone(), actor.clone());
    while let Some((gold, sand)) = p.enhance_cost() {
        let held = b.count(Item::Sand);
        if b.gold < gold || held < sand {
            break;
        }
        let before = (p.enhancement, b.gold);
        b.enhance(&mut p).unwrap();
        assert_eq!(
            (p.enhancement, b.gold, b.count(Item::Sand)),
            (before.0 + 1, before.1 - gold, held - sand)
        );
    }
    let before = (b.clone(), p.clone());
    assert!(b.enhance(&mut p).is_err());
    assert_eq!((&b, &p), (&before.0, &before.1));
    (p.enhancement, b.gold, b.count(Item::Sand))
}

fn setup(region: Region, p: Progress, bag: Bag) -> (App, Entity) {
    let level = p.level;
    let mut h = Hero::in_city(region.city(), region.gate());
    h.combat.life = p.stats().max_life;
    let mut app = simulation();
    app.edit_schedule(FixedUpdate, |schedule| {
        schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    app.add_systems(
        Startup,
        (town::simulation_colliders, crate::terrain::colliders),
    );
    let player = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Character::swordsman(ACTOR, "听澜", WeaponId(1)),
            Visit::in_city(region.city().home()),
            access(region, level),
            h,
            p,
            bag,
        ))
        .id();
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    (app, player)
}

fn step(app: &mut App, actions: Actions, tick: u32) {
    app.world_mut()
        .resource_mut::<InputQueue>()
        .submit(PlayerCommand {
            actor: ACTOR,
            sequence: tick.into(),
            actions,
        });
    // All colliders are static. Reuse the spatial queries warmed above
    // while still issuing one production command and fixed tick per frame.
    let mut time = app.world_mut().resource_mut::<Time<Fixed>>();
    let dt = time.timestep();
    time.advance_by(dt);
    app.world_mut().run_schedule(FixedUpdate);
}

#[test]
fn town_gate_main_road_and_side_routes_are_walkable_in_both_directions() {
    for region in Region::ALL.into_iter().filter(|r| *r != Region::Chama) {
        let camps = crate::terrain::camps(region).expect("missing region plan");
        let roads = crate::terrain::routes(region);
        let (low, high) = region.levels();
        let (_, end) = camp_span(region, low..=high);
        let main = &roads[0].0[1..=end];
        let mut patrol = Patrol::new(region);
        let mut route = vec![region.entry()];
        let mut branches = 0;
        for &point in main {
            route.push(point);
            for &(branch, _) in &roads[1..] {
                if branch.first() == Some(&point) {
                    route.extend(branch.iter().skip(1));
                    route.extend(branch.iter().rev().skip(1));
                    branches += 1;
                }
            }
        }
        assert_eq!(branches, roads.len() - 1, "unconnected {region:?} branch");
        assert!(
            camps.iter().all(|c| route.contains(&c.center)),
            "{region:?} camp off route"
        );
        route.extend(main.iter().rev().skip(1));
        route.push(region.entry());
        patrol.route = route;

        // 路线验收带足补给，保留沿途战斗、拾取、碰撞和城门检查。
        let mut p = Progress {
            level: high,
            enhancement: crate::progression::MAX_ENHANCEMENT,
            ..default()
        };
        train(&mut p);
        let supplies = Bag {
            quick: Item::RevivePill,
            auto: 50,
            slots: vec![Stack::new(Item::RevivePill, 99)],
            ..default()
        };
        let (mut app, _) = setup(region, p, supplies);
        let mut tick = 0;
        while patrol.crossings == 0 {
            tick += 1;
            let input = patrol.input(&app);
            step(&mut app, input, tick);
            assert_eq!(visit(&app).scene, Scene::Field(region));
            assert!(
                hero(&app).combat.life > 0 && tick < TICKS / 2,
                "{region:?} tick={tick} pos={:?} next={:?}",
                (feet(&app) - region.origin()).xz(),
                patrol.route[patrol.next]
            );
        }
        step(
            &mut app,
            Actions {
                travel: Some(Travel::Interact),
                ..default()
            },
            tick + 1,
        );
        assert_eq!(visit(&app).scene, region.city());
        assert!(visit(&app).position(hero(&app)).distance(region.gate()) < 0.1);
    }
}

fn sample(region: Region, level: u16, enhancement: u8, medicine: Product) {
    let quick = medicine.contents()[0].0;
    let mut bag = Bag {
        quick,
        auto: 50,
        ..default()
    };
    bag.grant(0, &[Stack::new(quick, DOSES)]).unwrap();
    let mut p = Progress {
        level,
        enhancement,
        ..default()
    };
    train(&mut p);
    let (mut app, player) = setup(region, p, bag);
    let start = app.world().resource::<Time<Fixed>>().elapsed();
    let mut patrol = Patrol::new(region);
    let mut drops = Drops::default();
    let mut dead = HashSet::new();
    let (mut used, mut deaths, mut returns, mut field) = (0, 0, 0, 0);
    let (mut max_slots, mut blocked_ticks) = (0, 0);
    for tick in 1..=TICKS {
        let was_alive = hero(&app).combat.life > 0;
        let was_town = visit(&app).in_town();
        let level = app.world().get::<Progress>(player).unwrap().level;
        let actions = patrol.input(&app);
        step(&mut app, actions, tick);
        let h = hero(&app);
        let v = visit(&app);
        let bag = app.world().get::<Bag>(player).unwrap();
        used += u32::from(bag.medicine_cd == MEDICINE_TICKS);
        deaths += u32::from(was_alive && h.combat.life == 0);
        returns += u32::from(!was_town && v.in_town());
        max_slots = max_slots.max(bag.slots.len());
        if !v.in_town() {
            field += 1;
            assert_eq!(v.scene, Scene::Field(region));
            for m in arena_for(&app, player)
                .mobs
                .iter()
                .filter(|m| m.hp == 0 && m.fallen == 20)
            {
                if dead.insert(m.id()) && crate::balance::field_rewards_allowed(level, m.level) {
                    drops.record(m.kind.rank(), m.level);
                }
            }
            assert_eq!((bag.rng, bag.pity), (drops.rolls.rng, drops.rolls.pity));
            // An uncollected drop outside the normal pickup radius isn't overflow.
            if bag.slots.len() == CAPACITY && h.combat.life > 0 {
                let log = app.world().get::<Journal>(player).unwrap();
                blocked_ticks += u32::from(log.drops.iter().any(|d| {
                    d.scene == v.scene
                        && d.stack.item != Item::Gold
                        && d.position.distance_squared(h.feet(1.)) <= 4.
                }));
            }
        }
        if app.world().get::<Progress>(player).unwrap().points() > 0 {
            train(&mut app.world_mut().get_mut::<Progress>(player).unwrap());
        }
        if tick.is_multiple_of(TICKS / 3) {
            println!(
                "{region:?} tick={tick} crossings={} kills={} deaths={deaths} next={} pos={:?}",
                patrol.crossings,
                dead.len(),
                patrol.next,
                (feet(&app) - region.origin()).xz()
            );
        }
    }
    let time = app.world().resource::<Time<Fixed>>();
    assert_eq!(time.elapsed() - start, time.timestep() * TICKS);
    let b = app.world().get::<Bag>(player).unwrap();
    let p = app.world().get::<Progress>(player).unwrap();
    p.validate().unwrap();
    b.validate().unwrap();
    let xp = p.xp
        + (level..p.level)
            .map(|level| Progress { level, ..default() }.needed())
            .sum::<u64>();
    let sand = b.count(Item::Sand);
    let meds: u32 = Item::MEDICINES.into_iter().map(|i| b.count(i)).sum();
    let generated_meds: u32 = Item::MEDICINES.into_iter().map(|i| drops.count(i)).sum();
    let net = i64::from(meds) - i64::from(DOSES);
    assert!(meds + used <= DOSES + generated_meds);
    assert!(b.gold <= u64::from(drops.count(Item::Gold)) && sand <= drops.count(Item::Sand));
    let restock = DOSES.saturating_sub(b.count(quick));
    let mut reserved = b.clone();
    if restock > 0 {
        reserved.buy(medicine, restock, false).unwrap();
    }
    assert_eq!(
        b.gold - reserved.gold,
        medicine.price() * u64::from(restock)
    );
    let (raw, _, _) = forge(b, p);
    let (after, gold_left, sand_left) = forge(&reserved, p);
    assert!(after <= raw);
    println!(
        "{region:?} ticks={TICKS} field={field} level={level}->{} kills={} elite={} boss={} \
         xp={xp} xp_hr={} gold={} gold_hr={} gold_missed={} sand={sand} sand_hr={} \
         sand_generated={} sand_pity={} pity_cursor={} quick={quick:?} quick_left={} \
         meds_generated={generated_meds} meds_taken={} meds_used={used} meds_net={net} \
         deaths={deaths} returns={returns} peak_slots={max_slots} blocked_ticks={blocked_ticks} \
         restock={} forge=+{enhancement}->+{raw} after_restock=+{after} \
         gold_left={gold_left} sand_left={sand_left}",
        p.level,
        dead.len(),
        drops.elites,
        drops.bosses,
        xp * 2,
        b.gold,
        b.gold * 2,
        u64::from(drops.count(Item::Gold)) - b.gold,
        sand * 2,
        drops.count(Item::Sand),
        drops.pity_sand,
        b.pity,
        b.count(quick),
        meds + used - DOSES,
        b.gold - reserved.gold
    );
    assert!(
        patrol.crossings > 0 && dead.len() > 100 && field > TICKS * 9 / 10,
        "{region:?}"
    );
}

#[test]
#[ignore = "four independent 30-minute patrols at 60 Hz, run serially"]
fn four_region_economy() {
    for (region, level, enhancement, item) in [
        (Region::Chama, 8, 0, Product::Jinchuang),
        (Region::Pine, 20, 5, Product::SmallPill),
        (Region::Reed, 25, 5, Product::SmallPill),
        (Region::Gorge, 40, 10, Product::LargePill),
    ] {
        sample(region, level, enhancement, item);
    }
}

#[test]
fn guaranteed_sand_left_on_the_ground_cannot_pay_for_upgrades() {
    let mut drops = Drops::default();
    drops.rolls.pity = 150;
    drops.record(EnemyRank::Normal, 1);
    assert_eq!(
        (drops.count(Item::Sand), drops.pity_sand, drops.rolls.pity),
        (1, 1, 0)
    );
    let mut b = Bag {
        gold: 20,
        slots: vec![Stack::new(Item::Buckle, Item::Buckle.limit()); CAPACITY],
        ..default()
    };
    let mut ground = Stack::new(Item::Sand, drops.count(Item::Sand));
    assert_eq!(b.pickup(&mut ground, false), 0);
    assert_eq!(forge(&b, &Progress::default()), (0, 20, 0));
    b.slots.pop();
    assert_eq!(b.pickup(&mut ground, false), 1);
    assert_eq!(forge(&b, &Progress::default()), (1, 0, 0));
}

#[test]
fn forging_uses_the_new_price_at_each_step_and_stops_at_both_limits() {
    let mut b = Bag::default();
    let p = Progress {
        enhancement: 9,
        ..default()
    };
    b.grant(419, &[Stack::new(Item::Sand, 3)]).unwrap();
    assert_eq!(forge(&b, &p), (10, 219, 2));
    b.gold += 1;
    assert_eq!(forge(&b, &p), (11, 0, 0));
    b.gold += 1000;
    assert_eq!(forge(&b, &p), (11, 1000, 0));
}

#[test]
fn replacing_an_auto_dose_and_forging_draw_from_the_same_gold() {
    let p = Progress::default();
    let mut b = Bag {
        quick: Item::Jinchuang,
        auto: 50,
        ..default()
    };
    b.grant(60, &[Stack::new(b.quick, DOSES), Stack::new(Item::Sand, 2)])
        .unwrap();
    let mut life = 45;
    assert_eq!(b.tick_medicine(false, &mut life, 100, 1.), 50);
    assert_eq!(forge(&b, &p), (2, 0, 0));
    b.buy(Product::Jinchuang, DOSES - b.count(b.quick), false)
        .unwrap();
    assert_eq!(b.count(b.quick), DOSES);
    assert_eq!(forge(&b, &p), (1, 32, 1));
}

/// Equal level, starting gear, no enhancement, medicine, consumable bonuses or
/// pre-spent points. The player closes to J range, holds J and evades long
/// warnings by jumping. The boss runs production AI and actual damage rules.
#[test]
#[ignore = "Timed duels at each released wilderness den"]
fn field_leader_duels() {
    for r in Region::ALL {
        let (kind, level) = r.leader();
        let p = Progress { level, ..default() };
        let max = p.stats().max_life;
        let (mut app, id) = setup(r, p, Bag::default());
        let mut hero_at_den = Hero::field(r, crate::wild::sites::leader(r) - Vec2::Y * 3.);
        hero_at_den.combat.life = max;
        app.world_mut().entity_mut(id).insert((
            hero_at_den,
            Visit {
                scene: Scene::Field(r),
                ..default()
            },
        ));
        let scene = Scene::Field(r);
        app.world_mut()
            .resource_mut::<crate::scene::Arenas>()
            .get_mut(scene);
        let mut phase = 0;
        let mut outcome = "timeout";
        let mut tick = 0;
        let mut hp = 0;
        for t in 1..=60 * 100 {
            tick = t;
            let m = mobs(&app).iter().find(|m| m.kind == kind).unwrap();
            let h = hero(&app);
            hp = m.hp;
            if hp == 0 {
                outcome = "kill";
                break;
            }
            if h.combat.life == 0 {
                outcome = "defeat";
                break;
            }
            if m.leader_phase() && phase == 0 {
                phase = t;
            }
            let delta = m.pos.xz() - feet(&app).xz();
            let mut a = Actions {
                direction: delta.normalize_or_zero().round(),
                jump: m.windup == 14 && h.grounded,
                ..default()
            };
            if delta.length() < 2.15 {
                a.slots[0].held = true;
            }
            step(&mut app, a, t);
        }
        println!(
            "duel {r:?} Lv.{level} {outcome} ticks={tick} half={phase} hp={hp} player={}/{max}",
            hero(&app).combat.life
        );
        assert!(phase > 0, "{r:?} never reached second phase");
        assert_eq!(outcome, "kill", "{r:?}");
        assert!((25 * 60..=60 * 60).contains(&tick), "{r:?}: {tick} ticks");
    }
}
