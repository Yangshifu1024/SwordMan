//! Run explicitly with --ignored --nocapture. Production physics, commands,
//! damage, respawns, loot and medicine. No renderer, disk saves or UI latency.
use super::*;
use crate::{
    character::{Character, CharacterId, LocalPlayer, WeaponId},
    input::{Actions, InputQueue, PlayerCommand, SlotInput, Travel},
    inventory::{Bag, EnemyRank, Item, MEDICINE_TICKS},
    progression::Progress,
    quests::{Npc, Quests},
    scene::Region,
    town::Visit,
};
use std::{collections::HashSet, time::Instant};

const TICKS: u64 = 60 * 60 * 30;
const ACTOR: CharacterId = CharacterId(1);
const REGION: Region = Region::Chama;

// South gate, wagon, slope, tea and the wolf king, back along the fork,
// then the shed and pines. Reverse the route at the current level limit.
const ROUTE: &[(f32, f32)] = &[
    (-6., 24.),
    (-17., 38.),
    (-20., 50.),
    (-9., 62.),
    (-20., 50.),
    (-38., 46.),
    (-61., 48.),
    (-73., 56.),
    (-78., 61.),
    (-68., 72.),
    (-57., 84.),
    (-52., 81.),
    (-57., 84.),
    (-68., 72.),
    (-73., 56.),
    (-61., 48.),
    (-38., 46.),
    (-20., 50.),
    (-9., 62.),
    (0., 74.),
    (15., 90.),
    (7., 104.),
    (15., 90.),
    (29., 83.),
    (39., 73.),
    (47., 88.),
    (38., 104.),
    (53., 104.),
    (65., 128.),
    (77., 134.),
    (53., 118.),
];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Mode {
    #[default]
    Hunt,
    Mixed,
    Basic,
}

#[derive(Default)]
struct Patrol {
    next: usize,
    reverse: bool,
    since: u64,
    mode: Mode,
    delivered: u32,
}

impl Patrol {
    fn field(&mut self, app: &App, level: u16, tick: u64, returning: bool) -> Actions {
        let h = hero(app);
        let p = feet(app);
        if h.combat.life == 0 {
            return Actions {
                travel: Some(Travel::Interact),
                ..default()
            };
        }
        let local = (p - REGION.origin()).xz();
        let target = mobs(app)
            .iter()
            .filter(|m| m.hp > 0)
            .map(|m| (m.pos - p).xz())
            .filter(|d| d.length_squared() < 6.5 * 6.5 && REGION.clear_line(local, local + *d))
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        let mut a = Actions::default();
        if let Some(d) = target {
            self.since = tick;
            let near = d.length() < 3.1;
            let ready =
                self.mode != Mode::Basic && h.combat.cooldown[1] == 0 && h.combat.swing.is_none();
            if near && ready && h.grounded {
                a.jump = true;
            } else if near && ready {
                a.slots[1] = SlotInput {
                    pressed: true,
                    held: true,
                };
            } else if d.length() < 2.2 && !ready {
                a.slots[0].held = true;
            }
            a.direction = d.normalize_or_zero().round();
        } else if returning {
            if h.recall.ticks == 0 {
                a.travel = Some(Travel::ReturnToInn);
            }
        } else {
            let end = match level {
                1..=3 => 4,
                4..=6 => 17,
                7..=9 => 26,
                _ => ROUTE.len() - 1,
            };
            let mut d = Vec2::from(ROUTE[self.next]) - local;
            if d.length() < 2. || tick - self.since >= 480 {
                self.since = tick;
                if self.next >= end {
                    self.reverse = true;
                } else if self.next <= 2 {
                    self.reverse = false;
                }
                if self.reverse {
                    self.next -= 1;
                } else {
                    self.next += 1;
                }
                d = Vec2::from(ROUTE[self.next]) - local;
            }
            a.direction = d.normalize_or_zero().round();
            a.jump = h.grounded && tick - self.since > 120 && tick.is_multiple_of(60);
        }
        a
    }

