//! Fixed-step bow actions. Rendered transforms never enter aim or collision.
use crate::{
    character::CharacterId,
    combat::{Combat, Strike},
    enemy::{Demon, MobId},
    input::SlotInput,
    movement::Hero,
    progression::{Progress, Stats},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

const RADIUS: f32 = 0.06;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Bow {
    pub draw: Option<Draw>,
    pub target: Option<MobId>,
    pub direction: Vec3,
    pub mark: Vec3,
    pub last_shot: u64,
    memory: u8,
    pending: [u8; 3],
    held: bool,
    air_shots: u8,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Draw {
    pub kind: Strike,
    pub start: u64,
    pub tier: usize,
    pub segment: u8,
    pub fired: bool,
    pub stats: Stats,
    critical: bool,
    range: f32,
}

impl Draw {
    fn frame(&self, t: u8) -> u8 {
        (f32::from(t) / self.stats.attack_speed).ceil() as u8
    }
    pub fn age(&self, tick: u64) -> u8 {
        tick.saturating_sub(self.start).min(255) as u8
    }
}
impl Bow {
    pub fn read(&mut self, input: [SlotInput; 3]) {
        self.held = input[0].held;
        for (slot, key) in input.iter().enumerate() {
            if key.pressed {
                self.pending[slot] = 5;
                if slot == 0 {
                    self.target = None;
                }
            }
        }
    }
    pub fn cancel(&mut self) {
        self.pending = [0; 3];
        self.held = false;
        if self.draw.is_some_and(|d| !d.fired) {
            self.draw = None;
        }
        self.target = None;
        self.memory = 0;
    }
    pub fn advance(&mut self, c: &mut Combat, p: &Progress, air: bool) {
        if !air {
            self.air_shots = 0;
        }
        self.memory = self.memory.saturating_sub(1);
        if self.memory == 0 && self.draw.is_none() {
            self.target = None;
        }
        if self.draw.is_some_and(|d| d.age(c.tick) >= d.frame(20)) {
            self.draw = None;
        }
        let next = match self.draw {
            Some(d) if d.segment < 2 && d.age(c.tick) >= d.frame(12) => Some(d.segment + 1),
            None if c.cooldown[0] == 0 => Some(0),
            _ => None,
        };
        if let Some(segment) = next
            && (self.held || self.pending[0] > 0)
            && (!air || self.air_shots < 3)
        {
            if segment == 0 {
                c.cooldown[0] = 30;
            }
            let kind = if air {
                Strike::SkyVolley
            } else {
                Strike::Volley
            };
            let stats = p.stats();
            self.draw = Some(Draw {
                kind,
                start: c.tick,
                tier: p.tier(),
                segment,
                stats,
                range: kind.skill(p).reach,
                critical: c.roll(stats.crit),
                fired: false,
            });
            self.pending[0] = 0;
        }
        self.pending = self.pending.map(|n| n.saturating_sub(1));
    }
    pub fn speed(&self) -> f32 {
        self.draw
            .map_or(1., |d| if d.tier >= 4 { 0.75 } else { 0.7 })
    }
}

#[derive(Clone)]
pub struct Arrow {
    pub owner: CharacterId,
    pub placement: u64,
    pub start: u64,
    pub pos: Vec3,
    pub direction: Vec3,
    pub speed: f32,
    pub remaining: f32,
    pub distance: f32,
    pub draw: Draw,
    pub base: f32,
    hit: Vec<MobId>,
}

pub fn wall(slide: &MoveAndSlide, origin: Vec3, delta: Vec3) -> Option<f32> {
    let (dir, len) = Dir3::new_and_length(delta).ok()?;
    slide
        .spatial_query
        .cast_shape(
            &Collider::sphere(RADIUS),
            origin,
            Quat::IDENTITY,
            dir,
            &ShapeCastConfig {
                max_distance: len,
                ..default()
            },
            &default(),
        )
        .map(|h| h.distance)
}

fn select(
    mobs: &[Demon],
    feet: Vec3,
    face: Vec2,
    range: f32,
    preferred: Option<MobId>,
    slide: &MoveAndSlide,
) -> Option<(MobId, Vec3)> {
    let chest = feet + Vec3::Y * 1.08;
    let mut best = None;
    for m in mobs {
        if m.hp <= 0 || !m.in_archery_bounds(feet) {
            continue;
        }
        let v = m.pos + Vec3::Y * (0.9 * m.scale()) - chest;
        let distance = v.length();
        let heading = v.xz().normalize_or(face);
        let cosine = heading.dot(face);
        let retained = preferred == Some(m.id());
        if distance > range
            || (!retained && cosine < 30f32.to_radians().cos())
            || (v.xz().length() > 0.35 && v.y.abs() > v.xz().length() * 55f32.to_radians().tan())
        {
            continue;
        }
        let key = (!retained, -cosine, distance, m.id());
        if best.as_ref().is_some_and(|(k, _)| *k <= key) || wall(slide, chest, v).is_some() {
            continue;
        }
        best = Some((key, (m.id(), v)));
    }
    best.map(|(_, v)| v)
}

pub fn shoot(
    hero: &mut Hero,
    owner: CharacterId,
    mobs: &[Demon],
    slide: &MoveAndSlide,
) -> Option<Arrow> {
    let feet = hero.feet(1.);
    let c = &mut hero.combat;
    let bow = c.bow.as_mut()?;
    let mut d = bow.draw?;
    if d.fired {
        hero.yaw = (-bow.direction.z).atan2(bow.direction.x);
        return None;
    }
    let target = select(mobs, feet, c.face, d.range, bow.target, slide);
    bow.target = target.map(|v| v.0);
    let face = target.map_or(c.face, |(_, v)| v.xz().normalize_or(c.face));
    let forward = vec3(face.x, 0., face.y);
    let chest = feet + Vec3::Y * 1.08;
    let origin = chest + forward * 0.28;
    let dir = target.map_or(forward, |(_, v)| {
        if v.xz().length() <= 0.36 {
            forward
        } else {
            (v - forward * 0.28).normalize_or(forward)
        }
    });
    bow.direction = dir;
    c.face = face;
    hero.yaw = (-face.y).atan2(face.x);
    bow.mark = origin + dir * wall(slide, origin, dir * d.range).unwrap_or(d.range);
    if d.age(c.tick) < d.frame(5) {
        return None;
    }
    d.fired = true;
    bow.draw = Some(d);
    if !hero.grounded {
        if bow.air_shots >= 3 {
            return None;
        }
        bow.air_shots += 1;
    }
    bow.last_shot = c.tick;
    bow.memory = 30;
    if wall(slide, chest, origin - chest).is_some() {
        return None;
    }
    let base = match d.segment {
        0 => 12.,
        1 => 14.,
        _ if d.tier > 0 => 21.,
        _ => 15.,
    };
    Some(Arrow {
        owner,
        placement: hero.placement,
        start: c.tick,
        pos: origin,
        direction: dir,
        speed: if d.segment == 2 && d.tier >= 2 {
            28.
        } else {
            24.
        },
        remaining: d.range,
        distance: 0.,
        base,
        draw: d,
        hit: vec![],
    })
}

// Sweep against a moving vertical capsule in the target's rest frame. The
// first contact is the earliest valid root on either cap or the cylinder.
fn contact(origin: Vec3, delta: Vec3, scale: f32) -> Option<f32> {
    let r = 0.33 * scale + RADIUS;
    let (bottom, top) = (0.33 * scale, 1.42 * scale);
    let sphere = |p: Vec3, v: Vec3| {
        let c = p.length_squared() - r * r;
        if c <= 0. {
            return Some(0.);
        }
        let b = p.dot(v);
        let a = v.length_squared();
        if b >= 0. || b * b < a * c {
            return None;
        }
        let t = c / (-b + (b * b - a * c).sqrt());
        (t <= 1.).then_some(t)
    };
    let side = sphere(origin.with_y(0.), delta.with_y(0.))
        .filter(|t| (bottom..=top).contains(&(origin.y + t * delta.y)));
    [
        side,
        sphere(origin - Vec3::Y * bottom, delta),
        sphere(origin - Vec3::Y * top, delta),
    ]
    .into_iter()
    .flatten()
    .min_by(f32::total_cmp)
}

impl Arrow {
    pub fn step(&mut self, hero: &mut Hero, mobs: &mut [Demon], slide: &MoveAndSlide) -> bool {
        if hero.placement != self.placement || hero.combat.life <= 0 {
            return false;
        }
        let len = self.remaining.min(self.speed / 60.);
        let delta = self.direction * len;
        let wall_distance = wall(slide, self.pos, delta);
        let feet = hero.feet(1.);
        let mut contacts = vec![];
        for (i, m) in mobs.iter().enumerate() {
            if m.hp <= 0 || self.hit.contains(&m.id()) || !m.in_archery_bounds(feet) {
                continue;
            }
            let origin = self.pos - m.previous;
            let relative = delta - (m.pos - m.previous);
            if origin.xz().length_squared()
                > (relative.xz().length() + m.scale() * 0.33 + RADIUS).powi(2)
            {
                continue;
            }
            if let Some(t) = contact(origin, relative, m.scale())
                && wall_distance.is_none_or(|w| t * len < w)
            {
                contacts.push((t, m.id(), i));
            }
        }
        contacts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        if let Some((_, id, i)) = contacts.first().copied() {
            let m = &mut mobs[i];
            self.hit.push(id);
            let d = self.draw;
            let amount = d
                .stats
                .scaled_damage(self.base, m.defense(), 0, 1., 1., d.critical);
            m.critical = d.critical;
            let before = m.hp;
            m.hit(
                d.kind,
                self.pos,
                self.direction.xz().normalize_or(Vec2::X),
                amount,
                true,
            );
            hero.combat.credit(m, before, d.stats);
            return false;
        }
        self.remaining -= len;
        self.distance += len;
        self.pos += delta;
        wall_distance.is_none() && self.remaining > 0.0001
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swept_capsule_catches_crossings_caps_and_overlap() {
        assert_eq!(contact(Vec3::Y, Vec3::X, 1.), Some(0.));
        let t = contact(vec3(-2., 1., 0.), Vec3::X * 4., 1.).unwrap();
        assert!((t - 0.4025).abs() < 0.0001);
        assert!(contact(vec3(0., 2., 0.), Vec3::NEG_Y, 1.).is_some());
        assert!(contact(vec3(0., 2., 0.), Vec3::X, 1.).is_none());
    }
}
