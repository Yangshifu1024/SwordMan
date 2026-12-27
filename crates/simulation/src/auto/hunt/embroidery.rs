//! 绣娘只提交方向和按键。出手后的命中、针序、绷线和收线仍由战斗系统判定。
use super::*;
use crate::{
    combat::{Strike, in_sector},
    progression::SKILL_LEVELS,
    silk::Silk,
    skills::Skill,
};

// 普通转向也会迈步，给边界和障碍留出余量。
const STEP_CLEARANCE: f32 = 0.4;
const DIRECTIONS: [Vec2; 8] = [
    Vec2::X,
    Vec2::Y,
    Vec2::NEG_X,
    Vec2::NEG_Y,
    Vec2::ONE,
    Vec2::NEG_ONE,
    vec2(1., -1.),
    vec2(-1., 1.),
];

pub(super) fn needle(hero: &Hero, level: u16) -> Skill {
    let tier = SKILL_LEVELS
        .partition_point(|&required| required <= level)
        .saturating_sub(1);
    Strike::Needle.resolve(tier, hero.stats)
}

pub(super) struct Plan<'a> {
    pub hero: &'a Hero,
    pub silk: &'a Silk,
    pub needle: Skill,
    pub camp: Camp,
    pub pos: Vec2,
    pub radius: f32,
    pub mobs: &'a [Demon],
    pub zones: &'a navigation::Zones,
}

