use super::*;
use crate::endgame::Trial;
use std::collections::BTreeSet;

pub(super) struct Vote {
    members: Vec<(u64, String)>,
    line: u16,
    trial: Trial,
    expires: u64,
    ready: BTreeSet<u64>,
}
impl District {
    pub(super) fn eligible(&self, id: u64, line: u16) -> bool {
        if self.routes.get(&id) != Some(&line) {
            return false;
        }
        let r = &self.lines[&line];
        let p = &r.players[&id];
        let e = r.app.world().entity(p.entity);
        let h = e.get::<Hero>().unwrap();
        e.get::<Visit>().unwrap().in_town()
            && h.grounded
            && h.support_y.abs() <= 0.15
            && h.combat.life > 0
            && e.get::<Progress>().unwrap().level == 200
            && h.recall.ticks == 0
            && p.travel.combat == 0
    }
    pub(super) fn propose(&mut self, id: u64, t: Trial) {
        let members = self.player(id).social.party.clone();
        let line = self.routes[&id];
        if matches!(t, Trial::Tower | Trial::Wind)
            || members.len() < 2
            || members[0].0 != id
            || members
                .iter()
                .any(|m| !self.eligible(m.0, line) || self.player(m.0).social.proposal.is_some())
        {
            self.edit(id)
                .social
                .note("由队长发起，需全员满级、同线、城内脱战");
            return;
        }
        self.serial += 1;
        let token = self.serial;
        for &(i, _) in &members {
            self.edit(i).social.proposal = Some((token, t, i == id));
        }
        self.votes.insert(
            token,
            Vote {
                members,
                line,
                trial: t,
                expires: self.tick + 1800,
                ready: BTreeSet::from([id]),
            },
        );
    }
    pub(super) fn ready(&mut self, id: u64, token: u64, yes: bool) {
        if !self
            .player(id)
            .social
            .proposal
            .is_some_and(|p| p.0 == token)
        {
            return;
        }
        let Some(v) = self.votes.get_mut(&token) else {
            return;
        };
        if !yes {
            v.expires = 0;
            return;
        }
        v.ready.insert(id);
        self.edit(id).social.proposal = Some((token, self.votes[&token].trial, true));
    }
    pub(super) fn resolve_votes(&mut self) {
        for (token, v) in std::mem::take(&mut self.votes) {
            let valid = self.tick < v.expires
                && v.members.iter().all(|m| {
                    self.eligible(m.0, v.line)
                        && self.player(m.0).social.party == v.members
                        && self
                            .player(m.0)
                            .social
                            .proposal
                            .is_some_and(|p| p.0 == token)
                });
            if valid && v.ready.len() != v.members.len() {
                self.votes.insert(token, v);
                continue;
            }
            for &(id, _) in &v.members {
                if self.routes.contains_key(&id) {
                    let s = &mut self.edit(id).social;
                    s.proposal = None;
                    if !valid {
                        s.note("秘境准备取消，队伍或入场条件已变化")
                    }
                }
            }
            if valid {
                let r = self.lines.get_mut(&v.line).unwrap();
                let ids = v.members.iter().map(|m| m.0).collect::<Vec<_>>();
                r.group_room(&ids, v.trial, None);
            }
        }
    }
    pub(super) fn warp(&mut self, id: u64, target_id: u64) {
        if target_id == id || !self.routes.contains_key(&target_id) {
            self.edit(id).social.note("仅可传送至当前队伍中的在线队友");
            return;
        }
        let caller_party = self.player(id).social.party.clone();
        let Some((_, target_name)) = caller_party.iter().find(|(mid, _)| *mid == target_id) else {
            self.edit(id).social.note("仅可传送至当前队伍中的在线队友");
            return;
        };
        let target_name = target_name.clone();
        let from_line = self.routes[&id];
        let target_line = self.routes[&target_id];
        let (caller_scene, caller_local, caller_level, caller_north, caller_err) = {
            let realm = &self.lines[&from_line];
            let p = &realm.players[&id];
            let e = realm.app.world().entity(p.entity);
            let v = e.get::<Visit>().unwrap();
            let h = e.get::<Hero>().unwrap();
            let progress = e.get::<Progress>().unwrap();
            let quests = e.get::<Quests>().unwrap();
            let err = if matches!(v.scene, Scene::Court(_) | Scene::Trial(..)) {
                Some("当前场景无法传送至队友")
            } else if h.combat.life <= 0 {
                Some("败北后无法传送")
            } else if !h.grounded {
                Some("请在地面落稳后再传送")
            } else if h.recall.ticks > 0 {
                Some("归燕诀施展中")
            } else if crate::recall::in_boss_fight(
                h,
                realm.app.world().resource::<Arenas>().get(v.scene),
            ) {
                Some("决战中无法传送")
            } else if h.combat.stop > 0 || h.combat.busy() {
                Some("请等待招式或硬直结束")
            } else if from_line != target_line && p.travel.combat > 0 {
                Some("跨线传送需连续脱战五秒")
            } else {
                None
            };
            (
                v.scene,
                v.position(h),
                progress.level,
                quests.north_open(),
                err,
            )
        };
        if let Some(msg) = caller_err {
            self.edit(id).social.note(msg);
            return;
        }
        let (target_scene, target_local, target_err) = {
            let realm = &self.lines[&target_line];
            let p = &realm.players[&target_id];
            let e = realm.app.world().entity(p.entity);
            let v = e.get::<Visit>().unwrap();
            let h = e.get::<Hero>().unwrap();
            let err = if crate::waypoints::Point::at(v.scene).is_none() {
                Some("队友正在演武场或秘境中，无法传送")
            } else if h.combat.life <= 0 {
                Some("队友已败北，暂无法传送")
            } else {
                None
            };
            (v.scene, v.position(h), err)
        };
        if let Some(msg) = target_err {
            self.edit(id).social.note(msg);
            return;
        }
        let gate = target_scene.home().coach_level();
        if caller_level < gate {
            let msg = format!("需达到 Lv.{gate} 才可前往{}", target_scene.home().name());
            self.edit(id).social.note(&msg);
            return;
        }
        if target_scene == Scene::Field(crate::scene::Region::Gorge) && !caller_north {
            self.edit(id).social.note("请先查明沉砚峡北闸的两条线索");
            return;
        }
        if from_line == target_line
            && caller_scene == target_scene
            && caller_local.distance(target_local) <= crate::multiplayer::WARP_RADIUS
        {
            self.edit(id).social.note("已在队友身旁");
            return;
        }
        if from_line != target_line && !self.available(target_line) {
            self.edit(id).social.note("队友所在分线已满，暂无法前往");
            return;
        }
        let (landing_pos, landing_y) = warp_landing(target_scene, target_local);
        self.pending.remove(&id);
        self.party_dirty = true;
        if from_line != target_line {
            self.transfer_line(id, from_line, target_line, target_scene);
        } else if caller_scene != target_scene {
            let world = self.lines.get_mut(&from_line).unwrap().app.world_mut();
            let mut arenas = world.resource_mut::<Arenas>();
            arenas
                .get_mut(caller_scene)
                .arrows
                .retain(|a| a.owner.0 != id);
            arenas.get_mut(target_scene);
        }
        let realm = self.lines.get_mut(&target_line).unwrap();
        let entity = realm.players[&id].entity;
        let mut dest = match target_scene {
            Scene::Field(r) => Hero::field(r, landing_pos),
            _ => Hero::in_city(target_scene, landing_pos),
        };
        if landing_y > 0. {
            dest.lift_to(landing_y);
        }
        {
            let world = realm.app.world_mut();
            world.get_mut::<Hero>(entity).unwrap().relocate(dest);
            *world.get_mut::<Visit>(entity).unwrap() = Visit {
                scene: target_scene,
                ..default()
            };
        }
        let player = realm.players.get_mut(&id).unwrap();
        player.travel.clear_source();
        if target_scene.is_city() {
            player.safe = landing_pos;
        } else if caller_scene.home() != target_scene.home() {
            player.safe = target_scene.home().arrival();
        }
        let note = if from_line != target_line {
            format!(
                "已前往 {} 线 · {} 队友 {} 身旁",
                target_line,
                target_scene.label(),
                target_name
            )
        } else {
            format!("已传送至队友 {} 身旁", target_name)
        };
        player.social.note(&note);
        realm.force.insert(id);
    }
}
fn warp_landing(scene: Scene, target_local: Vec2) -> (Vec2, f32) {
    let d = std::f32::consts::FRAC_1_SQRT_2;
    let dirs = [
        vec2(1., 0.),
        vec2(0., 1.),
        vec2(-1., 0.),
        vec2(0., -1.),
        vec2(d, d),
        vec2(-d, d),
        vec2(-d, -d),
        vec2(d, -d),
    ];
    match scene {
        Scene::Field(r) => {
            for radius in [1.6, 2.4, 3.2] {
                for d in dirs {
                    let p = target_local + d * radius;
                    if r.walkable(p) && crate::auto::navigation::passable(scene, target_local, p) {
                        return (p, crate::terrain::height(r, p));
                    }
                }
            }
            for radius in [0.0, 1.6, 2.4, 3.2, 4.5] {
                if radius == 0.0 {
                    if r.walkable(target_local) {
                        return (target_local, crate::terrain::height(r, target_local));
                    }
                    continue;
                }
                for d in dirs {
                    let p = target_local + d * radius;
                    if r.walkable(p) {
                        return (p, crate::terrain::height(r, p));
                    }
                }
            }
            (
                crate::waypoints::Point::at(scene).map_or(r.entry(), |pt| pt.pos),
                0.,
            )
        }
        _ if scene.is_city() => {
            for radius in [1.6, 2.4, 3.2] {
                for d in dirs {
                    let p = target_local + d * radius;
                    if crate::town::arrivals_clear(scene, p)
                        && crate::auto::navigation::passable(scene, target_local, p)
                    {
                        return (p, 0.);
                    }
                }
            }
            if crate::town::arrivals_clear(scene, target_local) {
                return (target_local, 0.);
            }
            for radius in [1.6, 2.4, 3.2, 4.8] {
                for d in dirs {
                    let p = target_local + d * radius;
                    if crate::town::arrivals_clear(scene, p) {
                        return (p, 0.);
                    }
                }
            }
            (scene.home().arrival(), 0.)
        }
        _ => (target_local, 0.),
    }
}
impl Realm {
    pub(in crate::authority) fn group_room(
        &mut self,
        ids: &[u64],
        t: Trial,
        mut room: Option<Scene>,
    ) -> Scene {
        let world = self.app.world_mut();
        world.resource_scope(|world, mut arenas: Mut<Arenas>| {
            let mut query = world.query::<(&mut Visit, &mut Hero, &Progress)>();
            let mut occupied = Vec::new();
            if let Some(scene) = room {
                for (visit, h, _) in query.iter(world) {
                    if visit.scene == scene {
                        occupied.push(visit.position(h));
                    }
                }
            }
            for (slot, id) in ids.iter().enumerate() {
                let player = self.players.get_mut(id).unwrap();
                let (mut v, mut h, p) = query.get_mut(world, player.entity).unwrap();
                let point = v.position(&h);
                if let Some(scene) = room {
                    v.court_origin = v.home();
                    v.scene = scene;
                    v.reading = false;
                    // Keep the original entrance and avoid dropping a teammate
                    // on the leader or on a switch. Raid players may return in
                    // any order, so choose an empty place on the south apron.
                    let spawn = if t == Trial::Wind {
                        (0..104)
                            .map(|i| {
                                let col = i % 13;
                                let side = if col % 2 == 0 { 1. } else { -1. };
                                vec2(side * ((col + 1) / 2) as f32, (i / 13) as f32) * 1.5
                            })
                            .find(|p| occupied.iter().all(|q| p.distance_squared(*q) > 1.0))
                            .unwrap_or(t.start())
                    } else {
                        t.start() + [Vec2::ZERO, Vec2::NEG_X, Vec2::X, Vec2::Y][slot] * 2.
                    };
                    h.reset_to(Hero::at(scene, spawn));
                    h.combat.life = p.stats().max_life;
                } else {
                    crate::endgame::enter(&mut v, &mut h, p, &mut arenas, t, 1)
                        .expect("validated party entry");
                    room = Some(v.scene);
                    arenas.get_mut(v.scene).trial.as_mut().unwrap().shared = true;
                }
                v.return_point = Some(point);
                player.safe = point;
            }
            room.unwrap()
        })
    }
}
