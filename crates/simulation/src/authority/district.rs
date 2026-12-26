use super::*;
use crate::multiplayer::{Community, Social};
mod commerce;
mod hosting;
mod parties;
const LIMIT: usize = 100;
#[derive(Default)]
pub(super) struct District {
    pub(super) book: game_core::economy::Book,
    pub(super) wallets: std::collections::BTreeSet<u64>,
    pub(super) owners: BTreeMap<u64, u64>,
    pub(super) hosts: BTreeMap<u64, hosting::Run>,
    pub(super) meter_dirty: bool,
    second: u64,
    pub(super) directory: game_core::community::Directory,
    pub(super) dirty: bool,
    refresh: bool,
    serial: u64,
    votes: BTreeMap<u64, parties::Vote>,
    lines: BTreeMap<u16, Realm>,
    routes: BTreeMap<u64, u16>,
    tick: u64,
    pending: BTreeMap<u64, u16>,
}
impl District {
    #[cfg(headless)]
    pub(super) fn forget_character(&mut self, id: u64) {
        self.directory.forget(id);
        self.dirty = true;
        self.refresh = true;
        self.owners.remove(&id);
        self.book.reports.remove(&id);
        self.book.nonce.remove(&id);
        self.book.pending.remove(&id);
        self.meter_dirty = true;
    }

