//! Compare Lv.100–150 with and without the eight northern contracts.
//! Reuse the Sun run's 60 Hz inputs, attack policy, saved orders and fixture.
//! Only city walking, menus, loading and rendering are omitted. Inspections,
//! battles, recalls, pickups and revival use normal commands in both routes.
mod economy;

use super::{
    sun_campaign::{act, attack, bag, loaded, order, progress, quests, step},
    *,
};
use crate::{
    character::Character,
    input::{Actions, Travel},
    inventory::{EnemyRank, Item, Product},
    progression::{MAX_RANK, Progress},
    quests::{Npc, Quest, Quest::*, Stage},
    save::{Profile, Session},
    scene::{
        City::{self, Beiming, Tianque},
        Region, Scene,
    },
    services::Order,
    terrain,
};
use std::{collections::HashSet, time::Instant};

fn target(app: &App, mixed: bool) -> (Region, Option<Quest>) {
    let level = progress(app).level;
    let city = visit(app).scene.home();
    let task = Quest::at(city)
        .into_iter()
        .find(|&q| mixed && matches!(quests(app).stage(q, level), Stage::Active(_)));
    if city == Tianque {
        use Region::*;
        let r = match task {
            Some(LastLetter) => Skyway,
            Some(StarDial) => Stars,
            Some(LostNames) => Tombs,
            Some(Ledgers | RedSeal) => Citadel,
            Some(Covenant | SkyGate) => Empyrean,
            _ => match level {
                ..=159 => Skyway,
                160..=169 => Stars,
                170..=179 => Tombs,
                180..=189 => Citadel,
                _ => Empyrean,
            },
        };
        return (r, task);
    }
    let region = match task {
        Some(SnowTracks) => Region::Frost,
        Some(MirrorSeal) => Region::Lake,
        Some(SwordLedger) => Region::Mine,
        Some(Beacons | FalseOrder) => Region::Ridge,
        Some(BronzeBells | NorthernFire) => Region::Palace,
        _ => match level {
            ..=109 => Region::Frost,
            110..=119 => Region::Lake,
            120..=129 => Region::Mine,
            130..=139 => Region::Ridge,
            _ => Region::Palace,
        },
    };
    (region, task)
}

fn train(app: &mut App, s: &mut Session) {
    while progress(app).points() > 0 && hero(app).combat.life > 0 {
        let i = [5, 1, 3, 4, 2]
            .into_iter()
            .chain(0..16)
            .find(|&i| progress(app).qigong[i] < MAX_RANK)
            .unwrap();
        order(app, s, None, Order::Train(i));
    }
}

fn supplies(app: &mut App, s: &mut Session) {
    if hero(app).combat.life < progress(app).stats().max_life {
        order(app, s, Some(Npc::Inn), Order::Rest);
    }
    let item = Item::RevivePill;
    // A continuous character can fill more than forty stacks with unused
    // medicine. Use the same category filter as the inventory screen before
    // going out again. Keep every stack and all quest rewards already held.
    if visit(app).scene == Scene::Tianque && bag(app).count(item) >= 500 {
        let id = local_entity(app);
        app.world_mut()
            .get_mut::<crate::inventory::Bag>(id)
            .unwrap()
            .filter
            .blocked_categories
            .insert(crate::inventory::Category::Consumable);
    }
    let product = Product::ALL
        .into_iter()
        .find(|p| p.contents() == [(item, 1)])
        .unwrap();
    let needed = 10u32.saturating_sub(bag(app).count(item));
    if needed > 0 {
        order(app, s, Some(Npc::Herbalist), Order::Buy(product, needed));
    }
    if bag(app).quick != item {
        order(app, s, Some(Npc::Herbalist), Order::Quick(product));
    }
}

#[derive(Default, Debug)]
struct Patrol {
    task: Option<Quest>,
    road: Vec<Vec2>,
    inspect: Vec<u8>,
    next: usize,
    back: bool,
    since: u32,
}

