//! Kestrel's 60 Hz move list. All positions and directions use world XZ and feet Y.
use crate::{
    enemy::{Demon, MobId},
    input::SlotInput,
    movement::{Hero, JUMP_SPEED},
};
use bevy::prelude::*;
use std::collections::{HashSet, VecDeque};

pub const PLUNGE_HIT: u8 = 14;
pub const RADIUS: f32 = 3.6;
pub const HANG: u8 = 16;
pub const LIFE: i32 = 100;
pub const ARC: f32 = 120.;
const BUFFER: u8 = 15;
const AIR: [Strike; 3] = [Strike::Air1, Strike::Air2, Strike::Air3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strike {
    Light,
    Return,
    Rising,
    Air1,
    Air2,
    Air3,
    Heavy,
    Plunge,
    Dash,
}
use Strike::*;

pub struct Move {
    pub clip: &'static str,
    pub start: u8,
    pub end: u8,
    pub length: u8,
    pub damage: i32,
    pub reach: f32,
    pub degrees: f32,
    low: f32,
    high: f32,
}

impl Strike {
    pub const ALL: [Self; 9] = [Light, Return, Rising, Air1, Air2, Air3, Heavy, Plunge, Dash];
    pub fn data(self) -> Move {
        // Active frames [start, end), length, damage and reach match the base sword.
        let (clip, start, end, length, damage, reach, degrees, low, high) = match self {
            Light => ("Slash01", 7, 11, 24, 10, 2.22, ARC, 0.55, 1.4),
            Return => ("Slash02", 8, 13, 28, 14, 2.23, ARC, 0.4, 1.5),
            Rising => ("RisingSlash", 6, 11, 26, 16, 2.22, ARC, 0.1, 1.95),
            Air1 => ("AirSlash1", 5, 9, 20, 10, 2.22, ARC, 0.12, 1.85),
            Air2 => ("AirSlash2", 4, 8, 19, 12, 2.24, ARC, 0.1, 2.1),
            Air3 => ("AirSlash3", 6, 10, 23, 16, 2.35, ARC, 0.05, 1.95),
            Heavy => ("Heavy", 15, 20, 42, 26, 2.37, 140., 0.1, 1.85),
            Plunge => ("Plunge", PLUNGE_HIT, 15, 36, 36, RADIUS, 360., 0., 0.),
            Dash => ("Lunge", 8, 15, 36, 18, 2.42, 86., 0.65, 1.2),
        };
        Move {
            clip,
            start,
            end,
            length,
            damage,
            reach,
            degrees,
            low,
            high,
        }
    }
    pub fn aerial(self) -> bool {
        AIR.contains(&self)
    }
    pub fn strong(self) -> bool {
        matches!(self, Heavy | Plunge | Rising | Air3)
    }
}

/// A new swing owns one damage window, including all its active frames.
/// Chaining, cancelling or finishing the strike drops its target history.
#[derive(Debug)]
pub struct Swing {
    pub kind: Strike,
    pub started_at: u64,
    pub t: u8,
    hits: HashSet<MobId>,
}

pub fn in_sector(delta: Vec2, face: Vec2, reach: f32, degrees: f32) -> bool {
    let distance = delta.length();
    distance <= reach && delta.dot(face) + 0.0001 >= (degrees * 0.5).to_radians().cos() * distance
}

impl Swing {
    pub fn has_hit(&self) -> bool {
        !self.hits.is_empty()
    }

    pub fn diving(&self) -> bool {
        self.kind == Plunge && self.t < PLUNGE_HIT
    }

    pub fn animation_frame(&self) -> f32 {
        let f = self.t.saturating_sub(1);
        if self.kind != Plunge || f <= PLUNGE_HIT {
            return f as f32;
        }
        // The GLB stores 21 alternative weapon lengths at frames 14..34.
        match f {
            15..=17 => 14.,
            18..=20 => 14. + 20. * (f - 17) as f32 / 3.,
            _ => (f + 14) as f32,
        }
    }

    fn connects(&self, delta: Vec3, facing: Vec2, m: &Demon) -> bool {
        let d = self.kind.data();
        if self.kind == Plunge {
            return delta.length_squared() <= RADIUS * RADIUS;
        }
        let low = if self.t == d.start && matches!(self.kind, Air1 | Air3) {
            1.
        } else {
            d.low
        };
        delta.y + 1.75 * m.scale() > low
            && delta.y + 0.05 < d.high
            && in_sector(delta.xz(), facing, d.reach, d.degrees)
    }
}

pub struct Combat {
    pub face: Vec2,
    pub swing: Option<Swing>,
    pub air_count: usize,
    pub stop: u8,
    pub hang: u8,
    pub cooldown: u8,
    pub life: i32,
    pub invulnerable: u8,
    pub wave: Option<(Vec3, u8)>,
    pub tick: u64,
    pub chain: u16,
    chain_time: u8,
    held: bool,
    queue: VecDeque<Strike>,
    ttl: u8,
}

impl Default for Combat {
    fn default() -> Self {
        Self {
            face: Vec2::X,
            swing: None,
            air_count: 0,
            stop: 0,
            hang: 0,
            cooldown: 0,
            life: LIFE,
            invulnerable: 0,
            wave: None,
            tick: 0,
            chain: 0,
            chain_time: 0,
            held: false,
            queue: VecDeque::new(),
            ttl: 0,
        }
    }
}

impl Combat {
    pub fn diving(&self) -> bool {
        self.swing.as_ref().is_some_and(Swing::diving)
    }
    pub fn lifted(&self) -> bool {
        self.swing
            .as_ref()
            .is_some_and(|a| a.kind == Rising && a.has_hit())
    }
    pub fn hurt(&mut self, damage: i32) {
        if self.invulnerable != 0 {
            return;
        }
        self.life = (self.life - damage).max(0);
        self.invulnerable = 48;
        if self.life == 0 {
            self.swing = None;
            self.queue.clear();
        }
    }
    pub fn release(&mut self) {
        self.held = false;
        self.queue.clear();
    }
    pub fn read(&mut self, inputs: [SlotInput; 3], airborne: bool, slots: [Strike; 3]) {
        let buttons = slots.into_iter().zip(inputs);
        self.held = buttons.clone().any(|(kind, key)| kind == Light && key.held);
        if airborne
            && buttons
                .clone()
                .any(|(kind, key)| kind == Heavy && key.pressed)
        {
            if !self.diving() {
                self.queue.clear();
                self.queue.push_back(Plunge);
                self.ttl = BUFFER;
            }
            return;
        }
        for (kind, key) in buttons {
            if !key.pressed || kind == Dash && self.cooldown > 6 {
                continue;
            }
            if kind == Light {
                let spent = if airborne {
                    3 + self.air_count
                } else {
                    match self.swing.as_ref().map(|s| s.kind) {
                        Some(Light) => 1,
                        Some(Return) => 2,
                        Some(Rising) => 3,
                        _ => 0,
                    }
                };
                if spent + self.queue.iter().filter(|&&s| s == Light).count() >= 6 {
                    continue;
                }
            }
            if self.queue.is_empty() {
                self.ttl = self.buffer(kind);
            }
            if self.queue.len() == 6 {
                self.queue.pop_back();
            }
            self.queue.push_back(kind);
        }
    }
    fn buffer(&self, kind: Strike) -> u8 {
        if kind == Dash
            && let Some(a) = &self.swing
        {
            return BUFFER.max(a.kind.data().end.saturating_sub(a.t) + 1);
        }
        BUFFER
    }

    fn allowed(&self, key: Strike, air: bool) -> Option<Strike> {
        if self.diving() {
            return None;
        }
        if key == Plunge {
            return air.then_some(Plunge);
        }
        if air
            && key == Heavy
            && let Some(a) = &self.swing
            && (a.kind.aerial() || a.kind == Rising)
        {
            return (a.t
                >= if a.kind == Rising {
                    13
                } else {
                    a.kind.data().end
                })
            .then_some(Plunge);
        }
        if air && key == Light {
            let ready = match &self.swing {
                None => true,
                Some(a) if a.kind.aerial() => a.t >= 10,
                Some(a) if a.kind == Rising => a.t >= 13,
                Some(a) if matches!(a.kind, Light | Return) => a.t >= a.kind.data().end,
                _ => false,
            };
            return if ready {
                AIR.get(self.air_count).copied()
            } else {
                None
            };
        }
        if key == Dash && self.cooldown != 0 {
            return None;
        }
        match &self.swing {
            None => Some(key),
            Some(a) if key == Dash && a.t >= a.kind.data().end => Some(Dash),
            Some(Swing {
                kind: Light,
                t: 12..=19,
                hits,
                ..
            }) => match key {
                Light => Some(Return),
                Heavy if !hits.is_empty() => Some(Heavy),
                _ => None,
            },
            Some(Swing {
                kind: Return,
                t: 14..=21,
                hits,
                ..
            }) => match key {
                Light => Some(Rising),
                Heavy if !hits.is_empty() => Some(Heavy),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn begin(&mut self, air: bool) {
        self.tick += 1;
        self.cooldown = self.cooldown.saturating_sub(1);
        self.invulnerable = self.invulnerable.saturating_sub(1);
        self.chain_time = self.chain_time.saturating_sub(1);
        if self.chain_time == 0 {
            self.chain = 0;
        }
        self.wave = self
            .wave
            .and_then(|(pos, t)| (t < 27).then_some((pos, t + 1)));
        let request = self.queue.front().copied().or(self.held.then_some(Light));
        let next = request.and_then(|key| self.allowed(key, air));
        if let Some(kind) = next {
            if kind.aerial() {
                self.air_count += 1;
            } else {
                self.hang = 0;
            }
            if kind == Dash {
                self.cooldown = 120;
            }
            self.swing = Some(Swing {
                kind,
                t: 0,
                started_at: self.tick,
                hits: HashSet::new(),
            });
        }
        self.ttl = self.ttl.saturating_sub(1);
        if next.is_some() || self.ttl == 0 || self.queue.front() == Some(&Dash) && self.cooldown > 6
        {
            self.queue.pop_front();
            if let Some(&key) = self.queue.front() {
                self.ttl = self.buffer(key);
            }
        }
    }

    pub fn landed(&mut self) {
        self.air_count = 0;
        self.hang = 0;
        if self.swing.as_ref().is_some_and(|a| a.kind.aerial()) {
            self.swing = None;
        }
    }
}

impl Hero {
    pub fn resolve(&mut self, mobs: &mut [Demon]) {
        let Some(mut a) = self.combat.swing.take() else {
            return;
        };
        let origin = self.feet(1.);
        if a.diving() {
            if !self.grounded {
                a.t = (a.t + 1).min(PLUNGE_HIT - 1);
                self.combat.swing = Some(a);
                return;
            }
            a.t = PLUNGE_HIT;
            self.combat.wave = Some((origin, 0));
        }
        let d = a.kind.data();
        if (d.start..d.end).contains(&a.t) {
            for m in mobs {
                let delta = m.pos - origin;
                if m.hp == 0 || !a.connects(delta, self.combat.face, m) || !a.hits.insert(m.id()) {
                    continue;
                }
                if a.hits.len() == 1 {
                    if a.kind == Rising && self.grounded {
                        self.launch(JUMP_SPEED);
                    } else if a.kind.aerial() {
                        self.combat.hang = HANG;
                        self.velocity *= 0.35;
                        self.velocity.y = 0.;
                    }
                    self.combat.stop = match a.kind {
                        Heavy | Plunge => 5,
                        Rising => 4,
                        k if k.aerial() => 2,
                        _ => 3,
                    };
                }
                m.hit(a.kind, origin, self.combat.face);
                self.combat.chain = self.combat.chain.saturating_add(1);
                self.combat.chain_time = 66;
            }
        }
        a.t += 1;
        self.combat.swing = (a.t < d.length).then_some(a);
    }
}