    #[cfg(headless)]
    pub(super) fn timings(&self) -> Vec<(u16, [u64; 6])> {
        self.lines
            .iter()
            .map(|(&n, r)| (n, r.app.world().resource::<Costs>().0))
            .collect()
    }
    fn ensure(&mut self, line: u16) {
        self.lines.entry(line).or_insert_with(|| Realm {
            line,
            tick: self.tick,
            ..Realm::new()
        });
    }
    fn available(&self, n: u16) -> bool {
        (1..=20).contains(&n) && self.lines.get(&n).is_none_or(|r| r.players.len() < LIMIT)
    }
    fn player(&self, id: u64) -> &Player {
        &self.lines[&self.routes[&id]].players[&id]
    }
    fn edit(&mut self, id: u64) -> &mut Player {
        self.lines
            .get_mut(&self.routes[&id])
            .unwrap()
            .players
            .get_mut(&id)
            .unwrap()
    }
    fn switch(&mut self, id: u64, to: u16) {
        let Some(&from) = self.routes.get(&id) else {
            return;
        };
        if from == to {
            return;
        }
        let r = &self.lines[&from];
        let p = &r.players[&id];
        let e = r.app.world().entity(p.entity);
        let h = e.get::<Hero>().unwrap();
        let scene = e.get::<Visit>().unwrap().scene;
        if !scene.is_city()
            || !h.grounded
            || h.combat.life <= 0
            || h.combat.busy()
            || h.recall.ticks > 0
            || p.travel.combat > 0
        {
            self.edit(id).social.note("请在城内落地并脱战五秒后换线");
            return;
        }
        if !self.available(to) {
            self.edit(id).social.note("该分线已满或不存在");
            return;
        }
        // The district is single-writer. Prepare the target before moving the sole
        // component bundle, including the input cursor, inventory and quest state.
        self.transfer_line(id, from, to, scene);
    }
    fn transfer_line(&mut self, id: u64, from: u16, to: u16, target_scene: Scene) {
        if from == to {
            return;
        }
        self.ensure(to);
        let source = self.lines.get_mut(&from).unwrap();
        let mut p = source.players.remove(&id).unwrap();
        let old_scene = source.app.world().get::<Visit>(p.entity).unwrap().scene;
        source
            .app
            .world_mut()
            .resource_mut::<Arenas>()
            .get_mut(old_scene)
            .arrows
            .retain(|a| a.owner.0 != id);
        let mut e = source.app.world_mut().entity_mut(p.entity);
        let bundle = e
            .take::<(
                Character,
                crate::input::InputCursor,
                Hero,
                Visit,
                Progress,
                Bag,
                Quests,
                Journal,
            )>()
            .unwrap();
        e.despawn();
        let target = self.lines.get_mut(&to).unwrap();
        target
            .app
            .world_mut()
            .resource_mut::<Arenas>()
            .get_mut(target_scene);
        p.entity = target.app.world_mut().spawn(bundle).id();
        p.social.line = to;
        target.players.insert(id, p);
        self.routes.insert(id, to);
    }
    fn dispatch(&mut self, event: Event) -> io::Result<()> {
        let id = event.actor;
        let old = self.routes.get(&id).copied();
        if let Change::Join { name, saved } = event.change {
            let mut preferred =
                serde_json::from_str::<Record>(&saved.profile).map_or(1, |r| r.line);
            if let Some(line) = old {
                if self.player(id).binding.epoch >= event.epoch {
                    return Ok(());
                }
                self.stop(id, "角色重新连接");
                preferred = line;
                self.pending.remove(&id);
            }
            let Some(line) = old
                .or_else(|| self.available(preferred).then_some(preferred))
                .or_else(|| (1..=20).find(|&l| self.available(l)))
            else {
                return Ok(());
            };
            let previous = old.map(|_| std::mem::take(&mut self.edit(id).social));
            self.ensure(line);
            self.lines
                .get_mut(&line)
                .unwrap()
                .join(id, event.epoch, name.clone(), saved)?;
            self.directory.names.insert(id, name.clone());
            self.refresh = true;
            self.routes.insert(id, line);
            self.edit(id).social = Community {
                line,
                name,
                ..previous.unwrap_or_default()
            };
            return Ok(());
        }
        let Some(line) = old else { return Ok(()) };
        if self.player(id).binding.epoch != event.epoch {
            return Ok(());
        }
        if matches!(event.change, Change::Revoke) {
            self.stop(id, "托管授权失效");
            return self.dispatch(Event {
                actor: id,
                epoch: event.epoch,
                change: Change::Leave,
            });
        }
        if self.hosts.contains_key(&id) {
            match &event.change {
                Change::Leave => self.stop(id, "连接断开，托管结束"),
                Change::Keys(i) if i.sequence > self.player(id).binding.accepted => {
                    if i.axis == [0, 0]
                        && i.pressed == 0
                        && i.held == 0
                        && !i.jump
                        && !i.medicine
                        && i.travel.is_none()
                    {
                        self.edit(id).binding.accepted = i.sequence;
                        return Ok(());
                    }
                    self.stop(id, "手动接管");
                }
                Change::Operation { sequence, data }
                    if *sequence > self.player(id).binding.accepted
                        && !matches!(
                            serde_json::from_str(data),
                            Ok(Operation::Social(
                                Social::Say(..) | Social::Host(_) | Social::Browse(_)
                            ))
                        ) =>
                {
                    self.stop(id, "手动接管");
                }
                _ => {}
            }
        }
        if let Change::Operation { sequence, data } = &event.change
            && let Ok(Operation::Social(action)) = serde_json::from_str(data)
        {
            let p = self.edit(id);
            if *sequence > p.binding.accepted {
                p.binding.accepted = *sequence;
                match action {
                    Social::Line(n) => {
                        self.pending.insert(id, n);
                    }
                    other => self.social(id, other),
                }
            }
            return Ok(());
        }
        if matches!(event.change, Change::Leave) {
            self.book.expire(commerce::now(), Some(id));
            self.depart(id);
            self.pending.remove(&id);
            self.routes.remove(&id);
            self.refresh = true;
        }
        self.lines.get_mut(&line).unwrap().command(event)
    }
    pub(super) fn step(&mut self, events: Vec<Event>) -> io::Result<Vec<Report>> {
        let now = commerce::now();
        if now != self.second {
            self.second = now;
            self.book.expire(now, None);
        }
        self.maintain(now);
        for (id, to) in std::mem::take(&mut self.pending) {
            if self.hosts.contains_key(&id) {
                continue;
            }
            self.switch(id, to)
        }
        for event in events {
            self.dispatch(event)?;
        }
        self.tick += 1;
        self.resolve_votes();
        if std::mem::take(&mut self.refresh) {
            for r in self.lines.values_mut() {
                for (&id, p) in &mut r.players {
                    p.social.roster = self.directory.roster(id, |i| self.routes.contains_key(&i));
                }
            }
        }
        for id in &self.wallets {
            if let Some(r) = self.routes.get(id).and_then(|l| self.lines.get_mut(l)) {
                r.force.insert(*id);
            }
        }
        self.sync_party_telemetry();
        for r in self.lines.values_mut() {
            r.force_frame = self.meter_dirty;
            for (&id, p) in &mut r.players {
                p.social.nonce = self.book.next(id);
                p.social.hosting = self.hosts.contains_key(&id);
                p.social.remaining = self
                    .book
                    .usage
                    .get(self.owners.get(&id).unwrap_or(&id))
                    .map_or(43200, |q| q.remaining(now));
                if let Some(report) = self.book.reports.get(&id) {
                    p.social.report.clone_from(report)
                }
                if self.tick >= p.social.expires {
                    p.social.invite = None;
                }
            }
        }
        self.lines.retain(|_, r| !r.players.is_empty());
        if self.lines.len() < 2 {
            return self
                .lines
                .values_mut()
                .next()
                .map_or_else(|| Ok(Vec::new()), |r| r.step(vec![]));
        }
        // Finish roster changes and cross-line transfers before lending each
        // world exclusively. No worker accesses the directory or escrow book.
        use bevy::tasks::{TaskPool, TaskPoolBuilder};
        static POOL: std::sync::OnceLock<TaskPool> = std::sync::OnceLock::new();
        let pool = POOL.get_or_init(|| {
            TaskPoolBuilder::new()
                .num_threads(3)
                .thread_name("line".into())
                .build()
        });
        let mut batches = pool.scope(|scope| {
            for (&line, realm) in &mut self.lines {
                scope.spawn(async move { (line, realm.step(vec![])) });
            }
        });
        batches.sort_unstable_by_key(|b| b.0);
        let mut frames = Vec::with_capacity(self.routes.len());
        for (_, batch) in batches {
            frames.extend(batch?);
        }
        Ok(frames)
    }
}
use crate::multiplayer::Channel;
impl District {
    fn find(&self, name: &str) -> Option<u64> {
        self.routes
            .keys()
            .copied()
            .find(|&i| self.player(i).social.name.eq_ignore_ascii_case(name))
    }
    fn sync_party_telemetry(&mut self) {
        let mut telemetry = BTreeMap::<u64, crate::multiplayer::Teammate>::new();
        for (&line, r) in &self.lines {
            let world = r.app.world();
            for (&id, p) in &r.players {
                if p.social.party.is_empty() {
                    continue;
                }
                let e = world.entity(p.entity);
                let h = e.get::<Hero>().unwrap();
                let v = e.get::<Visit>().unwrap();
                let progress = e.get::<Progress>().unwrap();
                telemetry.insert(
                    id,
                    crate::multiplayer::Teammate {
                        id,
                        line,
                        scene: v.scene,
                        pos: quantize_pos(v.position(h)),
                        level: progress.level,
                        life: h.combat.life,
                        max_life: progress.stats().max_life,
                    },
                );
            }
        }
        for r in self.lines.values_mut() {
            for (&id, p) in &mut r.players {
                if p.social.party.is_empty() {
                    p.social.members.clear();
                    continue;
                }
                p.social.members = p
                    .social
                    .party
                    .iter()
                    .filter(|(mid, _)| *mid != id)
                    .filter_map(|(mid, _)| telemetry.get(mid).cloned())
                    .collect();
            }
        }
    }
    fn team(&mut self, team: Vec<(u64, String)>) {
        if team.len() == 1 {
            self.edit(team[0].0).social.party.clear();
            return;
        }
        for &(id, _) in &team {
            self.edit(id).social.party.clone_from(&team);
        }
    }
    fn depart(&mut self, id: u64) {
        let mut group = std::mem::take(&mut self.edit(id).social.party);
        group.retain(|x| x.0 != id);
        self.team(group);
        let ids: Vec<_> = self.routes.keys().copied().collect();
        for i in ids {
            let p = &mut self.edit(i).social;
            if p.invite.as_ref().is_some_and(|x| x.0 == id) {
                p.invite = None;
            }
        }
    }
    fn scene(&self, id: u64) -> Scene {
        self.lines[&self.routes[&id]]
            .app
            .world()
            .get::<Visit>(self.player(id).entity)
            .unwrap()
            .scene
    }
    fn change(&mut self, id: u64, op: game_core::community::Action, text: &str) {
        if self.tick < self.player(id).social.next_change {
            self.edit(id).social.note("操作过快");
            return;
        }
        let until = self.tick + 15;
        self.edit(id).social.next_change = until;
        let message = match self.directory.act(id, op, text) {
            Ok(msg) => {
                self.refresh = true;
                self.dirty = true;
                msg
            }
            Err(err) => err,
        };
        self.edit(id).social.note(message);
    }
    fn social(&mut self, id: u64, action: Social) {
        use Social::*;
        let me = &self.player(id).social;
        let name = me.name.clone();
        let mut group = me.party.clone();
        let leader = group.first().is_none_or(|x| x.0 == id);
        match action {
            Market(n, op) => {
                let msg = self.market(id, n, op).unwrap_or_else(|err| {
                    self.edit(id).social.note(&err);
                    ""
                });
                if !msg.is_empty() {
                    self.edit(id).social.note(msg)
                }
                self.browse(id, 0)
            }
            Browse(page) => self.browse(id, page),
            Host(on) => self.host(id, on),
            Raid => {
                let line = self.routes[&id];
                if self.eligible(id, line) {
                    self.lines.get_mut(&line).unwrap().join_raid(id);
                } else {
                    self.edit(id)
                        .social
                        .note("请满级后在城内脱战，手动参加世界首领");
                }
            }
            Propose(trial) => self.propose(id, trial),
            Ready(token, accept) => self.ready(id, token, accept),
            Invite(who) if leader && group.len() < 4 => {
                if let Some(other) = self.find(&who).filter(|&i| {
                    i != id
                        && self.player(i).social.party.is_empty()
                        && !self.directory.blocks(i, id)
                        && !self.directory.blocks(id, i)
                }) {
                    let expires = self.tick + 1800;
                    let p = &mut self.edit(other).social;
                    if p.invite.is_none() {
                        p.invite = Some((id, name));
                        p.expires = expires;
                        self.edit(id).social.note("邀请已发出");
                        return;
                    }
                }
                self.edit(id).social.note("无法邀请该角色");
            }
            Accept if group.is_empty() => {
                let Some((owner, owner_name)) = self.edit(id).social.invite.take() else {
                    return;
                };
                if !self.routes.contains_key(&owner)
                    || self.tick >= self.player(id).social.expires
                    || self.directory.blocks(id, owner)
                    || self.directory.blocks(owner, id)
                {
                    return;
                }
                let mut team = self.player(owner).social.party.clone();
                if team.is_empty() {
                    team.push((owner, owner_name))
                }
                if team.len() >= 4 || team[0].0 != owner {
                    self.edit(id).social.note("队伍已变更");
                    return;
                }
                team.push((id, name));
                self.team(team);
                let line = self.routes[&owner];
                if self.routes[&id] != line {
                    self.pending.insert(id, line);
                }
            }
            Reject => self.edit(id).social.invite = None,
            Leave => self.depart(id),
            Lead(who) if leader => {
                if let Some(i) = group.iter().position(|x| x.1 == who) {
                    group.swap(0, i);
                    self.team(group)
                }
            }
            Disband if leader => {
                for (actor, _) in group {
                    self.edit(actor).social.party.clear();
                }
                self.depart(id);
            }
            Warp(target_id) => self.warp(id, target_id),
            Block(who) => self.change(id, game_core::community::Action::Block, &who),
            Directory(op, text) => self.change(id, op, &text),
            Say(channel, body) => {
                let body = body.trim();
                if body.is_empty()
                    || body.chars().count() > 80
                    || body.chars().any(char::is_control)
                {
                    return;
                }
                if self.tick < me.next_chat {
                    self.edit(id).social.note("发言过快");
                    return;
                }
                let (label, ids): (String, Vec<u64>) = match channel {
                    Channel::Nearby => (
                        "附近".into(),
                        self.routes
                            .keys()
                            .copied()
                            .filter(|&i| {
                                self.routes[&i] == self.routes[&id]
                                    && self.scene(i) == self.scene(id)
                            })
                            .collect(),
                    ),
                    Channel::Guild => {
                        let Some(members) = self.directory.members(id) else {
                            self.edit(id).social.note("尚未入会");
                            return;
                        };
                        (
                            "公会".into(),
                            members
                                .iter()
                                .filter(|i| self.routes.contains_key(i))
                                .copied()
                                .collect(),
                        )
                    }
                    Channel::World => ("世界".into(), self.routes.keys().copied().collect()),
                    Channel::Team if !group.is_empty() => {
                        ("队伍".into(), group.iter().map(|m| m.0).collect())
                    }
                    Channel::Direct(to) => {
                        let Some(i) = self.find(&to).filter(|&i| i != id) else {
                            self.edit(id).social.note("角色不在线");
                            return;
                        };
                        (format!("私聊 → {to}"), vec![id, i])
                    }
                    _ => {
                        self.edit(id).social.note("尚未组队");
                        return;
                    }
                };
                let message = format!("〔{label}〕{name}  {body}");
                let next = self.tick + 60;
                self.edit(id).social.next_chat = next;
                for i in ids {
                    if !self.directory.blocks(i, id) && !self.directory.blocks(id, i) {
                        self.edit(i).social.note(&message)
                    }
                }
            }
            _ => self.edit(id).social.note("请检查队长权限与队伍人数"),
        }
    }
}

#[cfg(all(test, not(headless)))]
mod acceptance;

#[cfg(all(test, not(headless)))]
mod tests;
