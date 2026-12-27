//! Two independent half-hours per region. Start at the same city gate, with
//! auto_long's equipment and medicine. No purchases, sales, stat allocation,
//! quest hand-ins or forced spawns during either sample.
use super::*;
use crate::{
    character::{CharacterId, LocalPlayer, WeaponId},
    inventory::{Bag, CAPACITY, MEDICINE_TICKS},
    town::Visit,
};

const WINDOW: u32 = 30 * 60 * 60;
const DOSES: u32 = 10;

struct Detour {
    fork: usize,
    post: Vec2,
    path: Vec<Vec2>,
    departed: Option<u32>,
    trips: Vec<u32>,
}

impl Detour {
    fn new(r: Region) -> Self {
        let roads = terrain::routes(r);
        // The palace's elite guards the approach beyond the normal patrol.
        // Turn back at the guardian, well before entering the boss arena.
        let outward = match r {
            Region::Palace => &roads[0].0[8..=10],
            Region::Mine => &roads[1].0[..=3],
            _ => &roads[2].0[..=3],
        };
        let fork = roads[0].0.iter().position(|p| *p == outward[0]).unwrap();
        let path = outward[1..]
            .iter()
            .chain(outward.iter().rev().skip(1))
            .copied()
            .collect();
        Self {
            fork,
            post: r.origin().xz() + *outward.last().unwrap(),
            path,
            departed: None,
            trips: vec![],
        }
    }

    fn route(&mut self, patrol: &mut Patrol, tick: u32, local: Vec2, alive: bool) {
        // Insert the out-and-back only when passing the fork on the outward
        // leg with a live elite. Rejoin the original patrol at the same spot.
        let fork = self.fork;
        if patrol.back || local.distance(patrol.road[fork]) > 1.6 {
            return;
        }
        if let Some(start) = self.departed {
            if patrol.next == fork + self.path.len() {
                self.trips.push(tick - start);
                self.departed = None;
                patrol.road.drain(fork + 1..=patrol.next);
                patrol.next = fork;
                patrol.inspect.truncate(patrol.road.len());
            }
        } else if patrol.next == fork && alive {
            self.departed = Some(tick);
            patrol
                .road
                .splice(fork + 1..fork + 1, self.path.iter().copied());
            patrol.inspect.resize(patrol.road.len(), 0);
        }
    }
}

#[derive(Default)]
struct Ledger {
    xp: u64,
    gold: u64,
    sand: u32,
    medicine: u32,
}

impl Ledger {
    fn record(&mut self, rolls: &mut Bag, rank: EnemyRank, level: u16) {
        self.xp += rank.experience(level);
        for drop in rolls.field_loot(rank, level) {
            match drop.item {
                Item::Gold => self.gold += u64::from(drop.count),
                Item::Sand => self.sand += drop.count,
                item if Item::MEDICINES.contains(&item) => self.medicine += drop.count,
                _ => {}
            }
        }
    }
}