    fn input(&mut self, app: &mut App, tick: u64) -> Actions {
        let player = local_entity(app);
        let q = app.world().get::<Quests>(player).unwrap();
        let level = app.world().get::<Progress>(player).unwrap().level;
        let task = q.ready(Npc::Inn).filter(|_| self.mode == Mode::Mixed);
        if !visit(app).in_town() {
            return self.field(app, level, tick, task.is_some());
        }
        self.next = 0;
        self.since = tick;
        self.reverse = false;
        let pos = Visit::local(hero(app));
        if let Some(task) = task {
            if crate::residents::nearby(hero(app), visit(app)) != Some(Npc::Inn) {
                return Actions {
                    direction: (Npc::Inn.position() - pos).normalize_or_zero().round(),
                    ..default()
                };
            }
            let world = app.world_mut();
            let (mut q, mut p, mut b) = world
                .query::<(&mut Quests, &mut Progress, &mut Bag)>()
                .get_mut(world, player)
                .unwrap();
            q.deliver(task, Npc::Inn, &mut p, &mut b).unwrap();
            self.delivered += 1;
            println!("task={} tick={tick}", task.name());
        }
        let d = REGION.gate() - pos;
        if d.length() < 3. {
            Actions {
                travel: Some(Travel::Interact),
                ..default()
            }
        } else {
            Actions {
                direction: d.normalize_or_zero().round(),
                ..default()
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Goal {
    HalfHour,
    Level15,
}

fn run(mode: Mode, goal: Goal) {
    let label = format!("{mode:?}");
    let mut app = simulation();
    app.add_systems(
        Startup,
        (town::simulation_colliders, crate::terrain::colliders),
    );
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
    let started = app.world().resource::<Time<Fixed>>().elapsed();
    let clock = Instant::now();
    let mut patrol = Patrol { mode, ..default() };
    let mut dead = HashSet::new();
    let mut rolls = Bag::default();
    let (mut elite, mut potions, mut sand, mut elite_sand, mut used, mut regen) =
        (0, 0, 0, 0, 0, 0);
    let (mut deaths, mut returns, mut field_ticks, mut peak_ai) = (0, 0, 0, 0);
    let mut total = 0;
    let mut times = Vec::with_capacity(TICKS as usize);
    let mut waves = Vec::new();
    let mut peak_wave = 0;
    let mut ticks = 0;
    // Stop a stalled milestone run after 90 simulated minutes.
    let limit = if goal == Goal::HalfHour {
        TICKS
    } else {
        3 * TICKS
    };
    for tick in 1..=limit {
        ticks = tick;
        let p = app.world().get::<Progress>(player).unwrap();
        let (level, xp, needed) = (p.level, p.xp, p.needed());
        let life = hero(&app).combat.life;
        let field = !visit(&app).in_town();
        let input = patrol.input(&mut app, tick);
        app.world_mut()
            .resource_mut::<InputQueue>()
            .submit(PlayerCommand {
                actor: ACTOR,
                sequence: tick,
                actions: input,
            });
        let timer = Instant::now();
        app.update();
        let micros = timer.elapsed().as_micros();
        times.push(micros);
        let v = visit(&app);
        let h = hero(&app);
        let b = app.world().get::<Bag>(player).unwrap();
        let p = app.world().get::<Progress>(player).unwrap();
        let drank = b.medicine_cd == MEDICINE_TICKS;
        used += u32::from(drank);
        returns += u32::from(field && v.in_town());
        deaths += u32::from(life > 0 && h.combat.life == 0);
        total += if p.level == level {
            p.xp - xp
        } else {
            needed - xp + p.xp
        };
        if !v.in_town() {
            field_ticks += 1;
            let arena = arena_for(&app, player);
            peak_ai = peak_ai.max(arena.wild.as_ref().unwrap().full_ai);
            // Replaying the production loot rolls on an isolated bag includes
            // the drops left behind. Check both cursors against the real bag.
            let before = dead.len();
            for m in arena.mobs.iter().filter(|m| m.hp == 0 && m.fallen == 20) {
                if !dead.insert(m.id()) {
                    continue;
                }
                let rank = m.kind.rank();
                elite += u32::from(rank == EnemyRank::Elite);
                if !crate::balance::field_rewards_allowed(level, m.level) {
                    continue;
                }
                for stack in rolls.field_loot(rank, m.level) {
                    match stack.item {
                        Item::Jinchuang => potions += stack.count,
                        Item::Sand => {
                            sand += stack.count;
                            if rank == EnemyRank::Elite {
                                elite_sand += stack.count;
                            }
                        }
                        _ => {}
                    }
                }
            }
            assert_eq!((rolls.rng, rolls.pity), (b.rng, b.pity));
            let kills = dead.len() - before;
            if h.combat.wave.is_some_and(|(_, t)| t == 0) && kills > 1 {
                waves.push(micros);
                peak_wave = peak_wave.max(kills);
            }
            // Positive life change excluding the fixed 50 HP dose. Same-tick
            // incoming damage can reduce this conservative recovery measure.
            regen += (h.combat.life - life - 50 * i32::from(drank)).max(0);
        }
        if tick.is_multiple_of(18_000) || p.level != level {
            println!(
                "{label} tick={tick} level={} xp={total} kills={} life={} pos={:?} next={} time={:.2}s",
                p.level,
                dead.len(),
                h.combat.life,
                (feet(&app) - REGION.origin()).xz(),
                patrol.next,
                clock.elapsed().as_secs_f64()
            );
        }
        if goal == Goal::Level15 && p.level >= 15 {
            break;
        }
        if p.points() > 0 {
            let mut p = app.world_mut().get_mut::<Progress>(player).unwrap();
            while p.points() > 0 {
                let index = if mode != Mode::Basic && p.qigong[6] == 0 {
                    6
                } else {
                    0
                };
                p.train(index).unwrap();
            }
        }
    }
    let time = app.world().resource::<Time<Fixed>>();
    assert_eq!(time.elapsed() - started, time.timestep() * ticks as u32);
    let b = app.world().get::<Bag>(player).unwrap();
    let p = app.world().get::<Progress>(player).unwrap();
    println!(
        "{label} ticks={ticks} field={field_ticks} kills={} elite={elite} peak_ai={peak_ai} level={} xp={total} gold={} drugs_dropped={potions} used={used} left={} regen={regen} sand_dropped={sand} elite_sand={elite_sand} sand_bag={} returns={returns} deaths={deaths} elapsed={:.2}s",
        dead.len(),
        p.level,
        b.gold,
        b.count(Item::Jinchuang),
        b.count(Item::Sand),
        clock.elapsed().as_secs_f64()
    );
    assert!(dead.len() > 100 && total > 1_000);
    assert!(field_ticks > ticks * 9 / 10);
    assert_eq!(patrol.delivered, u32::from(mode == Mode::Mixed));
    if goal == Goal::Level15 {
        assert_eq!(p.level, 15, "{label} failed to reach the first milestone");
        let rate = total as f64 * 60. * 3600. / ticks as f64;
        println!(
            "{label} observed_seconds={:.2} xp_per_hour={rate:.2}",
            ticks as f64 / 60.
        );
        for level in [15, 50, 100, 150, 200] {
            let cost: u64 = (1..level)
                .map(|level| Progress { level, ..default() }.needed())
                .sum();
            if level == 15 {
                assert_eq!(cost + p.xp, total);
            } else {
                println!(
                    "{label} estimate level={level} cost={cost} constant_rate_hours={:.4}",
                    cost as f64 / rate
                );
            }
        }
    }
    for (kind, mut samples) in [("app.update", times), ("plunge 2+", waves)] {
        if samples.is_empty() {
            continue;
        }
        samples.sort_unstable();
        let n = samples.len();
        println!(
            "{label} {kind} count={n} p50_us={} p95_us={} p99_us={} peak_wave={peak_wave}",
            samples[n / 2],
            samples[95 * n / 100],
            samples[99 * n / 100]
        );
    }
    if mode == Mode::Mixed {
        assert!(returns > deaths);
    }
    b.validate().unwrap();
    p.validate().unwrap();
}

#[test]
#[ignore = "30 minutes at 60 Hz, real terrain and first chapter enemies"]
fn endurance_pure_hunt() {
    run(Mode::Hunt, Goal::HalfHour);
}

#[test]
#[ignore = "30 minutes including the wolf bounty and trip to the inn"]
fn endurance_with_quest() {
    run(Mode::Mixed, Goal::HalfHour);
}

#[test]
#[ignore = "30 minutes using only J and no regeneration skill"]
fn endurance_basic_attacks() {
    run(Mode::Basic, Goal::HalfHour);
}

#[test]
#[ignore = "Fresh character to Lv.15 without quest rewards"]
fn milestone_15_pure_hunt() {
    run(Mode::Hunt, Goal::Level15);
}

#[test]
#[ignore = "Fresh character to Lv.15 including the wolf bounty"]
fn milestone_15_with_quest() {
    run(Mode::Mixed, Goal::Level15);
}