impl Patrol {
    fn start(r: Region, task: Option<Quest>, tick: u32) -> Self {
        let paths = terrain::routes(r);
        let end = match task {
            Some(SwordLedger | FalseOrder) => 4,
            Some(Beacons | BronzeBells) => 10,
            Some(NorthernFire) => 12,
            Some(SkyGate) => 8,
            _ if r.city() == Scene::Tianque => 7,
            _ => 8,
        };
        let mut road = paths[0].0[..=end].to_vec();
        if let Some(t @ (SwordLedger | FalseOrder)) = task {
            let detour = if t == SwordLedger { 1 } else { 2 };
            assert_eq!(road[end], paths[detour].0[0]);
            road.extend_from_slice(&paths[detour].0[1..=3]);
        }
        if matches!(task, Some(LostNames | RedSeal | Covenant)) {
            road.extend([paths[1].0[5], paths[1].0[4], paths[1].0[5], paths[0].0[7]]);
        }
        let mut inspect = vec![0; road.len()];
        match task {
            Some(LastLetter | LostNames) => inspect[5] = 1,
            Some(StarDial) => inspect[5] = 3,
            Some(Ledgers) => {
                inspect[1] = 1;
                inspect[5] = 1;
            }
            Some(RedSeal) => inspect[11] = 1,
            Some(Covenant) => inspect[7] = 3,
            Some(SnowTracks) => inspect[3] = 1,
            Some(MirrorSeal) => inspect[6] = 1,
            Some(SwordLedger) => inspect[4] = 1,
            Some(Beacons) => {
                for i in [3, 7, 10] {
                    inspect[i] = 1;
                }
            }
            Some(FalseOrder) => inspect[7] = 1,
            Some(BronzeBells) => inspect[7] = 3,
            _ => {}
        }
        Self {
            task,
            road,
            inspect,
            next: 1,
            since: tick,
            back: false,
        }
    }

    fn hunt(&mut self, app: &App, r: Region, tick: u32, mixed: bool) -> Actions {
        let h = hero(app);
        if h.combat.life == 0 {
            return act(Travel::Interact);
        }
        if h.recall.ticks > 0 {
            return Actions::default();
        }
        let p = feet(app);
        let local = (p - r.origin()).xz();
        let nearby = mobs(app)
            .iter()
            .filter(|m| m.hp > 0)
            .map(|m| (m, (m.pos - p).xz()))
            .filter(|(_, d)| d.length_squared() < 8.9 * 8.9 && r.clear_line(local, local + *d))
            .min_by(|a, b| a.1.length_squared().total_cmp(&b.1.length_squared()));
        if let Some((m, d)) = nearby {
            self.since = tick;
            return attack(h, m, d);
        }
        if target(app, mixed) != (r, self.task)
            || (progress(app).level >= if r.city() == Scene::Tianque { 200 } else { 150 }
                && self.task.is_none())
        {
            return act(Travel::ReturnToInn);
        }
        if local.distance(self.road[self.next]) <= 1.6 {
            if self.inspect[self.next] > 0 {
                if !h.grounded {
                    return Actions::default();
                }
                self.inspect[self.next] -= 1;
                return act(Travel::Interact);
            }
            if self.next + 1 == self.road.len() {
                self.back = true;
            } else if self.next <= 2 {
                self.back = false;
            }
            self.next = if self.back {
                self.next - 1
            } else {
                self.next + 1
            };
            self.since = tick;
        }
        let elapsed = tick - self.since;
        let mut goal = self.road[self.next];
        if elapsed > 8 * 60 {
            // Rejoin the path after chasing a pack around a corner.
            let from = self.road[if self.back {
                self.next + 1
            } else {
                self.next - 1
            }];
            let line = goal - from;
            let foot =
                from + line * ((local - from).dot(line) / line.length_squared()).clamp(0., 1.);
            if foot.distance(local) > 0.8 {
                goal = foot;
            }
        }
        Actions {
            direction: (goal - local).normalize_or_zero().round(),
            jump: elapsed > 8 * 60 && elapsed.is_multiple_of(60),
            ..default()
        }
    }
}

