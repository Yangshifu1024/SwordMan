use super::*;
use crate::{enemy::Demon, input::SlotInput};
impl Pilot {
    /// A moving quarry may move slightly without invalidating a long route.
    /// Route::direction still checks the next segment against moving guards.
    pub(super) fn steer(
        &mut self,
        scene: Scene,
        pos: Vec2,
        goal: Vec2,
        reach: f32,
        mobs: &[Demon],
    ) -> Option<Vec2> {
        if self.checkpoint.distance_squared(pos) > 0.35 * 0.35 {
            self.checkpoint = pos;
            self.blocked = 0;
        }
        self.blocked = self.blocked.saturating_add(1);
        if self.blocked >= 180 {
            return None;
        }
        if self.goal.distance_squared(goal) > 0.6 * 0.6 || self.blocked.is_multiple_of(60) {
            self.route = None;
        }
        if let Some(route) = &mut self.route {
            if let Some(dir) = route.direction(pos, mobs) {
                return Some(dir);
            }
            self.route = None;
        } else if self.blocked > 1 && !self.blocked.is_multiple_of(12) {
            return None;
        }
        self.goal = goal;
        self.route = navigation::plan(scene, pos, goal, reach, mobs);
        self.route.as_mut()?.direction(pos, mobs)
    }

    pub(super) fn hunt(
        &mut self,
        camp: Camp,
        pos: Vec2,
        hero: &Hero,
        level: u16,
        mobs: &[Demon],
    ) -> Actions {
        let scene = Scene::Field(camp.region);
        let origin = scene.origin().xz();
        let radius = f32::from(self.radius);
        let mut action = Actions::default();
        let now = self.stats.ticks;
        let occupied = navigation::exclusions(scene, mobs);
        let mut available = false;
        let eligible = |m: &&Demon| {
            let ordinary = m.hp > 0
                && !m.protected_pack()
                && recommend::eligible(level, m.level)
                && (m.pos.xz() - origin).distance_squared(camp.pos) <= radius * radius
                && !occupied(m.pos.xz() - origin);
            // A temporarily skipped, unreachable target is still in camp.
            available |= ordinary;
            ordinary && !self.skip.is_some_and(|(id, end)| id == m.id() && now < end)
        };
        let quarry = mobs.iter().filter(eligible).min_by(|a, b| {
            let score = |m: &Demon| {
                (m.pos.xz() - origin).distance_squared(pos)
                    * if self.target == Some(m.id()) { 0.6 } else { 1. }
            };
            score(a).total_cmp(&score(b))
        });
        // The combo expires shortly after the last real hit. A cleared camp
        // can wait indefinitely for respawns, even with no eligible levels.
        if hero.combat.chain > 0 || (!available && pos.distance_squared(camp.pos) <= 1.) {
            self.stage_start = now;
        } else if now - self.stage_start > ROUTE_TIMEOUT {
            self.leave(Some("道路受阻，已回城"));
            return action;
        }
        let id = quarry.map(Demon::id);
        if self.target != id {
            self.switch(Phase::Hunt);
            self.target = id;
            self.quarry = quarry.map(|m| (m.kind.name(), m.level));
            self.last_hit = now;
        }
        if let Some(m) = quarry {
            let target = m.pos.xz() - origin;
            let d = target - pos;
            self.notice = "自动巡猎";
            if now - self.last_hit >= 600 {
                self.skip = Some((m.id(), now + 600));
                self.switch(Phase::Hunt);
                return action;
            }
            if let Some(b) = &hero.combat.bow
                && d.length() <= 7.35
                && (m.pos.y - hero.feet(1.).y).abs() < 2.7
                && m.in_archery_bounds(hero.feet(1.))
                && navigation::clear(scene, pos, target, mobs)
            {
                self.blocked = 0;
                self.route = None;
                let toward = d.normalize_or_zero();
                let aim = toward.round();
                let away = -aim.normalize_or_zero();
                let safe = |distance: f32| {
                    let end = pos + away * distance;
                    end.distance(camp.pos) <= radius
                        && navigation::clear(scene, pos, end, mobs)
                        && !mobs.iter().any(|other| {
                            let v = other.pos.xz() - origin - pos;
                            other.hp > 0
                                && (0. ..=distance + 0.55).contains(&v.dot(away))
                                && v.perp_dot(away).abs() < 0.75
                        })
                };
                let charge = b.draw.filter(|draw| draw.kind.slot() == 1 && !draw.fired);
                let line = mobs
                    .iter()
                    .filter(|other| {
                        let v = other.pos.xz() - origin - pos;
                        other.hp > 0
                            && !other.protected_pack()
                            && other.in_archery_bounds(hero.feet(1.))
                            && (0. ..=12.).contains(&v.dot(toward))
                            && v.perp_dot(toward).abs() < 0.34
                    })
                    .count();
                // Finish a lined-up draw while the pack closes. A genuine
                // melee threat still takes priority over the charge.
                let close = d.length() < if charge.is_some() { 1.55 } else { 2.1 };
                if close && hero.combat.cooldown[2] == 0 && safe(3.) {
                    action.direction = aim;
                    action.slots[2].pressed = true;
                } else if let Some(draw) = charge {
                    if close || draw.age(hero.combat.tick) + 1 >= draw.full_at() {
                        action.released = 2;
                    } else {
                        action.slots[1].held = true;
                    }
                } else if line >= 2
                    && d.length() >= 3.8
                    && hero.combat.cooldown[1] == 0
                    && b.draw.is_none()
                {
                    action.direction = aim;
                    action.slots[1] = SlotInput {
                        pressed: true,
                        held: true,
                    };
                } else {
                    let aligned = b.target == Some(m.id());
                    if !aligned {
                        action.direction = aim;
                    } else if d.length() < 3.2 && safe(0.85) {
                        action.direction = away;
                    } else if d.length() > 4.1 && d.length() < radius {
                        // Stay near the coin pull radius rather than kiting
                        // every normal mob all the way to the camp boundary.
                        action.direction = aim;
                    }
                    action.slots[0] = SlotInput {
                        held: true,
                        pressed: !aligned && b.draw.is_none(),
                    };
                }
            } else if hero.combat.bow.is_none()
                && d.length() < 3.1
                && (m.pos.y - hero.feet(1.).y).abs() < 1.4
                && navigation::clear(scene, pos, target, mobs)
            {
                self.blocked = 0;
                self.route = None;
                let ready = hero.combat.cooldown[1] == 0 && hero.combat.swing.is_none();
                if ready {
                    if hero.grounded {
                        action.jump = true
                    } else {
                        action.slots[1] = SlotInput {
                            pressed: true,
                            held: true,
                        };
                    }
                } else if d.length() < 2.2 {
                    action.slots[0].held = true;
                }
                action.direction = d.normalize_or_zero().round();
            } else if let Some(dir) = self.steer(scene, pos, target, 0.6, mobs) {
                action.direction = dir;
            } else if self.blocked >= 120 {
                self.skip = Some((m.id(), now + 600));
                self.switch(Phase::Hunt);
            }
        } else if pos.distance(camp.pos) > 1. {
            self.notice = "巡回练级点";
            if let Some(dir) = self.steer(scene, pos, camp.pos, 0.8, mobs) {
                action.direction = dir;
            } else if self.blocked >= 180 {
                self.leave(Some("道路受阻，已回城"));
            }
        } else {
            self.notice = if available || recommend::can_respawn(camp, radius, level, mobs) {
                "等待合适目标"
            } else {
                recommend::RELOCATE
            };
            self.blocked = 0;
        }
        action
    }
}

