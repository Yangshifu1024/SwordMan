use super::*;
use crate::multiplayer::{Community, Social};
mod commerce;
mod hosting;
mod parties;
const LIMIT: usize = 100;
struct Grace {
    until: u64,
    line: u16,
    peers: Vec<u64>,
    was_leader: bool,
    hosting: bool,
}

#[derive(Default)]
pub(super) struct District {
    pub(super) book: game_core::economy::Book,
    pub(super) wallets: std::collections::BTreeSet<(u64, u32)>,
    pub(super) owners: BTreeMap<u64, u64>,
    pub(super) hosts: BTreeMap<u64, hosting::Run>,
    pub(super) market_readers: std::collections::BTreeSet<u64>,
    pub(super) meter_dirty: bool,
    meter_changes: std::collections::BTreeSet<u64>,
    pub(super) meter_wait: Option<std::collections::BTreeSet<u64>>,
    second: u64,
    next_prune: u64,
    pub(super) directory: game_core::community::Directory,
    pub(super) dirty: bool,
    pub(super) directory_wait: Option<std::collections::BTreeSet<u64>>,
    roster_dirty: std::collections::BTreeSet<u64>,
    quota_dirty: bool,
    refresh: bool,
    serial: u64,
    votes: BTreeMap<u64, parties::Vote>,
    lines: BTreeMap<u16, Realm>,
    #[cfg(headless)]
    pub(super) operations: operator::Operations,
    #[cfg(headless)]
    pub(super) reserve: Option<std::sync::Arc<LineReserve>>,
    routes: BTreeMap<u64, u16>,
    grace: BTreeMap<u64, Grace>,
    remote_mates: PartyPositions,
    party_dirty: bool,
    tick: u64,
    pending: BTreeMap<u64, u16>,
}
impl District {
    pub(super) fn forget_character(&mut self, id: u64) {
        self.grace.remove(&id);
        for g in self.grace.values_mut() {
            g.peers.retain(|&p| p != id);
        }
        self.directory.forget(id);
        self.directory_wait = None;
        self.dirty = true;
        self.refresh = true;
        self.owners.remove(&id);
        self.book.reports.remove(&id);
        self.book.nonce.remove(&id);
        self.book.pending.remove(&id);
        self.meter_dirty = true;
    }

    #[cfg(headless)]
    pub(super) fn force_snapshots(&mut self, actors: impl IntoIterator<Item = u64>) {
        for id in actors {
            if let Some(realm) = self.routes.get(&id).and_then(|l| self.lines.get_mut(l)) {
                realm.force.insert(id);
            }
        }
    }

