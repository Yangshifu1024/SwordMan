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
        let safe = |m: &Demon| {
            m.hp > 0
                && !m.protected_pack()
                && recommend::eligible(level, m.level)
                && (m.pos.xz() - origin).distance_squared(camp.pos) <= radius * radius
                && !occupied(m.pos.xz() - origin)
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
            if let Some(s) = &hero.combat.silk
                && d.length() <= 5.7
                && m.in_archery_bounds(hero.feet(1.))
                && (m.pos.y - hero.feet(1.).y).abs() < 1.8
                && navigation::clear(scene, pos, target, mobs)
            {
                self.route = None;
                self.blocked = 0;
                if s.action.is_some_and(|a| a.age + 1 < a.duration) {
                    return action;
                }
                use crate::combat::Strike;
                let tier = crate::progression::SKILL_LEVELS
                    .partition_point(|&required| required <= level)
                    .saturating_sub(1);
                let toward = d.normalize_or_zero();
                let pinned = s.pins.iter().any(|p| p.0 == m.id());
                if !s.pins.is_empty()
                    && hero.combat.cooldown[2] == 0
                    && (s.pins.len() == 3
                        || pinned && m.hp <= hero.stats.attack / 2
                        || s.pins[0].1.saturating_sub(hero.combat.tick) < 38)
                {
                    let hand = hero.feet(1.) + Vec3::Y * 0.9;
                    let mut line = s.points(hand, mobs);
                    if line.len() < 2 {
                        return action;
                    }
                    let weave = Strike::Weave.resolve(tier, hero.stats);
                    let cinch = Strike::Cinch.resolve(tier, hero.stats);
                    let score = |line: &[Vec3], width: f32| {
                        let mut extra = 0;
                        for other in mobs.iter().filter(|m| m.hp > 0) {
                            let pinned = s.pins.iter().any(|p| p.0 == other.id());
                            if pinned
                                || crate::silk::near(
                                    line,
                                    other.pos + Vec3::Y * 0.9,
                                    width,
                                    |_, _| true,
                                )
                                .is_some()
                            {
                                if !safe(other) {
                                    return -1;
                                }
                                extra += i32::from(!pinned);
                            }
                        }
                        extra.min(3) + i32::from(crate::silk::knot(line).is_some()) * 2
                    };
                    let mut best = score(&line, cinch.reach);
                    action.slots[2].pressed = best >= 0;
                    if s.pins.len() == 3 && hero.combat.cooldown[1] == 0 {
                        for dir in [
                            Vec2::X,
                            Vec2::Y,
                            Vec2::NEG_X,
                            Vec2::NEG_Y,
                            Vec2::ONE,
                            Vec2::NEG_ONE,
                            vec2(1., -1.),
                            vec2(-1., 1.),
                        ] {
                            let shift = dir.normalize() * weave.distance;
                            let end = pos + shift;
                            if end.distance(camp.pos) > radius || end.distance(target) > 5.7 {
                                continue;
                            }
                            *line.last_mut().unwrap() = hand + vec3(shift.x, 0., shift.y);
                            let rating = score(&line, weave.reach.max(cinch.reach));
                            let retreat = d.length() < 1.6 && target.distance(end) > 2.5;
                            if rating >= 0
                                && rating + i32::from(retreat) > best.max(0)
                                && navigation::clear(scene, pos, end, mobs)
                            {
                                best = rating + i32::from(retreat);
                                action.direction = dir;
                                action.slots[1].pressed = true;
                                action.slots[2].pressed = false;
                            }
                        }
                    }
                } else {
                    if hero.combat.face.dot(toward) < 0.81 {
                        action.direction = toward.round();
                    }
                    // J prefers an unpinned enemy even when it is farther than our quarry.
                    // Hold fire if this cone could start an unwanted fight.
                    let face = if action.direction == Vec2::ZERO {
                        hero.combat.face
                    } else {
                        action.heading()
                    };
                    let needle = Strike::Needle.resolve(tier, hero.stats);
                    action.slots[0].held = !mobs.iter().any(|other| {
                        other.hp > 0
                            && crate::combat::in_sector(
                                other.pos.xz() - hero.feet(1.).xz(),
                                face,
                                needle.reach,
                                needle.degrees,
                            )
                            && !safe(other)
                    });
                }
            } else if let Some(r) = &hero.combat.rain
                && d.length() <= 4.8
                && (m.pos.y - hero.feet(1.).y).abs() < 2.7
                && navigation::clear(scene, pos, target, mobs)
            {
                self.blocked = 0;
                self.route = None;
                let aim = d.normalize_or_zero().round();
                let end = pos - aim.normalize_or_zero() * 4.1;
                if d.length() < 1.8
                    && hero.combat.cooldown[2] == 0
                    && end.distance(camp.pos) <= radius
                    && navigation::clear(scene, pos, end, mobs)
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
                        if point.distance(target) > range
                            || !navigation::clear(scene, pos, point, mobs)
                        {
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
                let pack = mobs
                    .iter()
                    .filter(|other| {
                        let v = other.pos.xz() - origin - pos;
                        other.hp > 0
                            && !other.protected_pack()
                            && other.in_archery_bounds(hero.feet(1.))
                            && v.length_squared() <= 11.5 * 11.5
                            && navigation::clear(scene, pos, other.pos.xz() - origin, mobs)
                    })
                    .count();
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
                } else if pack >= 2
                    && d.length() >= 3.8
                    && hero.combat.cooldown[1] == 0
                    && b.draw.is_none()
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

#[cfg(test)]
mod tests;