fn run(mixed: bool) {
    let p = Progress {
        level: 100,
        enhancement: 100,
        qigong: [20, 0, 0, 0, 0, 11, 8, 0, 20, 0, 0, 0, 20, 20, 20, 0],
        ..default()
    };
    chapter(loaded(false, p, 141_299, 516), mixed, Beiming);
}
fn chapter(mut app: App, mixed: bool, city: City) -> (Profile, u32) {
    let sky = city == Tianque;
    let goal = if sky { 200 } else { 150 };
    let first = if sky { Receipt } else { EmptyBags };
    let last = if sky { SkyGate } else { NorthernFire };
    let start_level = progress(&app).level;
    let opening_xp = progress(&app).xp;
    let id = local_entity(&app);
    let path = std::env::temp_dir().join(format!(
        "swordman-{city:?}-{mixed}-{start_level}-{}",
        std::process::id()
    ));
    std::fs::create_dir(&path).unwrap();
    let mut s = Session::open(path.clone());
    s.enter("隼").unwrap();
    let mut seen = HashSet::new();
    let mut field = [0u32; 5];
    let mut kills = [0u32; 4];
    let mut combat_xp = 0;
    let mut task_xp = 0;
    let mut deaths = 0;
    let mut last_kill = 0;
    let clock = Instant::now();
    let mut patrol = Patrol::default();
    let start = app.world().resource::<Time<Fixed>>().elapsed();
    for tick in 1..=120u32 * 60 * 60 * 60 {
        let lv = progress(&app).level;
        let hp = hero(&app).combat.life;
        let actions = match visit(&app).scene {
            scene if scene.is_city() && scene != city.scene() => {
                assert_eq!(tick, 1);
                order(&mut app, &mut s, Some(Npc::Clerk), Order::CoachRide(city));
                assert_eq!(visit(&app).scene, city.scene());
                Actions::default()
            }
            scene if scene == city.scene() => {
                if s.snapshot().inn != city.inn() {
                    order(&mut app, &mut s, Some(Npc::Inn), Order::Bind);
                }
                if mixed && matches!(quests(&app).stage(first, lv), Stage::Active(_)) {
                    assert!(tick < 12, "mail table interaction failed");
                    app.world_mut()
                        .get_mut::<Hero>(id)
                        .unwrap()
                        .relocate(Hero::in_city(city.scene(), vec2(-14., -4.)));
                    act(Travel::Interact)
                } else {
                    if bag(&app).sale_value(&Item::JUNK) > 0 {
                        order(
                            &mut app,
                            &mut s,
                            Some(Npc::Trader),
                            Order::Sell(Item::JUNK.to_vec()),
                        );
                    }
                    if mixed {
                        for q in Quest::at(city) {
                            if quests(&app).stage(q, progress(&app).level) == Stage::Deliver {
                                order(&mut app, &mut s, Some(q.details().npc), Order::Claim(q));
                                assert_eq!(
                                    quests(&app).stage(q, progress(&app).level),
                                    Stage::Done
                                );
                                task_xp += q.details().xp;
                                println!(
                                    "{city:?}-claim {q:?} tick={tick} lv={}",
                                    progress(&app).level
                                );
                            }
                        }
                    }
                    train(&mut app, &mut s);
                    let p = progress(&app);
                    if p.level >= goal
                        && (!mixed || quests(&app).stage(last, p.level) == Stage::Done)
                    {
                        let time = app.world().resource::<Time<Fixed>>();
                        assert_eq!(time.elapsed() - start, time.timestep() * (tick - 1));
                        let saved = crate::services::snapshot(
                            app.world().get::<Character>(id).unwrap(),
                            hero(&app),
                            visit(&app),
                            p,
                            bag(&app),
                            quests(&app),
                            Some(&s),
                        );
                        s.write(saved.clone()).unwrap();
                        s.reload();
                        assert_eq!(s.error, None);
                        assert_eq!(s.snapshot(), saved);
                        assert_eq!(saved.city, city);
                        assert_eq!(saved.inn, city.inn());
                        assert!(saved.region.is_none());
                        let earned = (start_level..p.level)
                            .map(|level| Progress { level, ..default() }.needed())
                            .sum::<u64>()
                            + p.current_xp()
                            + u64::from(p.prestige) * p.needed()
                            - opening_xp;
                        assert_eq!(earned, combat_xp + task_xp);
                        assert_eq!(
                            task_xp,
                            if !mixed {
                                0
                            } else if sky {
                                315_600
                            } else {
                                221_800
                            }
                        );
                        assert_eq!(p.points(), 0);
                        assert_eq!(kills[3], u32::from(mixed));
                        assert!(field.iter().all(|&t| t > 0));
                        for q in Quest::at(city) {
                            assert_eq!(saved.quests.stage(q, p.level) == Stage::Done, mixed);
                        }
                        println!(
                            "{city:?}-finish mixed={mixed} ticks={} lv={} field={field:?} kills={kills:?} combat_xp={combat_xp} task_xp={task_xp} deaths={deaths} gold={} sand={} wall={:?}",
                            tick - 1,
                            p.level,
                            bag(&app).gold,
                            bag(&app).count(Item::Sand),
                            clock.elapsed()
                        );
                        std::fs::remove_dir_all(path).unwrap();
                        return (saved, tick - 1);
                    }
                    supplies(&mut app, &mut s);
                    let (r, task) = target(&app, mixed);
                    patrol = Patrol::start(r, task, tick);
                    println!(
                        "{city:?}-gate mixed={mixed} tick={tick} {r:?} {task:?} lv={}",
                        progress(&app).level
                    );
                    app.world_mut()
                        .get_mut::<Hero>(id)
                        .unwrap()
                        .relocate(Hero::in_city(city.scene(), r.gate()));
                    act(Travel::Interact)
                }
            }
            Scene::Field(r) => patrol.hunt(&app, r, tick, mixed),
            _ => unreachable!(),
        };
        step(&mut app, tick, actions, false);
        if hp > 0 && hero(&app).combat.life == 0 {
            deaths += 1;
        }
        if let Scene::Field(r) = visit(&app).scene {
            field[match r {
                Region::Frost | Region::Skyway => 0,
                Region::Lake | Region::Stars => 1,
                Region::Mine | Region::Tombs => 2,
                Region::Ridge | Region::Citadel => 3,
                Region::Palace | Region::Empyrean => 4,
                _ => unreachable!(),
            }] += 1;
            for m in mobs(&app).iter().filter(|m| m.hp == 0 && m.fallen == 20) {
                if seen.insert(m.id()) {
                    let rank = m.kind.rank();
                    kills[match rank {
                        EnemyRank::Normal => 0,
                        EnemyRank::Enhanced => 1,
                        EnemyRank::Elite | EnemyRank::Leader => 2,
                        EnemyRank::Boss => 3,
                    }] += 1;
                    if crate::balance::field_rewards_allowed(lv, m.level) {
                        combat_xp += rank.experience(m.level);
                    }
                    last_kill = tick;
                }
            }
        }
        if progress(&app).level != lv {
            train(&mut app, &mut s);
            println!(
                "{city:?}-level mixed={mixed} tick={tick} lv={} kills={kills:?} deaths={deaths} gold={}",
                progress(&app).level,
                bag(&app).gold
            );
        }
        assert!(
            tick - last_kill <= 3 * 60 * 60,
            "stalled at {:?} pos={:?} tick={tick} {patrol:?}",
            visit(&app).scene,
            feet(&app) - visit(&app).scene.origin()
        );
    }
    panic!("north route exceeded 120 hours")
}