    #[cfg(headless)]
    pub(super) fn timings(&self) -> Vec<(u16, [u64; 6])> {
        self.lines
            .iter()
            .map(|(&n, r)| (n, r.app.world().resource::<Costs>().0))
            .collect()
    }
    fn ensure(&mut self, line: u16) {
        self.lines.entry(line).or_insert_with(|| {
            #[cfg(headless)]
            let mut realm = self.reserve.as_ref().map_or_else(Realm::new, |r| r.take());
            #[cfg(not(headless))]
            let mut realm = Realm::new();
            #[cfg(headless)]
            realm
                .app
                .world_mut()
                .insert_resource(self.operations.clone());
            realm.line = line;
            realm.tick = self.tick;
            realm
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
        self.party_dirty = true;
    }
    fn restore_party(&mut self, id: u64, name: &str, former_peers: &[u64], was_leader: bool) {
        for &peer in former_peers {
            if !self.routes.contains_key(&peer)
                || self.directory.blocks(id, peer)
                || self.directory.blocks(peer, id)
            {
                continue;
            }
            let existing = self.player(peer).social.party.clone();
            if existing.is_empty() {
                let peer_name = self.player(peer).social.name.clone();
                let team = if was_leader {
                    vec![(id, name.to_owned()), (peer, peer_name)]
                } else {
                    vec![(peer, peer_name), (id, name.to_owned())]
                };
                self.team(team);
                return;
            }
            if existing.len() < 4
                && former_peers.contains(&existing[0].0)
                && existing.iter().all(|(mid, _)| {
                    *mid != id
                        && !self.directory.blocks(id, *mid)
                        && !self.directory.blocks(*mid, id)
                })
            {
                let mut next = existing;
                next.push((id, name.to_owned()));
                self.team(next);
                return;
            }
        }
    }
    fn dispatch(&mut self, event: Event) -> io::Result<()> {
        let id = event.actor;
        let old = self.routes.get(&id).copied();
        if let Change::Join { name, saved } = event.change {
            let grace = self.grace.remove(&id).filter(|g| g.until > self.tick);
            let mut preferred = Record::decode(&saved.profile).map_or(1, |r| r.line);
            let mut takeover_hosting = false;
            if let Some(line) = old {
                if self.player(id).binding.epoch >= event.epoch {
                    return Ok(());
                }
                takeover_hosting = self.hosts.contains_key(&id);
                self.stop(id, "角色重新连接");
                preferred = line;
                self.pending.remove(&id);
            } else if let Some(g) = &grace {
                let peer_line = g
                    .peers
                    .iter()
                    .find_map(|p| self.routes.get(p).copied())
                    .filter(|&l| self.available(l));
                if let Some(l) = peer_line {
                    preferred = l;
                } else if self.available(g.line) {
                    preferred = g.line;
                }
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
            // 改名还会影响申请、屏蔽等只显示名字的条目。
            if let Some(previous_name) = self.directory.names.insert(id, name.clone())
                && previous_name != name
            {
                self.refresh = true;
            }
            self.roster_dirty.extend(self.directory.watchers(id));
            self.quota_dirty = true;
            self.routes.insert(id, line);
            self.party_dirty |= old.is_some();
            self.edit(id).social = Community {
                line,
                name: name.clone(),
                ..previous.unwrap_or_default()
            };
            if old.is_none()
                && let Some(g) = &grace
                && !g.peers.is_empty()
            {
                self.restore_party(id, &name, &g.peers, g.was_leader);
            }
            if (takeover_hosting || grace.as_ref().is_some_and(|g| g.hosting))
                && matches!(self.scene(id), Scene::Field(_))
            {
                self.resume_host(id);
            }
            return Ok(());
        }
        let Some(line) = old else { return Ok(()) };
        if self.player(id).binding.epoch != event.epoch {
            return Ok(());
        }
        if matches!(event.change, Change::Revoke) {
            self.grace.remove(&id);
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
        if matches!(event.change, Change::Leave | Change::Disconnect) {
            if matches!(event.change, Change::Disconnect) {
                let was_hosting = self.hosts.contains_key(&id);
                if was_hosting {
                    self.stop(id, "连接断开，托管暂停");
                }
                let party = &self.player(id).social.party;
                let was_leader = party.first().is_some_and(|(lid, _)| *lid == id);
                let peers: Vec<u64> = party
                    .iter()
                    .map(|(mid, _)| *mid)
                    .filter(|&mid| mid != id)
                    .collect();
                self.grace.insert(
                    id,
                    Grace {
                        until: self.tick + 3600,
                        line,
                        peers,
                        was_leader,
                        hosting: was_hosting,
                    },
                );
            } else {
                self.grace.remove(&id);
            }
            self.book.expire(commerce::now(), Some(id));
            self.depart(id);
            self.pending.remove(&id);
            self.routes.remove(&id);
            self.roster_dirty.extend(self.directory.watchers(id));
        }
        self.lines.get_mut(&line).unwrap().command(event)
    }
    #[cfg(headless)]
    pub(super) fn apply_adjustment(
        &mut self,
        id: u64,
        epoch: u32,
        edit: &operator::Adjustment,
        expected: &Save,
    ) -> Result<bool, String> {
        if edit.requires_logout() {
            return Err("需先安全下线".into());
        }
        let line = *self.routes.get(&id).ok_or("角色已下线")?;
        if self.player(id).binding.epoch != epoch {
            return Err("控制权已变更".into());
        }
        if self.hosts.contains_key(&id) {
            self.stop(id, "管理调整前结束托管");
            return Ok(false);
        }
        if self.pending.contains_key(&id) {
            return Ok(false);
        }
        let realm = self.lines.get_mut(&line).unwrap();
        let player = realm.players.get_mut(&id).unwrap();
        let mut entity = realm.app.world_mut().entity_mut(player.entity);
        let hero = entity.get::<Hero>().unwrap();
        if (edit.level.is_some() || edit.enhance.is_some() || edit.respec || edit.experience > 0)
            && (player.travel.combat > 0 || hero.combat.busy() || hero.combat.life <= 0)
        {
            return Ok(false);
        }
        let mut progress = entity.get::<Progress>().unwrap().clone();
        let mut bag = entity.get::<Bag>().unwrap().clone();
        let previous: Record =
            serde_json::from_str(&expected.profile).map_err(|_| "首帧尚未保存，请稍后重试")?;
        if previous.profile.bag != bag || previous.profile.progress != progress {
            return Err("角色资产或成长已变化，请重新预览".into());
        }
        edit.apply(&mut progress, &mut bag)?;
        let max = progress.stats().max_life;
        entity.insert((progress, bag));
        let mut hero = entity.get_mut::<Hero>().unwrap();
        hero.combat.life = hero.combat.life.min(max);
        player.social.note("管理中心已调整角色，请核对角色面板");
        realm.force.insert(id);
        Ok(true)
    }

    #[cfg(headless)]
    pub(super) fn manage_mob(&mut self, line: u16, id: u64, action: &str) -> Result<(), String> {
        let realm = self.lines.get_mut(&line).ok_or("分线已关闭")?;
        let world = realm.app.world_mut();
        let scenes = realm
            .players
            .values()
            .filter_map(|p| world.get::<Visit>(p.entity).map(|v| v.scene))
            .collect::<std::collections::BTreeSet<_>>();
        let mut arenas = world.resource_mut::<Arenas>();
        for scene in scenes {
            if !matches!(scene, Scene::Field(_)) {
                continue;
            }
            let arena = arenas.get_mut(scene);
            if arena.mobs.iter().any(|m| m.id().number() == id) {
                return arena.manage_mob(id, action);
            }
        }
        Err("该目标已离开野外场景，请刷新".into())
    }
    #[cfg(headless)]
    fn publish_map(&self) {
        let mut rows = Vec::new();
        for (&line, realm) in &self.lines {
            if !self.operations.watching(line) {
                continue;
            }
            let world = realm.app.world();
            let mut scenes = std::collections::BTreeSet::new();
            for (&id, player) in &realm.players {
                let entity = world.entity(player.entity);
                let t = teammate(id, line, entity);
                scenes.insert(t.scene);
                rows.push(serde_json::json!({"ID":id,"类型":"玩家","发奖":null,"名号":entity.get::<Character>().unwrap().name,"分线":line,"场景":format!("{:?}",t.scene),"X":t.pos[0],"Z":t.pos[1],"气血":t.life,"上限":t.max_life}));
            }
            for scene in scenes {
                for m in &world.resource::<Arenas>().get(scene).mobs {
                    if m.hp <= 0 {
                        continue;
                    }
                    rows.push(serde_json::json!({"ID":m.id(),"发奖":m.manual_reward.unwrap_or(true),"类型":if m.kind.is_leader() || m.kind.is_boss(){"首领"}else{"怪物"},"名号":m.kind.name(),"分线":line,"场景":format!("{scene:?}"),"X":m.pos.x-scene.origin().x,"Z":m.pos.z-scene.origin().z,"气血":m.hp,"上限":m.max}));
                }
            }
        }
        self.operations.publish(rows);
    }
    pub(super) fn step(&mut self, events: Vec<Event>) -> io::Result<Vec<Report>> {
        let now = commerce::now();
        let second_changed = now != self.second;
        if second_changed {
            self.second = now;
            #[cfg(headless)]
            self.publish_map();
            // 离线账号不会再调用 reserve。每小时清一次过期额度，随下一次正常结算落盘。
            if now >= self.next_prune {
                self.book.usage.retain(|_, q| q.retain_recent(now));
                self.next_prune = now.saturating_add(3600);
            }
            self.book.expire(now, None);
        }
        let renewed = self.maintain(now);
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
        self.grace.retain(|_, g| g.until > self.tick);
        self.resolve_votes();
        if std::mem::take(&mut self.refresh) {
            self.roster_dirty.clear();
            for r in self.lines.values_mut() {
                for (&id, p) in &mut r.players {
                    let roster = self.directory.roster(id, |i| self.routes.contains_key(&i));
                    // 包括本步无需发帧的成员，以及创会时被撤回申请的原公会管理者。
                    if let Some(wait) = self.directory_wait.as_mut()
                        && p.social.roster != roster
                    {
                        wait.insert(id);
                    }
                    p.social.roster = roster;
                }
            }
        } else if !self.roster_dirty.is_empty() {
            let dirty = std::mem::take(&mut self.roster_dirty);
            for id in dirty {
                if let Some(&line) = self.routes.get(&id)
                    && let Some(p) = self
                        .lines
                        .get_mut(&line)
                        .and_then(|r| r.players.get_mut(&id))
                {
                    p.social.roster = self.directory.roster(id, |i| self.routes.contains_key(&i));
                }
            }
        }
        // 启停可能发生在同一步，或在断线后已不在 hosts/routes 中。保留原角色与同账号角色。
        // 删角等无法完整枚举的变更仍由目录的全区屏障保护。
        let refresh_quota = second_changed
            || renewed
            || self.meter_dirty
            || !self.meter_changes.is_empty()
            || std::mem::take(&mut self.quota_dirty);
        self.meter_dirty |= renewed;
        self.meter_wait = (renewed || !self.meter_changes.is_empty()).then(|| {
            let mut affected = std::mem::take(&mut self.meter_changes);
            affected.extend(self.hosts.keys());
            let owners: std::collections::BTreeSet<_> =
                affected.iter().map(|&id| self.owner(id)).collect();
            affected.extend(
                self.routes
                    .keys()
                    .copied()
                    .filter(|&id| owners.contains(&self.owner(id))),
            );
            affected
        });
        for id in self
            .wallets
            .iter()
            .map(|(id, _)| id)
            .chain(self.meter_wait.iter().flatten())
        {
            if let Some(r) = self.routes.get(id).and_then(|l| self.lines.get_mut(l)) {
                r.force.insert(*id);
            }
        }
        for r in self.lines.values_mut() {
            r.force_frame = self.meter_dirty && self.meter_wait.is_none();
            for (&id, p) in &mut r.players {
                p.social.nonce = self.book.next(id);
                p.social.hosting = self.hosts.contains_key(&id);
                if refresh_quota {
                    p.social.remaining = self
                        .book
                        .usage
                        .get(self.owners.get(&id).unwrap_or(&id))
                        .map_or(43200, |q| q.remaining(now));
                    if let Some(report) = self.book.reports.get(&id) {
                        p.social.report.clone_from(report)
                    }
                }
                if self.tick >= p.social.expires {
                    p.social.invite = None;
                }
            }
        }
        self.lines.retain(|_, r| !r.players.is_empty());
        self.sync_remote_mates();
        let remote_mates = &self.remote_mates;
        if self.lines.len() < 2 {
            return self.lines.values_mut().next().map_or_else(
                || Ok(Vec::new()),
                |r| r.step_with_parties(vec![], remote_mates, true),
            );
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
                scope.spawn(
                    async move { (line, realm.step_with_parties(vec![], remote_mates, false)) },
                );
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
    // Only split parties need a pre-step copy across worker boundaries.
    // Same-line data comes from the current post-step snapshot. A route or
    // roster change must be reflected even in a forced off-cadence frame.
    fn sync_remote_mates(&mut self) {
        let dirty = std::mem::take(&mut self.party_dirty);
        if !dirty && !self.meter_dirty && !self.tick.is_multiple_of(3) {
            return;
        }
        self.remote_mates.clear();
        if self.lines.len() < 2 {
            return;
        }
        for (&line, r) in &self.lines {
            for (&id, p) in &r.players {
                if p.social
                    .party
                    .iter()
                    .any(|(mid, _)| !r.players.contains_key(mid))
                {
                    self.remote_mates
                        .insert(id, teammate(id, line, r.app.world().entity(p.entity)));
                }
            }
        }
    }
    fn team(&mut self, team: Vec<(u64, String)>) {
        self.party_dirty = true;
        if team.len() == 1 {
            let s = &mut self.edit(team[0].0).social;
            s.party.clear();
            s.members.clear();
            return;
        }
        for &(id, _) in &team {
            let s = &mut self.edit(id).social;
            s.party.clone_from(&team);
            s.members.retain(|m| team.iter().any(|x| x.0 == m.id));
        }
    }
    fn depart(&mut self, id: u64) {
        self.edit(id).social.members.clear();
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
        let trimmed = text.trim();
        let target = self
            .directory
            .names
            .iter()
            .find(|(_, v)| v.eq_ignore_ascii_case(trimmed))
            .map(|(&uid, _)| uid);
        let message = match self.directory.act(id, op, text) {
            Ok(msg) => {
                // 删角等无法完整枚举的变更保留全区屏障，其余好友/屏蔽/公会操作仅暂扣相关角色。
                if !self.dirty {
                    self.directory_wait = Some(default());
                }
                if let Some(wait) = self.directory_wait.as_mut() {
                    wait.insert(id);
                    if let Some(other) = target {
                        wait.insert(other);
                    }
                }
                self.refresh = true;
                self.dirty = true;
                msg
            }
            Err(err) => err,
        };
        self.edit(id).social.note(message);
    }
    fn social(&mut self, id: u64, action: Social) {
        #[cfg(headless)]
        if let Some(reason) =
            self.operations
                .blocked(self.owners.get(&id).copied().unwrap_or(0), id, &action)
        {
            self.edit(id).social.note(&reason);
            return;
        }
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
            Leave => {
                for g in self.grace.values_mut() {
                    g.peers.retain(|&p| p != id);
                }
                self.depart(id);
            }
            Lead(who) if leader => {
                if let Some(i) = group.iter().position(|x| x.1 == who) {
                    group.swap(0, i);
                    self.team(group)
                }
            }
            Disband if leader => {
                for (actor, _) in &group {
                    for g in self.grace.values_mut() {
                        g.peers.retain(|&p| p != *actor);
                    }
                    let s = &mut self.edit(*actor).social;
                    s.party.clear();
                    s.members.clear();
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
