//! Independent foot positions for chasing, platform traversal and knock-up arcs.
use crate::{
    combat::{Combat, HANG, Strike, in_sector},
    court,
    movement::JUMP_SPEED,
};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::time::Duration;

pub const THREAT: f32 = 100.;
pub const STRIDE_RATE: f32 = 4.7;
const HALF: f32 = 0.78;

#[derive(Resource)]
pub struct Arena {
    pub mobs: Vec<Demon>,
    body: Collider,
}

impl Default for Arena {
    fn default() -> Self {
        Self {
            mobs: vec![],
            body: Collider::capsule(0.32, 2. * (HALF - 0.32)),
        }
    }
}

impl Arena {
    pub fn battle() -> Self {
        // Two close targets for the opening sweep. The flankers close in later.
        Self {
            mobs: vec![
                Demon::new(2.35, -1.45, 96, 0),
                Demon::elite_guard(2.53, 1.36, 10),
                Demon::new(-5.8, 1.35, 80, 39),
                Demon::new(0.35, 4.48, 80, 96),
            ],
            ..default()
        }
    }
    pub fn remaining(&self) -> usize {
        self.mobs.iter().filter(|m| m.hp > 0).count()
    }

    pub fn advance(
        &mut self,
        target: Vec3,
        combat: &mut Combat,
        slide: &MoveAndSlide,
        dt: Duration,
    ) {
        for i in 0..self.mobs.len() {
            let mut separation = Vec2::ZERO;
            let m = &self.mobs[i];
            for other in &self.mobs {
                if other.hp == 0 || (other.pos.y - m.pos.y).abs() > 1. {
                    continue;
                }
                let v = (m.pos - other.pos).xz();
                separation += v.normalize_or_zero() * (1.56 - v.length()).max(0.) * 5.;
            }
            let m = &mut self.mobs[i];
            m.advance(target, separation, combat);
            if m.hp == 0 {
                continue;
            }
            let vel = m.vel;
            let mut landed = false;
            let result = slide.move_and_slide(
                &self.body,
                m.pos + Vec3::Y * HALF,
                Quat::IDENTITY,
                vel,
                dt,
                &MoveAndSlideConfig {
                    skin_width: 0.003,
                    ..default()
                },
                &default(),
                |hit| {
                    landed |= hit.normal.y > 0.78 && vel.y <= 0.;
                    MoveAndSlideHitResponse::Accept
                },
            );
            m.pos = result.position - Vec3::Y * HALF;
            m.grounded = landed;
            if landed {
                m.vel.y = 0.;
                m.traversing = false;
                m.stride += (m.pos - m.previous).xz().length() * STRIDE_RATE;
            }
        }
    }
}

pub struct Demon {
    pub pos: Vec3,
    pub previous: Vec3,
    pub face: Vec2,
    pub hp: i32,
    pub max: i32,
    elite: bool,
    pub windup: u8,
    pub slash: u8,
    pub flash: u8,
    pub damage: i32,
    pub number_time: u8,
    pub stride: f32,
    pub grounded: bool,
    pub fallen: u8,
    pub hang: u8,
    pub vel: Vec3,
    hang_y: f32,
    rest: u8,
    traversing: bool,
}

impl Demon {
    pub fn new(x: f32, z: f32, hp: i32, delay: u8) -> Self {
        let pos = vec3(x, 0.003, z);
        Self {
            pos,
            previous: pos,
            face: (-pos.xz()).normalize_or(Vec2::NEG_X),
            hp,
            max: hp,
            elite: false,
            windup: 0,
            slash: 0,
            flash: 0,
            damage: 0,
            number_time: 0,
            stride: 0.,
            grounded: true,
            fallen: 0,
            hang: 0,
            vel: Vec3::ZERO,
            hang_y: 0.,
            rest: delay,
            traversing: false,
        }
    }
    fn elite_guard(x: f32, z: f32, delay: u8) -> Self {
        Self {
            elite: true,
            ..Self::new(x, z, 132, delay)
        }
    }
    pub fn elite(&self) -> bool {
        self.elite
    }
    pub fn scale(&self) -> f32 {
        if self.elite() { 1.18 } else { 1. }
    }
    pub fn reach(&self) -> f32 {
        1.62 * self.scale()
    }
    pub fn charge(&self) -> u8 {
        if self.elite() { 29 } else { 34 }
    }