fn sample(r: Region, hunt_elite: bool) {
    let (profile, _, _) = auto_long::setup(r, DOSES);
    let mut app = simulation();
    app.edit_schedule(FixedUpdate, |s| {
        s.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    });
    app.add_systems(Startup, (town::simulation_colliders, terrain::colliders));
    let mut h = Hero::in_city(r.city(), r.gate());
    h.combat.life = profile.life;
    app.world_mut().spawn((
        LocalPlayer,
        Character::swordsman(CharacterId(1), &profile.name, WeaponId(1)),
        Visit::in_city(Beiming),
        h,
        profile.progress.clone(),
        profile.quests,
        profile.bag.clone(),
    ));
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    let mut patrol = Patrol::start(r, None, 1);
    let mut side = Detour::new(r);
    let mut seen = HashSet::new();
    let mut elite_death = None;
    let mut respawns = vec![];
    let mut kills = [0u32; 3];
    let mut rolls = profile.bag.clone();
    let mut generated = Ledger::default();
    let mut used = 0;
    let mut peak_slots = 0;
    let mut crossings = 0;
    let start = app.world().resource::<Time<Fixed>>().elapsed();
    for tick in 1..=WINDOW {
        let actions = if tick == 1 {
            act(Travel::Interact)
        } else {
            if hunt_elite {
                // Other elite camps can be alive during this officer's
                // cooldown. Track the post reached by the actual detour.
                let elite = mobs(&app)
                    .iter()
                    .find(|m| {
                        m.kind.rank() == EnemyRank::Elite
                            && m.home.is_some_and(|h| h.destination() == side.post)
                    })
                    .expect("no officer assigned to the detour");
                if elite.hp > 0
                    && let Some(death) = elite_death.take()
                {
                    let elapsed = tick - 1 - death;
                    assert!(
                        elapsed >= 60 * 60,
                        "{r:?} premature elite respawn at {elapsed}"
                    );
                    respawns.push(elapsed);
                }
                side.route(
                    &mut patrol,
                    tick,
                    (feet(&app) - r.origin()).xz(),
                    elite.hp > 0,
                );
            }
            let returning = patrol.back;
            let actions = patrol.hunt(&app, r, tick, false);
            crossings += u32::from(!returning && patrol.back);
            actions
        };
        let level = progress(&app).level;
        step(&mut app, tick, actions, false);
        assert_eq!(visit(&app).scene, Scene::Field(r));
        assert!(hero(&app).combat.life > 0, "{r:?} death at {tick}");
        let b = bag(&app);
        used += u32::from(b.medicine_cd == MEDICINE_TICKS);
        peak_slots = peak_slots.max(b.slots.len());
        for m in mobs(&app).iter().filter(|m| m.hp == 0 && m.fallen == 20) {
            if seen.insert(m.id()) {
                let rank = m.kind.rank();
                match rank {
                    EnemyRank::Normal => kills[0] += 1,
                    EnemyRank::Enhanced => kills[1] += 1,
                    EnemyRank::Elite => {
                        assert!(side.departed.is_some());
                        assert_eq!(m.home.unwrap().destination(), side.post);
                        kills[2] += 1;
                        elite_death = Some(tick);
                    }
                    _ => panic!("unexpected rank {rank:?}"),
                }
                if crate::balance::field_rewards_allowed(level, m.level) {
                    generated.record(&mut rolls, rank, m.level);
                }
            }
        }
        assert_eq!((b.rng, b.pity), (rolls.rng, rolls.pity));
    }
    let time = app.world().resource::<Time<Fixed>>();
    assert_eq!(time.elapsed() - start, time.timestep() * WINDOW);
    let b = bag(&app);
    let p = progress(&app);
    let level = profile.progress.level;
    let xp = (level..p.level)
        .map(|level| Progress { level, ..default() }.needed())
        .sum::<u64>()
        + p.xp;
    let gold = b.gold - profile.bag.gold;
    let sand = b.count(Item::Sand);
    let medicine = Item::MEDICINES.into_iter().map(|i| b.count(i)).sum::<u32>() + used - DOSES;
    let partial = side.departed.map(|t| WINDOW + 1 - t);
    println!(
        "north-economy map={r:?} detour={hunt_elite} lv={level} weapon={} ticks={WINDOW} crossings={crossings} kills={kills:?} xp={xp} gold={gold}/{} sand={sand}/{} medicine={medicine}/{} used={used} slots={peak_slots} respawn_ticks={respawns:?} roundtrip_ticks={:?} unfinished_ticks={partial:?}",
        p.enhancement, generated.gold, generated.sand, generated.medicine, side.trips
    );
    assert_eq!(xp, generated.xp);
    assert!(gold <= generated.gold && sand <= generated.sand && medicine <= generated.medicine);
    assert_eq!(p.qigong, profile.progress.qigong);
    assert_eq!(p.enhancement, profile.progress.enhancement);
    assert_eq!(b.quick, profile.bag.quick);
    assert!(peak_slots < CAPACITY);
    assert!(crossings >= 2, "stalled {r:?} {patrol:?}");
    assert_eq!(kills[2] > 0, hunt_elite);
    assert_eq!(!respawns.is_empty(), hunt_elite);
    assert_eq!(!side.trips.is_empty(), hunt_elite);
    p.validate().unwrap();
    b.validate().unwrap();
}

#[test]
#[ignore = "ten independent half-hour patrols: main road vs live elite detours"]
fn ordinary_vs_elites() {
    use Region::*;
    for r in [Frost, Lake, Mine, Ridge, Palace] {
        sample(r, false);
        sample(r, true);
    }
}
