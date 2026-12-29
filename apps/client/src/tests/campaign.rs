//! Mixed route through chapter one. Town walks between NPCs and gates are
//! skipped. Menus, saves, rendering and loading have no simulated duration.
//! All field travel, including the station rescue, uses ordinary player commands.
use super::*;
use crate::{
    character::{Character, CharacterId, LocalPlayer, WeaponId},
    enemy::MobId,
    input::{Actions, InputQueue, PlayerCommand, SlotInput, Travel},
    inventory::{Bag, EnemyRank, Item, MEDICINE_TICKS},
    loot::Journal,
    progression::Progress,
    quests::{Npc, Quest, Quests, Stage},
    residents,
    save::Profile,
    scene::{Region, Scene},
    services::{Dialogue, Effect},
    storage::{FileStore, Store},
    terrain,
    town::Visit,
};
use std::{collections::HashSet, time::Instant};

const ACTOR: CharacterId = CharacterId(1);
const SECOND: u32 = 60;
const MINUTE: u32 = 60 * SECOND;

// Visit the tea terraces for cargo before following the bridge to the station.
const SOUTH: &[Vec2] = &[
    vec2(0., 10.),
    vec2(-6., 24.),
    vec2(-17., 38.),
    vec2(-20., 50.),
    vec2(-9., 62.),
    vec2(-20., 50.),
    vec2(-38., 46.),
    vec2(-61., 48.),
    vec2(-73., 56.),
    vec2(-78., 61.),
    vec2(-68., 72.),
    // Use the same terrace opening as the pure hunting route.
    vec2(-57., 84.),
    vec2(-52., 81.),
    vec2(-57., 84.),
    vec2(-68., 72.),
    vec2(-73., 56.),
    vec2(-61., 48.),
    vec2(-38., 46.),
    vec2(-20., 50.),
    vec2(-9., 62.),
    vec2(0., 74.),
    vec2(15., 90.),
    vec2(7., 104.),
    vec2(-13., 117.),
    vec2(-25., 135.),
    vec2(-25., 145.),
    vec2(-25., 155.),
    vec2(-24., 165.),
    vec2(-8., 174.),
    vec2(5., 184.),
    vec2(5., 199.),
    vec2(5., 208.),
    residents::DRIVER,
];

#[derive(Default)]
struct Patrol {
    next: usize,
    back: bool,
    since: u32,
}

impl Patrol {
    fn steer(&mut self, r: Region, local: Vec2, level: u16, q: &Quests, tick: u32) -> Actions {
        let (route, first, last) = match r {
            Region::Chama => {
                let last = match level {
                    1..=3 => 4,
                    4..=6 => 12,
                    7..=14 => 22,
                    _ if q.needs_cargo() => 22,
                    _ => SOUTH.len() - 1,
                };
                (SOUTH, 3, last)
            }
            _ => {
                let track = terrain::routes(r)[0].0;
                let (first, last) = match r {
                    Region::Pine => regions::camp_span(r, 12..=20),
                    Region::Reed => regions::camp_span(r, 15..=29),
                    _ if level < 40 => regions::camp_span(r, 30..=44),
                    _ => regions::camp_span(r, 30..=50),
                };
                (track, first, last)
            }
        };
        let dt = tick - self.since;
        let distance = local.distance(route[self.next]);
        if distance < 1.6 || dt > 15 * SECOND {
            if distance >= 1.6 {
                println!(
                    "detour tick={tick} {r:?} at={local:?} missed={:?}",
                    route[self.next]
                );
            }
            self.since = tick;
            if self.next >= last {
                self.back = true;
            } else if self.next <= first {
                self.back = false;
            }
            self.next = if self.back {
                self.next - 1
            } else {
                self.next + 1
            };
        }
        Actions {
            direction: (route[self.next] - local).normalize_or_zero().round(),
            jump: dt > 2 * SECOND && dt.is_multiple_of(SECOND),
            ..default()
        }
    }