    fn advance(&mut self, target: Vec3, separation: Vec2, combat: &mut Combat) {
        self.previous = self.pos;
        self.flash = self.flash.saturating_sub(1);
        self.number_time = self.number_time.saturating_sub(1);
        self.slash = self.slash.saturating_sub(1);
        if self.hp == 0 {
            self.fallen = self.fallen.saturating_sub(1);
            return;
        }
        let diff = target - self.pos;
        let to = diff.xz().normalize_or(self.face);
        let distance = diff.xz().length();
        if self.hang > 0 {
            self.hang -= 1;
            self.vel = Vec3::Y * ((self.hang_y - self.pos.y) * 60.).clamp(0., 10.2);
            return;
        }
        if self.grounded {
            self.vel = Vec3::ZERO;
            if self.windup > 0 {
                self.windup -= 1;
                if self.windup == 0 {
                    self.slash = 10;
                    self.rest = 46;
                    if diff.y > -1.1
                        && diff.y < 0.90 * self.scale()
                        && in_sector(diff.xz(), self.face, self.reach(), THREAT)
                    {
                        combat.hurt(if self.elite() { 15 } else { 10 });
                    }
                }
            } else if self.rest > 0 {
                self.rest -= 1;
            } else {
                self.face = to;
                if distance < self.reach() - 0.23 && diff.y.abs() < 0.86 {
                    self.windup = self.charge();
                } else {
                    // Vault a raised slab in the chase path. A player's jump alone
                    // never triggers this, only a change in the terrain does.
                    let ahead = self.pos.xz() + to * distance.min(1.05);
                    if court::height(ahead) > self.pos.y + 0.3 {
                        self.traversing = true;
                        self.vel.y = 12.6;
                    }
                    let speed = if self.elite() { 2.08 } else { 2.38 };
                    let v = to * ((distance - 1.02) * 5.).clamp(-speed, speed) + separation;
                    self.vel.x = v.x;
                    self.vel.z = v.y;
                }
            }
        }
        if self.traversing {
            let v = to * (distance * 4.).min(2.85);
            self.vel.x = v.x;
            self.vel.z = v.y;
        }
        self.vel.y = (self.vel.y - 0.5).max(-20.);
    }

    pub fn hit(&mut self, kind: Strike, origin: Vec3, facing: Vec2) {
        self.damage = self.hp.min(kind.data().damage);
        self.hp -= self.damage;
        self.number_time = 20;
        self.flash = 10;
        let delta = (self.pos - origin).xz();
        let away = delta.normalize_or(facing);
        if self.hp == 0 {
            self.windup = 0;
            self.slash = 0;
            self.fallen = 20;
            return;
        }
        if self.elite() && matches!(kind, Strike::Light | Strike::Return | Strike::Dash) {
            return;
        }
        self.windup = 0;
        self.slash = 0;
        self.traversing = false;
        self.hang = 0;
        self.rest = 20;
        match kind {
            Strike::Plunge | Strike::Rising => {
                let (push, lift) = if kind == Strike::Rising {
                    (((1.5 - delta.length()) * 3.).clamp(0., 3.), JUMP_SPEED)
                } else if self.elite() {
                    (2.6, 7.75)
                } else {
                    (3.2, 9.5)
                };
                self.grounded = false;
                self.vel = vec3(away.x * push, lift, away.y * push);
                self.rest = 12;
            }
            k if k.aerial() => {
                self.hang = HANG;
                self.hang_y = self
                    .pos
                    .y
                    .max(origin.y)
                    .max(court::height(self.pos.xz()) + 0.48);
                self.vel = Vec3::ZERO;
                self.rest = 8;
            }
            _ => {}
        }
    }
}
