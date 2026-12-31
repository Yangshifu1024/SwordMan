//! The original trial rules run once per occupied room. Resolve everyone's
//! payout against private copies before advancing the shared finish state.
use super::*;
use crate::endgame::{Trial, arena::Phase, rewards};

impl Realm {
    pub(super) fn advance_challenges(&mut self) {
        let world = self.app.world_mut();
        let mut rooms = BTreeMap::<Scene, Vec<u64>>::new();
        for (&id, p) in &self.players {
            let scene = world.get::<Visit>(p.entity).unwrap().scene;
            if matches!(scene, Scene::Trial(..)) {
                rooms.entry(scene).or_default().push(id);
            }
        }
        if rooms.is_empty() {
            return;
        }
        world.resource_scope(|world, mut arenas: Mut<Arenas>| {
            for (scene, ids) in rooms {
                let Scene::Trial(_, kind) = scene else {
                    continue;
                };
                let arena = arenas.get_mut(scene);
                let Some(run) = arena.trial.as_mut() else {
                    continue;
                };
                if run.raid {
                    continue;
                }
                let mut first = true;
                for &id in &ids {
                    let mut hero = world.get_mut::<Hero>(self.players[&id].entity).unwrap();
                    hero.combat.kills.clear();
                    if hero.combat.life <= 0 {
                        continue;
                    }
                    run.step_actor(scene, &mut hero, &mut arena.mobs, first);
                    first = false;
                }
                if run.phase != Phase::Pay {
                    continue;
                }
                let mut staged = vec![];
                for &id in &ids {
                    let player = &self.players[&id];
                    let e = world.entity(player.entity);
                    let mut data = Profile {
                        bag: e.get::<Bag>().unwrap().clone(),
                        progress: e.get::<Progress>().unwrap().clone(),
                        endgame: player.ledger.clone(),
                        ..default()
                    };
                    #[cfg(not(headless))]
                    let rates = [1; 3];
                    #[cfg(headless)]
                    let rates = world
                        .get_resource::<operator::Operations>()
                        .map_or([1; 3], |ops| ops.trial_rates(id, false));
                    match rewards::award_with_rates(&mut data, kind, run.floor, run.route, rates) {
                        Ok(msg) => staged.push((id, data, msg)),
                        Err(err) => {
                            world.get_mut::<Journal>(player.entity).unwrap().note(err);
                            run.phase = Phase::Blocked;
                            break;
                        }
                    }
                }
                if run.phase == Phase::Blocked {
                    continue;
                }
                for (id, data, msg) in staged {
                    let player = self.players.get_mut(&id).unwrap();
                    player.ledger = data.endgame;
                    let mut e = world.entity_mut(player.entity);
                    e.insert((data.progress, data.bag));
                    e.get_mut::<Journal>().unwrap().note(msg);
                }
                if kind == Trial::Wind {
                    run.cooldown[run.route as usize] = 900;
                    run.phase = Phase::Explore;
                } else {
                    run.phase = Phase::Cleared;
                }
            }
        });
    }
}