    fn hunt(&mut self, app: &App, r: Region, tick: u32) -> Actions {
        let h = hero(app);
        if h.combat.life == 0 {
            return interact();
        }
        let player = local_entity(app);
        let q = app.world().get::<Quests>(player).unwrap();
        let level = app.world().get::<Progress>(player).unwrap().level;
        let p = feet(app).xz();
        let local = p - r.origin().xz();
        let target = mobs(app)
            .iter()
            .filter(|m| m.hp > 0)
            .map(|m| m.pos.xz() - p)
            .filter(|d| d.length_squared() < 7. * 7. && r.clear_line(local, local + *d))
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        if let Some(delta) = target {
            self.since = tick;
            let mut a = Actions {
                direction: delta.normalize_or_zero().round(),
                ..default()
            };
            if delta.length() < 3.1 && h.combat.cooldown[1] == 0 && h.combat.swing.is_none() {
                if h.grounded {
                    a.jump = true;
                } else {
                    a.slots[1] = SlotInput {
                        pressed: true,
                        held: true,
                    };
                }
            } else if delta.length() < 2.2 {
                a.slots[0].held = true;
            }
            return a;
        }
        if let Some(drop) = app
            .world()
            .get::<Journal>(player)
            .unwrap()
            .drops
            .iter()
            .find(|d| {
                d.scene == Scene::Field(r)
                    && d.stack.item == Item::Quest
                    && d.position.xz().distance(p) < 6.
            })
        {
            return Actions {
                direction: (drop.position.xz() - p).normalize_or_zero().round(),
                ..default()
            };
        }
        let returning = match r {
            Region::Chama => q.ready(Npc::Inn).is_some(),
            Region::Pine => level >= 22 && q.stage(Quest::Pine, level) == Stage::Deliver,
            Region::Reed => level >= 30 && q.stage(Quest::Reed, level) == Stage::Deliver,
            Region::Gorge => q.stage(Quest::Gorge, level) == Stage::Deliver,
            _ => unreachable!("first chapter patrol"),
        };
        if returning {
            return Actions {
                travel: (h.recall.ticks == 0).then_some(Travel::ReturnToInn),
                ..default()
            };
        }
        self.steer(r, local, level, q, tick)
    }
}

fn interact() -> Actions {
    Actions {
        travel: Some(Travel::Interact),
        ..default()
    }
}

// Every required service here (quest, rescue, forge) is the first menu option.
// Use both confirmation steps and round-trip the staged data before publishing.
fn service(app: &mut App, npc: Npc, store: &FileStore) {
    let player = local_entity(app);
    if visit(app).in_town() {
        app.world_mut()
            .get_mut::<Hero>(player)
            .unwrap()
            .relocate(Hero::in_town(npc.position()));
    }
    assert_eq!(residents::nearby(hero(app), visit(app)), Some(npc));
    let world = app.world();
    let previous = store.load(ACTOR).unwrap();
    let revision = previous.as_ref().map_or(0, |record| record.revision);
    let mut staged = Profile {
        id: ACTOR,
        name: "隼".into(),
        life: hero(app).combat.life,
        progress: world.get::<Progress>(player).unwrap().clone(),
        quests: world.get::<Quests>(player).unwrap().clone(),
        bag: world.get::<Bag>(player).unwrap().clone(),
        region: match visit(app).scene {
            Scene::Field(r) => Some(r),
            _ => None,
        },
        ..previous.map(|record| record.data).unwrap_or_default()
    };
    if visit(app).in_town() {
        staged.safe = Visit::local(hero(app)).to_array();
    }
    let mut dialogue = Dialogue::new(npc);
    let mut keys = ButtonInput::default();
    keys.press(Enter);
    assert_eq!(dialogue.input(&keys, &mut staged).unwrap(), Effect::None);
    assert!(matches!(
        dialogue.input(&keys, &mut staged).unwrap(),
        Effect::Save(_)
    ));
    let next = store.commit(ACTOR, revision, &staged).unwrap();
    let saved = store.load(ACTOR).unwrap().unwrap();
    assert_eq!(saved.revision, next);
    let restored = saved.data;
    assert_eq!(staged, restored);
    restored.quests.validate().unwrap();
    restored.progress.validate().unwrap();
    restored.bag.validate().unwrap();
    app.world_mut()
        .entity_mut(player)
        .insert((restored.quests, restored.progress, restored.bag));
}