#[test]
fn guards_and_both_boss_ranks_are_never_patrol_targets() {
    use crate::{enemy::Arena, wild::sites};
    for region in Region::ALL {
        let mut arena = Arena::wild(region);
        let anchor = sites::camps(region)
            .iter()
            .find(|s| !s.elite)
            .unwrap()
            .center;
        let camp = Camp {
            region,
            pos: anchor,
        };
        let hero = Hero::field(region, anchor);
        let mut pilot = Pilot {
            radius: 10,
            ..default()
        };
        pilot.toggle();
        // Move one ordinary escort off its static reservation to the current
        // training camp, as can happen after a player draws it down the road.
        let guard = arena
            .mobs
            .iter_mut()
            .find(|m| m.protected_pack() && !m.elite())
            .unwrap();
        guard.pos = hero.feet(1.);
        pilot.hunt(camp, anchor, &hero, 1, &arena.mobs);
        assert!(
            pilot.target.is_none(),
            "{region:?}: picked a moving guard or a guarded target"
        );
        arena.mobs.retain(|m| !m.protected_pack());
        pilot.hunt(camp, anchor, &hero, 1, &arena.mobs);
        assert!(
            pilot.target.is_some(),
            "{region:?}: no valid ordinary target"
        );
        let mut arena = Arena::wild(region);
        arena.mobs.retain(|m| m.protected_pack());
        assert!(!recommend::can_respawn(camp, 400., 1, &arena.mobs));
    }
}
