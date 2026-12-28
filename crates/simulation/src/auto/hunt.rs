mod embroidery;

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
        self.replan_cooldown = self.replan_cooldown.saturating_sub(1);
        if self.checkpoint.distance_squared(pos) > 0.35 * 0.35 {
            self.checkpoint = pos;
            self.blocked = 0;
        }
        self.blocked = self.blocked.saturating_add(1);
        if self.blocked >= 180 {
            return None;
        }
        let had_route = self.route.is_some();
        if self.blocked.is_multiple_of(60) {
            self.route = None;
            self.replan_cooldown = 0;
        } else if self.goal.distance_squared(goal) > 0.6 * 0.6 {
            if self
                .route
                .as_mut()
                .is_some_and(|route| route.retarget(goal, mobs))
            {
                self.goal = goal;
            } else if self.replan_cooldown == 0 {
                self.route = None;
            }
        }
        if let Some(route) = &mut self.route {
            match route.direction(pos, mobs) {
                Some(Vec2::ZERO) if self.goal.distance_squared(goal) > 0.6 * 0.6 => {
                    self.route = None;
                }
                Some(dir) => return Some(dir),
                None => self.route = None,
            }
        } else if !had_route && self.blocked > 1 && !self.blocked.is_multiple_of(12) {
            return None;
        }
        self.goal = goal;
        self.replan_cooldown = 12;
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
        let safe = |m: &Demon| {
            m.hp > 0
                && m.home.is_none_or(|h| h.evading == 0)
                && !m.protected_pack()
                && recommend::eligible(level, m.level)
                && (m.pos.xz() - origin).distance_squared(camp.pos) <= radius * radius
                && !occupied.contains(m.pos.xz() - origin)
        };
        let eligible = |m: &&Demon| {
            let ordinary = safe(m);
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
            if let Some(silk) = &hero.combat.silk
                && let needle = embroidery::needle(hero, level)
                && d.length() <= needle.reach
                && m.in_archery_bounds(hero.feet(1.))
                && (m.pos.y - hero.feet(1.).y).abs() < 1.8
                && occupied.clear(scene, pos, target)
            {
                self.route = None;
                self.blocked = 0;
                let plan = embroidery::Plan {
                    hero,
                    silk,
                    needle,
                    camp,
                    pos,
                    radius,
                    mobs,
                    zones: &occupied,
                };
                if let Some(input) = plan.choose(m, safe) {
                    return input;
                }
                self.notice = "等待安全出招";
            } else if let Some(r) = &hero.combat.rain
                && d.length() <= 4.8
                && (m.pos.y - hero.feet(1.).y).abs() < 2.7
                && occupied.clear(scene, pos, target)
            {
                self.blocked = 0;
                self.route = None;
                let aim = d.normalize_or_zero().round();
                let end = pos - aim.normalize_or_zero() * 4.1;
                if d.length() < 1.8
                    && hero.combat.cooldown[2] == 0
                    && end.distance(camp.pos) <= radius
                    && occupied.clear(scene, pos, end)
                {
                    action.direction = -aim;
                    action.slots[2].pressed = true;
                } else if r.recast == 0
                    && r.flight.is_none()
                    && r.action.is_none()
                    && hero.combat.cooldown[1] == 0
                    && d.length() >= 3.5
                {
                    // 优先覆盖密集的怪群，仍须覆盖当前目标。不把伞投向障碍物或保护区。
                    let range = r.radius();
                    let score = |axis: Vec2| {
                        let point = pos + axis.normalize_or_zero() * 4.8;
                        if point.distance(target) > range || !occupied.clear(scene, pos, point) {
                            return 0;
                        }
                        mobs.iter()
                            .filter(|mob| {
                                mob.hp > 0
                                    && !mob.protected_pack()
                                    && (mob.pos.xz() - origin).distance_squared(point)
                                        <= range * range
                            })
                            .count()
                    };
                    let mut best = (score(aim), aim);
                    for axis in [
                        Vec2::X,
                        Vec2::Y,
                        Vec2::NEG_X,
                        Vec2::NEG_Y,
                        Vec2::ONE,
                        Vec2::NEG_ONE,
                        vec2(1., -1.),
                        vec2(-1., 1.),
                    ] {
                        let hits = score(axis);
                        if hits > best.0 {
                            best = (hits, axis);
                        }
                    }
                    if best.0 > 0 {
                        action.direction = best.1;
                        action.slots[1].pressed = true;
                    } else {
                        action.direction = aim;
                        action.slots[0].held = true;
                    }
                } else {
                    if hero.combat.face.dot(d.normalize_or_zero()) < 0.8 {
                        action.direction = aim;
                    }
                    action.slots[0].held = true;
                }
            } else if let Some(b) = &hero.combat.bow
                && d.length() <= 7.35
                && (m.pos.y - hero.feet(1.).y).abs() < 2.7
                && m.in_archery_bounds(hero.feet(1.))
                && occupied.clear(scene, pos, target)
            {
                self.blocked = 0;
                self.route = None;
                let toward = d.normalize_or_zero();
                let aim = toward.round();
                let away = -aim.normalize_or_zero();
                let safe = |distance: f32| {
                    let end = pos + away * distance;
                    end.distance(camp.pos) <= radius
                        && occupied.clear(scene, pos, end)
                        && !mobs.iter().any(|other| {
                            let v = other.pos.xz() - origin - pos;
                            other.hp > 0
                                && (0. ..=distance + 0.55).contains(&v.dot(away))
                                && v.perp_dot(away).abs() < 0.75
                        })
                };
                let charge = b.draw.filter(|draw| draw.kind.slot() == 1 && !draw.fired);
                // Finish a draw while the pack closes. A genuine
                // melee threat still takes priority over the charge.
                let close = d.length() < if charge.is_some() { 1.55 } else { 2.1 };
                if close && hero.combat.cooldown[2] == 0 && safe(3.) {
                    action.slots[2].pressed = true;
                } else if let Some(draw) = charge {
                    if close || draw.age(hero.combat.tick) + 1 >= draw.full_at() {
                        action.released = 2;
                    } else {
                        action.slots[1].held = true;
                    }
                } else if !close
                    && d.length() >= 3.8
                    && hero.combat.cooldown[1] == 0
                    && b.draw.is_none()
                    && mobs
                        .iter()
                        .filter(|other| {
                            let v = other.pos.xz() - origin - pos;
                            other.hp > 0
                                && !other.protected_pack()
                                && other.in_archery_bounds(hero.feet(1.))
                                && v.length_squared() <= 11.5 * 11.5
                                && occupied.clear(scene, pos, other.pos.xz() - origin)
                        })
                        .take(2)
                        .count()
                        >= 2
                {
                    action.slots[1] = SlotInput {
                        pressed: true,
                        held: true,
                    };
                } else {
                    if d.length() < 3.4 && safe(0.9) {
                        action.direction = away;
                    } else if d.length() > 6.2 && d.length() < radius {
                        action.direction = aim;
                    }
                    action.slots[0] = SlotInput {
                        held: true,
                        pressed: b.draw.is_none(),
                    };
                }
            } else if hero.combat.bow.is_none()
                && hero.combat.silk.is_none()
                && d.length() < 3.1
                && (m.pos.y - hero.feet(1.).y).abs() < 1.4
                && occupied.sight(scene, pos, target)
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
            } else if let Some(dir) = self.steer(scene, pos, target, 0.6, mobs).or_else(|| {
                let approach = target - d.normalize_or_zero() * 0.45;
                self.steer(scene, pos, approach, 0.8, mobs)
            }) {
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

#[cfg(test)]
mod tests;