#[derive(Default)]
struct Ledger {
    dead: HashSet<MobId>,
    combat_xp: [u64; 3],
    quests: u64,
    rewards: u64,
    gifts: u32,
    sand_gifted: u32,
    gold_spent: u64,
    sand_spent: u32,
    used: u32,
    deaths: u32,
    returns: u32,
    last_credit: u32,
}

impl Ledger {
    fn claim(&mut self, app: &mut App, task: Quest, tick: u32, store: &FileStore) {
        let player = local_entity(app);
        let d = task.details();
        if app.world().get::<Quests>(player).unwrap().ready(d.npc) == Some(task) {
            service(app, d.npc, store);
            let q = app.world().get::<Quests>(player).unwrap();
            assert_eq!(
                q.stage(task, app.world().get::<Progress>(player).unwrap().level),
                Stage::Done
            );
            assert_ne!(q.ready(d.npc), Some(task));
            if task == Quest::Cargo {
                assert_eq!(
                    app.world().get::<Bag>(player).unwrap().count(Item::Quest),
                    0
                );
            }
            println!("claim tick={tick} {task:?} xp={} gold={}", d.xp, d.gold);
            self.quests += d.xp;
            self.rewards += d.gold;
            assert!(Item::MEDICINES.contains(&d.goods.item) || d.goods.item == Item::Sand);
            if Item::MEDICINES.contains(&d.goods.item) {
                self.gifts += d.goods.count;
            } else {
                self.sand_gifted += d.goods.count;
            }
        }
    }

    fn depart(&mut self, app: &mut App, tick: u32, store: &FileStore) -> Actions {
        let player = local_entity(app);
        for task in Quest::at(crate::scene::City::Qingmo) {
            self.claim(app, task, tick, store);
        }
        let q = app.world().get::<Quests>(player).unwrap();
        let r = if !q.rescued() {
            Region::Chama
        } else if !q.pine_unlocked() {
            Region::Pine
        } else if !q.ferry_open() {
            Region::Reed
        } else {
            Region::Gorge
        };
        while let Some((fee, sand)) = app.world().get::<Progress>(player).unwrap().enhance_cost() {
            if app.world().get::<Quests>(player).unwrap().ready(Npc::Smith)
                == Some(Quest::FirstForge)
            {
                self.claim(app, Quest::FirstForge, tick, store);
            }
            let bag = app.world().get::<Bag>(player).unwrap();
            if bag.gold < fee || bag.count(Item::Sand) < sand {
                break;
            }
            service(app, Npc::Smith, store);
            self.gold_spent += fee;
            self.sand_spent += sand;
        }
        app.world_mut()
            .get_mut::<Hero>(player)
            .unwrap()
            .relocate(Hero::in_town(r.gate()));
        println!(
            "depart tick={tick} {r:?} +{}",
            app.world().get::<Progress>(player).unwrap().enhancement
        );
        interact()
    }

    fn audit(&mut self, app: &App, tick: u32, life: i32, scene: Scene, level: u16) {
        let player = local_entity(app);
        let b = app.world().get::<Bag>(player).unwrap();
        self.used += u32::from(b.medicine_cd == MEDICINE_TICKS);
        self.deaths += u32::from(life > 0 && hero(app).combat.life == 0);
        self.returns += u32::from(matches!(scene, Scene::Field(_)) && visit(app).in_town());
        for m in mobs(app).iter().filter(|m| m.hp == 0 && m.fallen == 20) {
            if self.dead.insert(m.id()) && crate::balance::field_rewards_allowed(level, m.level) {
                self.last_credit = tick;
                let rank = m.kind.rank();
                let bucket = match rank {
                    EnemyRank::Normal => 0,
                    EnemyRank::Enhanced => 1,
                    EnemyRank::Elite | EnemyRank::Leader | EnemyRank::Boss => 2,
                };
                self.combat_xp[bucket] += rank.experience(m.level);
            }
        }
    }

