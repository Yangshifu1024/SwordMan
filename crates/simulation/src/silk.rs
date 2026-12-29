//! 千丝引。三枚针脚按落针顺序属于出招人。每步重新找当前生命，绝不持有怪物数组下标。
use crate::{
    archery::wall,
    combat::{Combat, Strike, in_sector},
    enemy::{Demon, MobId},
    input::SlotInput,
    movement::Hero,
    progression::{Progress, Stats},
    skills::Control,
};
use avian3d::prelude::MoveAndSlide;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const LIFE: u64 = 180;
const HEIGHT: Vec3 = Vec3::new(0., 0.9, 0.);
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Action {
    pub slot: u8,
    pub index: u8,
    pub age: u8,
    pub duration: u8,
    pub dir: Vec2,
    pub air: bool,
    tier: usize,
    distance: f32,
    reach: f32,
    degrees: f32,
    #[serde(skip)]
    stats: Stats,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Silk {
    pub action: Option<Action>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<(MobId, u64)>,
    pub flower: Option<(Vec3, u8)>,
    pub needle: Option<(Vec3, u8)>,
    request: Option<(u8, u8, Vec2)>,
    held: bool,
    air_hits: u8,
    air_step: bool,
    haste: u8,
    #[serde(skip)]
    pub speculative: bool,
}

impl Silk {
    #[cfg(any(test, headless))]
    pub(crate) fn pose(&self) -> Option<Box<Self>> {
        self.action.map(|a| {
            Box::new(Self {
                action: Some(a),
                ..default()
            })
        })
    }
    pub fn cancel(&mut self) {
        self.request = None;
        self.held = false;
    }
    pub fn interrupt(&mut self, tick: u64) {
        self.cancel();
        if self.action.is_some_and(|a| {
            a.age
                < match a.slot {
                    0 => a.duration / 2,
                    1 => 3,
                    _ => 7,
                }
        }) {
            self.action = None;
        }
        self.pins.retain(|&(_, end)| end > tick);
    }
    pub fn read(&mut self, keys: [SlotInput; 3], face: Vec2) {
        self.held = keys[0].held;
        if let Some(i) = keys.iter().rposition(|k| k.pressed)
            && self.action.is_none_or(|a| a.duration - a.age <= 9)
        {
            self.request = Some((i as u8, 9, face));
        }
    }
    pub fn speed(&self) -> f32 {
        let pace = match self.action {
            Some(a) if a.slot == 0 && a.tier >= 6 => 0.85,
            Some(a) if a.slot == 0 => 0.75,
            _ => 1.,
        };
        if self.haste > 0 { pace * 1.1 } else { pace }
    }
    pub fn slide(&self) -> Option<Vec2> {
        let a = self.action?;
        (a.slot == 1 && (3..=14).contains(&a.age)).then(|| a.dir * a.distance / 12.)
    }
    pub fn begin(&mut self, c: &mut Combat, air: bool, p: &Progress) {
        if !air {
            self.air_hits = 0;
            self.air_step = false;
        }
        self.flower = self.flower.and_then(|(x, t)| (t > 1).then(|| (x, t - 1)));
        self.needle = self.needle.and_then(|(x, t)| (t > 1).then(|| (x, t - 1)));
        self.haste = self.haste.saturating_sub(1);
        let mut next = 0;
        if let Some(a) = &mut self.action {
            a.age += 1;
            if a.age >= a.duration {
                if a.slot == 0 {
                    next = (a.index + 1) % 3;
                }
                self.action = None;
            }
        }
        if !self.action.is_some_and(|a| a.slot == 2 && a.age <= 7) {
            self.pins.retain(|&(_, end)| end > c.tick);
        }
        let Some((slot, ttl, dir)) = self.request.or(self.held.then_some((0, 1, c.face))) else {
            return;
        };
        self.request = (ttl > 1).then(|| (slot, ttl - 1, dir));
        if self.action.is_some() {
            return;
        }
        if slot == 2 && self.pins.is_empty()
            || air && (slot == 1 && self.air_step || slot == 0 && self.air_hits >= 3)
        {
            self.request = None;
            return;
        }
        let index = if slot == 0 { next } else { 0 };
        if index == 0 && c.cooldown[slot as usize] > 0 {
            return;
        }
        let stats = p.stats();
        let kind = [Strike::Needle, Strike::Weave, Strike::Cinch][slot as usize];
        let skill = kind.resolve(p.tier(), stats);
        let duration = match slot {
            0 => ([12., 13., 17.][index as usize] / stats.attack_speed).ceil() as u8,
            1 => 16,
            _ => 22,
        };
        if index == 0 {
            c.cooldown[slot as usize] = kind.cooldown();
        }
        if air && slot == 0 {
            self.air_hits += 1;
        }
        if air && slot == 1 {
            self.air_step = true;
        }
        self.request = None;
        self.action = Some(Action {
            slot,
            index,
            dir,
            age: 0,
            duration,
            air,
            tier: p.tier(),
            stats,
            distance: skill.distance,
            reach: skill.reach,
            degrees: skill.degrees,
        });
    }
    fn pin(&mut self, id: MobId, tick: u64) {
        if self.pins.len() == 3 {
            self.pins.remove(0);
        }
        self.pins.push((id, tick + LIFE));
    }
    // Keep positions separate from the three hit records. A,A,B is two points and three stitches.
    pub fn points(&self, hand: Vec3, mobs: &[Demon]) -> Vec<Vec3> {
        let mut points = Vec::with_capacity(4);
        for (i, &(id, _)) in self.pins.iter().enumerate() {
            if self.pins[..i].iter().any(|p| p.0 == id) {
                continue;
            }
            let Some(m) = mobs.iter().find(|m| m.id() == id && m.hp > 0) else {
                return Vec::new();
            };
            points.push(m.pos + HEIGHT);
        }
        points.push(hand);
        points
    }
    fn trim(&mut self, feet: Vec3, air: bool, mobs: &[Demon], clear: &impl Fn(Vec3, Vec3) -> bool) {
        if self.pins.is_empty() {
            return;
        }
        // The hot path runs on every fixed tick, including a full raid focusing one boss.
        let mut ids = [self.pins[0].0; 3];
        let mut count = 1usize;
        for &(id, _) in &self.pins[1..] {
            if !ids[..count].contains(&id) && count < 3 {
                ids[count] = id;
                count += 1;
            }
        }
        let hand = feet + HEIGHT;
        let mut resolved = [None::<Vec3>; 3];
        let mut remaining = count;
        for m in mobs {
            let mid = m.id();
            if let Some(slot) = ids[..count].iter().position(|&id| id == mid)
                && resolved[slot].is_none()
            {
                if within(m, feet, air) {
                    let pos = m.pos + HEIGHT;
                    if clear(hand, pos) {
                        resolved[slot] = Some(pos);
                    }
                }
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
        }
        self.pins
            .retain(|&(id, _)| ids[..count].iter().position(|&x| x == id).is_some_and(|i| resolved[i].is_some()));
        let Some(&(first, _)) = self.pins.first() else {
            return;
        };
        let mut distinct = [(first, Vec3::ZERO); 3];
        let mut dcount = 0usize;
        for &(id, _) in &self.pins {
            if !distinct[..dcount].iter().any(|&(x, _)| x == id) {
                let slot = ids[..count].iter().position(|&x| x == id).unwrap();
                distinct[dcount] = (id, resolved[slot].unwrap());
                dcount += 1;
            }
        }
        let kept = &distinct[..dcount];
        for i in (1..kept.len()).rev() {
            let (a, b) = (kept[i - 1].1, kept[i].1);
            if a.xz().distance_squared(b.xz()) > 81. || !clear(a, b) {
                self.pins.retain(|p| kept[i..].iter().any(|&(x, _)| x == p.0));
                break;
            }
        }
    }
}
fn within(m: &Demon, feet: Vec3, air: bool) -> bool {
    let d = m.pos - feet;
    m.hp > 0
        && d.xz().length_squared() <= 81.
        && d.y <= 1.8
        && d.y >= if air { -4. } else { -1.8 }
        && m.in_archery_bounds(feet)
}

/// Only two non-adjacent segments exist. Reject tangency, end caps and bridges at different heights.
pub fn knot(points: &[Vec3]) -> Option<Vec3> {
    let &[a, b, c, d] = points else { return None };
    let u = (b - a).xz();
    let v = (d - c).xz();
    let delta = (c - a).xz();
    let denom = u.perp_dot(v);
    let (lu, lv) = (u.length(), v.length());
    if lu < 0.5 || lv < 0.5 || denom.abs() < 0.25 * lu * lv {
        return None;
    }
    let s = delta.perp_dot(v) / denom;
    let t = delta.perp_dot(u) / denom;
    if s.min(1. - s) * lu < 0.25 || t.min(1. - t) * lv < 0.25 {
        return None;
    }
    let x = a.lerp(b, s);
    let y = c.lerp(d, t);
    ((x.y - y.y).abs() <= 0.6).then_some((x + y) * 0.5)
}
pub(crate) fn near(
    points: &[Vec3],
    center: Vec3,
    width: f32,
    clear: impl Fn(Vec3, Vec3) -> bool,
) -> Option<f32> {
    points
        .windows(2)
        .filter_map(|w| {
            let diff = w[1] - w[0];
            let t = ((center - w[0]).xz().dot(diff.xz()) / diff.xz().length_squared().max(1e-6))
                .clamp(0., 1.);
            let closest = w[0] + t * diff;
            let delta = center - closest;
            let d = delta.xz().length_squared();
            (d <= width * width && delta.y.abs() <= 1.2 && clear(closest, center)).then_some(d)
        })
        .min_by(f32::total_cmp)
}

impl Action {
    fn target(
        self,
        s: &Silk,
        feet: Vec3,
        mobs: &[Demon],
        clear: &impl Fn(Vec3, Vec3) -> bool,
    ) -> Option<usize> {
        let mut options = Vec::new();
        for (i, m) in mobs.iter().enumerate() {
            let v = (m.pos - feet).xz();
            if within(m, feet, self.air) && in_sector(v, self.dir, self.reach, self.degrees) {
                options.push((
                    s.pins.iter().any(|p| p.0 == m.id()),
                    v.length_squared(),
                    v.normalize_or_zero().dot(self.dir),
                    m.id(),
                    i,
                ));
            }
        }
        options.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(b.2.total_cmp(&a.2))
                .then(a.3.cmp(&b.3))
        });
        options
            .into_iter()
            .map(|o| o.4)
            .find(|&i| clear(feet + HEIGHT, mobs[i].pos + HEIGHT))
    }
    fn strike(
        self,
        c: &mut Combat,
        s: &mut Silk,
        feet: Vec3,
        mobs: &mut [Demon],
        clear: &impl Fn(Vec3, Vec3) -> bool,
    ) {
        if self.slot == 0 {
            if self.age != self.duration / 2 {
                return;
            }
            if let Some(i) = self.target(s, feet, mobs, clear) {
                let m = &mut mobs[i];
                s.needle = Some((m.pos + HEIGHT, 7));
                let base = [12., 13., if self.tier == 0 { 15. } else { 19. }][self.index as usize];
                self.deal(
                    c,
                    m,
                    feet,
                    Hit {
                        base,
                        scale: 1.,
                        pierce: false,
                        control: Control {
                            interrupt: self.index == 2 && self.tier >= 4,
                            ..default()
                        },
                    },
                );
                if m.hp > 0 {
                    s.pin(m.id(), c.tick);
                }
            }
            return;
        }
        let cinch = self.slot == 2;
        if self.age != if cinch { 7 } else { 15 } {
            return;
        }
        if !cinch && self.tier >= 3 {
            s.haste = 30;
        }
        if s.pins.is_empty() {
            return;
        }
        let points = s.points(feet + HEIGHT, mobs);
        let flower = knot(&points);
        let d = points.len() - 1;
        let n = s.pins.len() as f32;
        let base = if !cinch {
            [16., 20., 20., 20., 23., 23., 23.][self.tier]
        } else if self.tier == 0 {
            8. * n + 12. * (d - 1) as f32
        } else {
            11. * n + 14. * (d - 1) as f32
        };
        let center = flower.unwrap_or(points[d - 1]);
        let pull = match (flower.is_some(), self.tier) {
            (true, 6 | 5) => 1.2,
            (true, _) => 1.,
            (false, 0 | 1) => 0.65,
            _ => 0.8,
        };
        let scale = if cinch {
            self.stats.wave * if flower.is_some() { 1.1 } else { 1. }
        } else {
            self.stats.dash
        };
        let mut hits = Vec::with_capacity(6);
        for (i, m) in mobs.iter().enumerate() {
            if s.pins.iter().any(|p| p.0 == m.id()) {
                hits.push((false, 0., 0., m.id(), i));
            } else if within(m, feet, self.air)
                && let Some(dist) = near(&points, m.pos + HEIGHT, self.reach, clear)
                && clear(feet + HEIGHT, m.pos + HEIGHT)
            {
                hits.push((true, dist, (feet - m.pos).xz().length_squared(), m.id(), i));
            }
        }
        hits.sort_unstable_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
                .then(a.3.cmp(&b.3))
        });
        for (extra, _, _, _, i) in hits.into_iter().take(d + 3) {
            let m = &mut mobs[i];
            let control = Control {
                pull: if cinch {
                    (center - m.pos).xz().clamp_length_max(pull)
                } else {
                    Vec2::ZERO
                },
                slow: if !cinch && self.tier == 6 { 36 } else { 0 },
                interrupt: cinch && self.tier == 6 && flower.is_some(),
                ..default()
            };
            let factor = if !extra {
                1.
            } else if cinch {
                0.60
            } else {
                0.55
            };
            self.deal(
                c,
                m,
                feet,
                Hit {
                    base,
                    scale: scale * factor,
                    pierce: cinch && d >= 2 && self.tier >= 4,
                    control,
                },
            );
        }
        if cinch {
            s.pins.clear();
            s.flower = flower.map(|p| (p, 12));
        }
    }
    fn deal(self, c: &mut Combat, m: &mut Demon, feet: Vec3, hit: Hit) {
        let armor = if hit.pierce {
            m.defense().min(m.armor / 2)
        } else {
            m.defense()
        };
        let crit = c.roll(self.stats.crit);
        let damage = self
            .stats
            .scaled_damage(hit.base, armor, c.chain, hit.scale, 1., crit);
        let kind = if self.air {
            [Strike::SkyNeedle, Strike::SkyWeave, Strike::SkyCinch]
        } else {
            [Strike::Needle, Strike::Weave, Strike::Cinch]
        }[self.slot as usize];
        let before = m.hp;
        m.critical = crit;
        m.hit(kind, feet, c.face, damage, true);
        c.credit(m, before, self.stats);
        m.limited_control(hit.control);
    }
}
struct Hit {
    base: f32,
    scale: f32,
    pierce: bool,
    control: Control,
}
pub fn step(h: &mut Hero, mobs: &mut [Demon], slide: &MoveAndSlide) {
    let Some(mut s) = h.combat.silk.take() else {
        return;
    };
    let feet = h.feet(1.);
    let clear = |a, b| wall(slide, a, b - a).is_none();
    let air = !h.grounded;
    if !s.pins.is_empty() {
        s.trim(feet, air, mobs, &clear);
    }
    if let Some(a) = s.action {
        a.strike(&mut h.combat, &mut s, feet, mobs, &clear);
        if a.slot == 0 && a.age == a.duration / 2 {
            s.trim(feet, air, mobs, &clear);
        }
    }
    h.combat.silk = Some(s);
}
// Personal replay has no authority over the monster list. Extrapolate only the local pose and preview.
pub fn predict(h: &mut Hero, mobs: &[Demon], slide: &MoveAndSlide) {
    let feet = h.feet(1.);
    let Some(s) = h.combat.silk.as_mut() else {
        return;
    };
    let Some(a) = s.action else { return };
    if a.slot == 0
        && a.age == a.duration / 2
        && let Some(i) = a.target(s, feet, mobs, &|from, to| {
            wall(slide, from, to - from).is_none()
        })
    {
        s.speculative = true;
        s.pin(mobs[i].id(), h.combat.tick);
        s.needle = Some((mobs[i].pos + HEIGHT, 7));
    }
    if a.slot == 1 && a.age == 15 && a.tier >= 3 {
        s.haste = 30;
    }
    if a.slot == 2 && a.age == 7 {
        // Only the authoritative damage tick can produce a blossom.
        s.pins.clear();
    }
}

#[cfg(test)]
mod tests;