#[test]
#[ignore = "Lv.100–150 ordinary combat commands, no northern contracts"]
fn hunt_150() {
    run(false);
}

#[test]
#[ignore = "Lv.100–150 ordinary combat commands and eight northern contracts"]
fn mixed_150() {
    run(true);
}

// Re-enter on the exact character, inn and safe position written by the
// preceding chapter. Keep the inventory, weapon, quest flags and XP surplus.
fn resume(saved: Profile) -> App {
    let mut app = loaded(
        false,
        saved.progress.clone(),
        saved.bag.gold,
        saved.bag.count(Item::Sand),
    );
    let id = local_entity(&app);
    let mut h = Hero::in_city(saved.city.scene(), saved.safe.into());
    h.combat.life = saved.life;
    let character = Character {
        id: saved.id,
        name: saved.name,
        school: saved.school,
        weapon: saved.weapon,
        inn: saved.inn,
    };
    app.world_mut().entity_mut(id).insert((
        h,
        character,
        saved.progress,
        saved.bag,
        saved.quests,
        crate::town::Visit::in_city(saved.city),
    ));
    app
}

fn four(mixed: bool) {
    let (south, a) = super::sun_campaign::second(mixed);
    let (north, b) = chapter(resume(south), mixed, Beiming);
    let (sky, c) = chapter(resume(north), mixed, Tianque);
    let mut count = 0;
    for city in City::ALL {
        for q in Quest::at(city) {
            count += 1;
            assert_eq!(sky.quests.stage(q, 200) == Stage::Done, mixed, "{q:?}");
        }
    }
    assert_eq!(count, 28);
    assert_eq!(sky.progress.spent(), 239);
    println!(
        "four mixed={mixed} ticks={} end_xp={} prestige={}",
        a + b + c,
        sky.progress.current_xp(),
        sky.progress.prestige
    );
}
#[test]
#[ignore = "Continuous new character Lv.1–200 without hand-ins"]
fn four_hunt() {
    four(false)
}
#[test]
#[ignore = "Continuous new character Lv.1–200 with 28 hand-ins"]
fn four_mixed() {
    four(true)
}