    fn report(&self, app: &App, tick: u32, segment: u32) {
        let p = app.world().get::<Progress>(local_entity(app)).unwrap();
        let b = app.world().get::<Bag>(local_entity(app)).unwrap();
        let total = (1..p.level)
            .map(|level| Progress { level, ..default() }.needed())
            .sum::<u64>()
            + p.xp;
        assert_eq!(self.combat_xp.iter().sum::<u64>() + self.quests, total);
        let meds = Item::MEDICINES.map(|i| b.count(i)).iter().sum::<u32>();
        let seconds = f64::from(tick) / f64::from(SECOND);
        let gold_looted = b.gold + self.gold_spent - self.rewards;
        let sand_looted = b.count(Item::Sand) + self.sand_spent - self.sand_gifted;
        let meds_looted = meds + self.used - self.gifts;
        println!(
            "mixed tick={tick} segment={segment} seconds={seconds:.2} level={} xp={total} kills={} ordinary={} enhanced={} elite_boss={} quests={} gold={} gold_looted={gold_looted} reward_gold={} spent={} sand={} sand_looted={sand_looted} forged={} meds={meds} meds_looted={meds_looted} gifted={} used={} deaths={} returns={} weapon={} qigong={:?}",
            p.level,
            self.dead.len(),
            self.combat_xp[0],
            self.combat_xp[1],
            self.combat_xp[2],
            self.quests,
            b.gold,
            self.rewards,
            self.gold_spent,
            b.count(Item::Sand),
            self.sand_spent,
            self.gifts,
            self.used,
            self.deaths,
            self.returns,
            p.enhancement,
            p.qigong,
        );
    }
}

// Record every frame only for the short control run. Mob IDs are global
// allocation IDs and deliberately differ between independent simulations.
type Frame = (Scene, Vec3, i32, u16, usize, Progress, Bag, Quests);