// Same UTC quarter-hour on every line. Only the account host supplies
// persistent character records, never trust a client-provided event id.
#[derive(Default)]
pub(super) struct Raid {
    round: u64,
    room: Option<Scene>,
    finished: bool,
    hits: BTreeMap<u64, (u64, u64)>,
}
impl Raid {
    pub(super) fn damage(&self, id: u64) -> u64 {
        self.hits.get(&id).map_or(0, |x| x.0)
    }
}
impl Realm {
    pub(super) fn join_raid(&mut self, id: u64) {
        self.rotate();
        if self.raid.finished || self.players[&id].last_raid >= self.raid.round {
            self.players
                .get_mut(&id)
                .unwrap()
                .social
                .note("本轮已结束或已领取，下一刻钟再来");
            return;
        }
        let active = self
            .raid
            .room
            .filter(|&room| self.app.world().resource::<Arenas>().active_group(room));
        let scene = self.group_room(&[id], Trial::Wind, active);
        if active.is_none() {
            self.raid.room = Some(scene);
            self.raid.hits.clear();
            let mut arenas = self.app.world_mut().resource_mut::<Arenas>();
            let a = arenas.get_mut(scene);
            let r = a.trial.as_mut().unwrap();
            r.raid = true;
            r.phase = Phase::Fight;
            crate::endgame::arena::spawn(
                &mut a.mobs,
                Trial::Wind,
                crate::wild::Kind::Arbiter,
                vec2(0., -7.),
                180_000,
            );
            for p in self.players.values_mut() {
                p.social.note("世界首领已现身 · 点击首领图标加入风雷原")
            }
        }
    }
    fn rotate(&mut self) {
        let round = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            / 900;
        if self.raid.round >= round {
            return;
        }
        let announce = self.raid.round != 0;
        if let Some(scene) = self.raid.room
            && self.app.world().resource::<Arenas>().active_group(scene)
        {
            let mut arenas = self.app.world_mut().resource_mut::<Arenas>();
            let room = arenas.get_mut(scene);
            room.mobs.clear();
            room.trial.as_mut().unwrap().phase = Phase::Cleared;
        }
        self.raid = Raid { round, ..default() };
        if announce {
            for p in self.players.values_mut() {
                p.social.note("新一轮世界首领开放 · 满级后在城内参加")
            }
        }
    }
    pub(super) fn advance_raid(&mut self) {
        self.rotate();
        let Some(scene) = self.raid.room.filter(|_| !self.raid.finished) else {
            return;
        };
        let world = self.app.world_mut();
        if !world.resource::<Arenas>().active_group(scene) {
            return;
        }
        let mob = &world.resource::<Arenas>().get(scene).mobs[0];
        let (dead, pos, key) = (mob.hp <= 0, mob.pos, mob.id());
        if dead {
            self.raid.finished = true;
            world
                .resource_mut::<Arenas>()
                .get_mut(scene)
                .trial
                .as_mut()
                .unwrap()
                .phase = Phase::Cleared;
        }
        #[cfg(headless)]
        let operations = world.get_resource::<operator::Operations>().cloned();
        for (&id, p) in &mut self.players {
            let mut e = world.entity_mut(p.entity);
            if dead {
                p.social.note("天衡执令使已被击败 · 本线本轮结束")
            }
            if e.get::<Visit>().unwrap().scene != scene {
                continue;
            }
            let mut h = e.get_mut::<Hero>().unwrap();
            h.combat.kills.clear();
            for &(mob, amount) in &h.combat.damage_log {
                if mob == key && amount > 0 {
                    let hit = self.raid.hits.entry(id).or_default();
                    hit.0 += amount as u64;
                    hit.1 = self.tick;
                }
            }
            if !dead
                || p.last_raid >= self.raid.round
                || h.combat.life <= 0
                || h.feet(1.).distance(pos) > 20.
                || !self
                    .raid
                    .hits
                    .get(&id)
                    .is_some_and(|(_, at)| self.tick - *at <= 1800)
            {
                continue;
            }
            #[cfg(not(headless))]
            let rates = [1u32; 3];
            #[cfg(headless)]
            let rates = operations
                .as_ref()
                .map_or([1; 3], |ops| ops.trial_rates(id, true));
            let xp = 4000 * u64::from(rates[0]);
            let sand = 10 * rates[2];
            let Some(pending) = p.ledger.pending.checked_add(sand) else {
                continue;
            };
            p.last_raid = self.raid.round;
            p.ledger.pending = pending;
            p.ledger.claim(&mut e.get_mut::<Bag>().unwrap());
            e.get_mut::<Progress>().unwrap().gain(xp);
            e.get_mut::<Journal>()
                .unwrap()
                .note(format!("世界首领 · 巅峰 +{xp}  淬锋砂 +{sand}"));
        }
    }
}
