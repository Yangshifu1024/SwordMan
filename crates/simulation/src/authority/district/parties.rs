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