fn run(goal: u16, full_updates: bool) -> (Vec<Frame>, App, u32) {
    let mut app = simulation();
    if !full_updates {
        app.edit_schedule(FixedUpdate, |schedule| {
            schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
        });
    }
    app.add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    let player = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Character::swordsman(ACTOR, "隼", WeaponId(1)),
            Hero::in_town(town::SPAWN),
            Visit::start(),
            Bag {
                auto: 50,
                ..default()
            },
        ))
        .id();
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let start = app.world().resource::<Time<Fixed>>().elapsed();
    let clock = Instant::now();
    let mut ledger = Ledger::default();
    let mut patrol = Patrol::default();
    let mut previous = 0;
    let mut frames = Vec::new();
    let folder =
        std::env::temp_dir().join(format!("swordman-campaign-{goal}-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let store = FileStore::new(folder.clone());
    for tick in 1..=48 * 60 * MINUTE {
        let scene = visit(&app).scene;
        let life = hero(&app).combat.life;
        let level = app.world().get::<Progress>(player).unwrap().level;
        let actions = if let Scene::Field(r) = scene {
            if r == Region::Chama
                && !app.world().get::<Quests>(player).unwrap().rescued()
                && residents::nearby(hero(&app), visit(&app)) == Some(Npc::Driver)
            {
                service(&mut app, Npc::Driver, &store);
                println!("rescue tick={tick}");
            }
            patrol.hunt(&app, r, tick)
        } else {
            assert_eq!(scene, Scene::Town);
            patrol = Patrol {
                since: tick,
                ..default()
            };
            ledger.depart(&mut app, tick, &store)
        };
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
            // All Avian geometry here is static. Keep the warmed query pipeline,
            // advancing the actual fixed simulation without window/update schedules.
            let mut time = app.world_mut().resource_mut::<Time<Fixed>>();
            let dt = time.timestep();
            time.advance_by(dt);
            app.world_mut().run_schedule(FixedUpdate);
        }
        ledger.audit(&app, tick, life, scene, level);
        let p = app.world().get::<Progress>(player).unwrap();
        if p.level != level
            || tick.is_multiple_of(5 * MINUTE)
            || tick - ledger.last_credit > 2 * MINUTE
        {
            let pos = match visit(&app).scene {
                Scene::Field(r) => feet(&app).xz() - r.origin().xz(),
                _ => Visit::local(hero(&app)),
            };
            println!(
                "progress tick={tick} level={} scene={:?} pos={pos:?} hp={} next={} wall={:.1}s",
                p.level,
                visit(&app).scene,
                hero(&app).combat.life,
                patrol.next,
                clock.elapsed().as_secs_f32()
            );
            assert!(
                tick - ledger.last_credit <= 2 * MINUTE,
                "no kills for two minutes"
            );
        }
        if p.level != level {
            let mut p = app.world_mut().get_mut::<Progress>(player).unwrap();
            while p.points() > 0 {
                let index = if p.qigong[6] < 3 {
                    6
                } else if p.qigong[0] < 20 {
                    0
                } else if p.qigong[14] < 20 {
                    14
                } else {
                    8
                };
                p.train(index).unwrap();
            }
            let mut bag = app.world_mut().get_mut::<Bag>(player).unwrap();
            bag.quick = [Item::LargePill, Item::SmallPill, Item::Jinchuang]
                .into_iter()
                .find(|&i| bag.count(i) > 0)
                .unwrap_or_default();
            ledger.report(&app, tick, tick - previous);
            previous = tick;
        }
        let p = app.world().get::<Progress>(player).unwrap();
        let q = app.world().get::<Quests>(player).unwrap();
        if goal == 3 {
            frames.push((
                visit(&app).scene,
                feet(&app),
                hero(&app).combat.life,
                hero(&app).recall.ticks,
                ledger.dead.len(),
                p.clone(),
                app.world().get::<Bag>(player).unwrap().clone(),
                q.clone(),
            ));
        }
        let last = if goal == 50 {
            Quest::Gorge
        } else {
            Quest::Wolves
        };
        if p.level >= goal && q.stage(last, p.level) == Stage::Done {
            let time = app.world().resource::<Time<Fixed>>();
            assert_eq!(time.elapsed() - start, time.timestep() * tick);
            if goal == 50 {
                assert!(
                    Quest::ALL
                        .into_iter()
                        .all(|task| q.stage(task, p.level) == Stage::Done)
                );
                assert_eq!(
                    ledger.quests,
                    Quest::at(crate::scene::City::Qingmo)
                        .into_iter()
                        .filter(|&task| q.stage(task, p.level) == Stage::Done)
                        .map(|task| task.details().xp)
                        .sum::<u64>()
                );
                assert_eq!(
                    app.world().get::<Bag>(player).unwrap().count(Item::Quest),
                    0
                );
            }
            q.validate().unwrap();
            p.validate().unwrap();
            app.world().get::<Bag>(player).unwrap().validate().unwrap();
            std::fs::remove_dir_all(folder).unwrap();
            return (frames, app, tick);
        }
    }
    panic!("campaign did not reach Lv.{goal}");
}

#[test]
fn fixed_campaign_matches_full_updates_through_wolf_bounty_and_reentry() {
    let reference = run(3, true).0;
    let fixed = run(3, false).0;
    assert_eq!(reference.len(), fixed.len());
    for (tick, (a, b)) in reference.iter().zip(&fixed).enumerate() {
        assert_eq!(a, b, "first divergent campaign tick {}", tick + 1);
    }
}

#[test]
#[ignore = "Fresh character to Lv.50, all six chapter-one commissions"]
fn campaign_50() {
    drop(run(50, false));
}

pub(super) fn fresh() -> (App, u32) {
    let (_, app, tick) = run(50, false);
    (app, tick)
}
