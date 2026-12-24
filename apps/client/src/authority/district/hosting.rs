use super::*;
use crate::{auto::Pilot, input::InputCursor};
pub(crate) struct Run {
    pub away: bool,
    pub second: u64,
}
impl District {
    pub(super) fn owner(&self, id: u64) -> u64 {
        self.owners.get(&id).copied().unwrap_or(id)
    }
    pub(super) fn host(&mut self, id: u64, on: bool) {
        if !on {
            self.stop(id, "手动接管");
            return;
        }
        if !matches!(self.scene(id), Scene::Field(_)) {
            self.edit(id).social.note("托管限普通野外");
            return;
        }
        let owner = self.owner(id);
        if self.hosts.keys().any(|&k| self.owner(k) == owner) {
            self.edit(id).social.note("本账号已有托管角色");
            return;
        }
        let now = commerce::now();
        let e = self.player(id).entity;
        let world = self
            .lines
            .get_mut(&self.routes[&id])
            .unwrap()
            .app
            .world_mut();
        if world.get::<Hero>(e).unwrap().combat.life <= 0 {
            return;
        }
        if !self.book.usage.entry(owner).or_default().reserve(now) {
            self.edit(id).social.note("托管额度不足或操作过快");
            return;
        }
        let mut bot = Pilot::default();
        bot.toggle();
        world.entity_mut(e).insert(bot);
        self.hosts.insert(
            id,
            Run {
                away: false,
                second: now,
            },
        );
        self.meter_dirty = true;
        self.edit(id).social.note("托管已开启，手动操作即接管");
    }
    fn report(&self, id: u64, why: &str) -> String {
        let pilot = self.lines[&self.routes[&id]]
            .app
            .world()
            .get::<Pilot>(self.player(id).entity)
            .unwrap();
        let s = pilot.stats;
        format!(
            "{} {}秒 击杀{} 经验+{}\n净金{} 药费{} 淬锋砂+{}",
            why,
            s.ticks / 60,
            s.kills,
            s.xp,
            i128::from(s.gold) - i128::from(s.spent),
            s.spent,
            s.sand
        )
    }
    pub(super) fn stop(&mut self, id: u64, why: &str) {
        if self.hosts.remove(&id).is_none() {
            return;
        }
        self.book.reports.insert(id, self.report(id, why));
        self.meter_dirty = true;
        let p = self.player(id);
        let (e, seq) = (
            p.entity,
            (u64::from(p.binding.epoch) << 32) | u64::from(p.binding.accepted),
        );
        let world = self
            .lines
            .get_mut(&self.routes[&id])
            .unwrap()
            .app
            .world_mut();
        world.entity_mut(e).remove::<Pilot>();
        world.get_mut::<Hero>(e).unwrap().release_input();
        world.get_mut::<InputCursor>(e).unwrap().0 = seq;
        self.edit(id).social.note(why);
    }
    pub(super) fn maintain(&mut self, now: u64) -> io::Result<()> {
        for id in self.hosts.keys().copied().collect::<Vec<_>>() {
            let owner = self.owner(id);
            let pilot = self.lines[&self.routes[&id]]
                .app
                .world()
                .get::<Pilot>(self.player(id).entity)
                .unwrap();
            let why = if !pilot.enabled() {
                pilot.status()
            } else if self.hosts[&id].second != now {
                if self.book.usage.entry(owner).or_default().reserve(now) {
                    self.hosts.get_mut(&id).unwrap().second = now;
                    self.book.reports.insert(id, self.report(id, "托管中"));
                    self.meter_dirty = true;
                    continue;
                } else {
                    "额度用尽"
                }
            } else {
                continue;
            };
            let away = self.hosts[&id].away;
            self.stop(id, why);
            if away {
                self.dispatch(Event {
                    actor: id,
                    epoch: self.player(id).binding.epoch,
                    change: Change::Leave,
                })?;
            }
        }
        Ok(())
    }
}