fn sky(mixed: bool, level: u16) {
    let p = Progress {
        level,
        enhancement: 100,
        qigong: [20, 20, 0, 20, 11, 20, 8, 0, 20, 0, 0, 0, 20, 20, 20, 0],
        ..default()
    };
    chapter(loaded(false, p, 200_000, 500), mixed, Tianque);
}
#[test]
#[ignore = "Fourth chapter from a standalone Lv.150 fixture"]
fn sky_mixed() {
    sky(true, 150)
}
#[test]
#[ignore = "Fourth chapter without hand-ins from the same fixture"]
fn sky_hunt() {
    sky(false, 150)
}

#[test]
#[ignore = "All eight investigations and deliveries on a capped returning character"]
fn sky_returning() {
    sky(true, 200)
}

// Replay the recorded XP ledger without simulating another 43 million frames.
// A balance change that invalidates it should trigger a fresh long run.
#[test]
fn recorded_routes_match_live_rewards_and_level_thresholds() {
    let routes = include_str!("../../../../docs/world/m17/routes.csv");
    for (route, remainder) in [("hunt", 25), ("mixed", 60)] {
        let mut player = Progress::default();
        let mut rows = routes
            .lines()
            .skip(1)
            .map(|line| line.split(',').collect::<Vec<_>>())
            .filter(|r| r[0] == "continuous" && r[1] == route);
        let mut ticks = 0;
        for (i, city) in City::ALL.into_iter().enumerate() {
            let row = rows.next().unwrap();
            let number = |column: usize| row[column].parse::<u64>().unwrap();
            assert_eq!(number(2), i as u64 + 1);
            let hours = number(3) as f64 / 216_000.;
            assert!((hours - row[4].parse::<f64>().unwrap()).abs() < 0.000051);
            ticks += number(3);
            let reward: u64 = Quest::at(city)
                .into_iter()
                .filter(|q| q.kind().is_main())
                .map(|q| q.details().xp)
                .sum();
            assert_eq!(number(7), if route == "hunt" { 0 } else { reward });
            let xp = number(6) + number(7);
            player.gain(xp);
            assert_eq!(player.level, (i as u16 + 1) * 50);
            println!(
                "{route} {city:?} {hours:.2} h, {:.0} XP/h, {} XP carried",
                xp as f64 / hours,
                player.current_xp()
            );
        }
        assert!(rows.next().is_none());
        assert_eq!((player.prestige, player.prestige_xp), (0, remainder));
        println!("{route} total {:.2} h", ticks as f64 / 216_000.);
    }
}