impl Plan<'_> {
    fn can_move(&self, end: Vec2) -> bool {
        end.distance(self.camp.pos) <= self.radius
            && self.zones.clear(Scene::Field(self.camp.region), self.pos, end)
    }

    fn pinned(&self, m: &Demon) -> bool {
        self.silk.pins.iter().any(|p| p.0 == m.id())
    }

    /// None 表示没有安全出招方案。招式尚未结束时允许原地等待。
    pub(super) fn choose(&self, quarry: &Demon, safe: impl Fn(&Demon) -> bool) -> Option<Actions> {
        let c = &self.hero.combat;
        let pins = &self.silk.pins;
        if let Some(a) = self.silk.action.filter(|a| a.age + 1 < a.duration) {
            let mut input = Actions::default();
            let d = quarry.pos.xz() - self.hero.feet(1.).xz();
            // 只在首针判定后追近，穿柳延长射程后可连步。敌人扎堆时原地分针。
            // 云锦天成出针时保留八成半移速，可以多靠近半米。
            let spacing = if self.needle.tier == 6 { 4. } else { 4.5 };
            if a.slot == 0
                && (a.index == 0 || self.needle.tier >= 2)
                && a.age >= a.duration / 2
                && d.length() > spacing
                && !self.mobs.iter().any(|m| {
                    m.hp > 0
                        && m.id() != quarry.id()
                        && m.pos.xz().distance_squared(self.hero.feet(1.).xz())
                            <= self.needle.reach.powi(2)
                })
            {
                let dir = d.normalize().round();
                if self.can_move(self.pos + dir.normalize() * STEP_CLEARANCE) {
                    input.direction = dir;
                }
            }
            return Some(input);
        }

        if let Some(first) = pins.first()
            && c.cooldown[2] == 0
            && (pins.len() == 3
                || pins.len() == 2
                    && pins.iter().all(|p| p.0 == quarry.id())
                    && quarry.hp <= self.hero.stats.attack / 2
                || first.1.saturating_sub(c.tick) < 38)
        {
            return self.finish(quarry, safe);
        }
        self.aim(safe)
    }

    fn aim(&self, safe: impl Fn(&Demon) -> bool) -> Option<Actions> {
        let feet = self.hero.feet(1.);
        let faces: [Vec2; 9] = std::array::from_fn(|i| {
            if i == 0 {
                self.hero.combat.face
            } else {
                DIRECTIONS[i - 1].normalize()
            }
        });
        // 飞针会先找未中针的敌人。逐个检查射程内所有活物，任何不合格者
        // 都能否决整个扇区。平分时先保留朝向，再按固定八向选。
        let mut scores = [Some((0_usize, 0_usize)); 9];
        for m in self.mobs.iter().filter(|m| m.hp > 0) {
            let d = m.pos - feet;
            if d.xz().length_squared() > self.needle.reach.powi(2) {
                continue;
            }
            let allowed = safe(m);
            if allowed
                && (d.y.abs() > 1.8
                    || !m.in_archery_bounds(feet)
                    || !self.zones.clear(
                        Scene::Field(self.camp.region),
                        self.pos,
                        m.pos.xz() - self.camp.region.origin().xz(),
                    ))
            {
                continue;
            }
            let fresh = usize::from(!self.pinned(m));
            for (score, face) in scores.iter_mut().zip(faces) {
                if let Some((new, total)) = score
                    && in_sector(d.xz(), face, self.needle.reach, self.needle.degrees)
                {
                    if allowed {
                        *new += fresh;
                        *total += 1;
                    } else {
                        *score = None;
                    }
                }
            }
        }
        let mut best = (0, 0);
        let mut input = Actions::default();
        for (i, score) in scores.into_iter().enumerate() {
            if let Some(value) = score
                && value > best
                && (i == 0 || self.can_move(self.pos + faces[i] * STEP_CLEARANCE))
            {
                best = value;
                input.direction = if i == 0 {
                    Vec2::ZERO
                } else {
                    DIRECTIONS[i - 1]
                };
                input.slots[0].held = true;
            }
        }
        input.slots[0].held.then_some(input)
    }

    fn finish(&self, quarry: &Demon, safe: impl Fn(&Demon) -> bool) -> Option<Actions> {
        let hand = self.hero.feet(1.) + Vec3::Y * 0.9;
        let mut line = self.silk.points(hand, self.mobs);
        if line.len() < 2 {
            return None;
        }
        let weave = Strike::Weave.resolve(self.needle.tier, self.hero.stats);
        let cinch = Strike::Cinch.resolve(self.needle.tier, self.hero.stats);
        let max_width = weave.reach.max(cinch.reach);
        let pad = weave.distance + max_width + 0.5;
        let (mut min_xz, mut max_xz) = (line[0].xz(), line[0].xz());
        for p in &line[1..] {
            min_xz = min_xz.min(p.xz());
            max_xz = max_xz.max(p.xz());
        }
        min_xz -= Vec2::splat(pad);
        max_xz += Vec2::splat(pad);
        let nearby_mobs: Vec<&Demon> = self
            .mobs
            .iter()
            .filter(|m| {
                m.hp > 0
                    && (self.pinned(m)
                        || (m.pos.xz().cmpge(min_xz).all() && m.pos.xz().cmple(max_xz).all()))
            })
            .collect();
        let score = |line: &[Vec3], width: f32| {
            let mut extra = 0;
            for &m in &nearby_mobs {
                let pinned = self.pinned(m);
                if pinned
                    || crate::silk::near(line, m.pos + Vec3::Y * 0.9, width, |_, _| true).is_some()
                {
                    if !safe(m) {
                        return None;
                    }
                    extra += i32::from(!pinned);
                }
            }
            Some(extra.min(3) + i32::from(crate::silk::knot(line).is_some()) * 2)
        };
        let mut input = Actions::default();
        let mut best = score(&line, cinch.reach);
        input.slots[2].pressed = best.is_some();
        if self.silk.pins.len() == 3 && self.hero.combat.cooldown[1] == 0 {
            let target = quarry.pos.xz() - self.camp.region.origin().xz();
            for dir in DIRECTIONS {
                let shift = dir.normalize() * weave.distance;
                let end = self.pos + shift;
                if end.distance(self.camp.pos) > self.radius
                    || end.distance(target) > self.needle.reach
                {
                    continue;
                }
                *line.last_mut().unwrap() = hand + vec3(shift.x, 0., shift.y);
                let retreat = target.distance(self.pos) < 1.6 && target.distance(end) > 2.5;
                if let Some(rating) = score(&line, max_width)
                    && rating + i32::from(retreat) > best.unwrap_or(0)
                    && self.can_move(end)
                {
                    best = Some(rating + i32::from(retreat));
                    input.direction = dir;
                    input.slots[1].pressed = true;
                    input.slots[2].pressed = false;
                }
            }
        }
        best.map(|_| input)
    }
}
