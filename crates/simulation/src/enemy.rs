//! Independent foot positions for chasing, platform traversal and knock-up arcs.
pub(crate) mod boss;
mod leader;
mod separation;
use crate::{
    character::CharacterId,
    combat::{Combat, HANG, Strike, in_sector},
    court,
    movement::JUMP_SPEED,
    skills::{Control, in_line},
    wild::{Home, Kind, Population},
};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

/// One life in this simulation, independent of spawn point and storage order.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct MobId(u64);

impl MobId {
    #[cfg(headless)]
    pub(crate) fn number(self) -> u64 {
        self.0
    }
    fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(
            NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
                .expect("mob instance IDs exhausted"),
        )
    }
}

pub const THREAT: f32 = 100.;
pub const STRIDE_RATE: f32 = 4.7;
const HALF: f32 = 0.78;

pub struct GuardSpawn {
    pos: Vec2,
    hp: i32,
    delay: u8,
    pub elite: bool,
}

// Shared by the encounter and its prewarmed model and damage-number pools.
pub const GUARDS: [GuardSpawn; 4] = [
    GuardSpawn {
        pos: Vec2::new(2.35, -1.45),
        hp: 96,
        delay: 0,
        elite: false,
    },
    GuardSpawn {
        pos: Vec2::new(2.53, 1.36),
        hp: 132,
        delay: 10,
        elite: true,
    },
    GuardSpawn {
        pos: Vec2::new(-5.8, 1.35),
        hp: 80,
        delay: 39,
        elite: false,
    },
    GuardSpawn {
        pos: Vec2::new(0.35, 4.48),
        hp: 80,
        delay: 96,
        elite: false,
    },
];

/// Characters in this arena, sampled before movement for the current tick.
pub struct Target<'a> {
    pub id: CharacterId,
    pub pos: Vec3,
    pub combat: &'a mut Combat,
}

pub struct Arena {
    pub arrows: Vec<crate::archery::Arrow>,
    pub flashes: Vec<(crate::archery::ShotPicture, u8)>,
    pub pictures: Vec<crate::archery::Flight>,
    pub salvos: Vec<crate::archery::Salvo>,
    pub trial: Option<crate::endgame::Run>,
    pub mobs: Vec<Demon>,
    pub wild: Option<Population>,
    body: Collider,
    neighbors: separation::Neighbors,
}

impl Default for Arena {
    fn default() -> Self {
        Self {
            trial: None,
            arrows: vec![],
            flashes: vec![],
            pictures: vec![],
            salvos: vec![],
            mobs: vec![],
            wild: None,
            body: Collider::capsule(0.32, 2. * (HALF - 0.32)),
            neighbors: default(),
        }
    }
}

impl Arena {
    pub fn battle() -> Self {
        // Two close targets for the opening sweep. The flankers close in later.
        Self {
            mobs: GUARDS
                .iter()
                .map(|spawn| Demon {
                    elite: spawn.elite,
                    ..Demon::new(
                        spawn.pos.x,
                        spawn.pos.y,
                        crate::balance::monster_life(spawn.hp),
                        spawn.delay,
                    )
                })
                .collect(),
            ..default()
        }
    }
    pub fn remaining(&self) -> usize {
        self.mobs.iter().filter(|m| m.hp > 0).count()
    }

    pub fn advance(
        &mut self,
        targets: &mut [Target<'_>],
        slide: &MoveAndSlide,
        dt: Duration,
        epoch: u32,
    ) {
        if let Some(pop) = &mut self.wild {
            #[cfg(headless)]
            self.mobs.retain(|m| m.manual_reward.is_none() || m.hp > 0);
            pop.prepare(&mut self.mobs, targets);
        }
        // prepare() may have replaced a life. Inactive living actors still
        // repel their neighbours, even though their own update is skipped.
        let need_neighbors = self.mobs.iter().any(|m| {
            m.home.is_none_or(|h| h.active)
                && m.hp > 0
                && m.hang == 0
                && if m.grounded {
                    m.stagger == 0 && m.windup == 0 && m.rest == 0
                } else {
                    m.traversing
                }
        });
        if need_neighbors {
            self.neighbors.rebuild(&self.mobs);
        }
        for (i, m) in self.mobs.iter_mut().enumerate() {
            if m.home.is_some_and(|h| !h.active) {
                m.previous = m.pos;
                continue;
            }
            m.advance_with_slide(targets, Some(slide), || self.neighbors.force(i));
            if m.hp == 0 {
                continue;
            }
            // Pull is an additive displacement constrained by the same world
            // sweep as ordinary movement, including during an aerial hold.
            let pull = m.pull.clamp_length_max(0.14);
            m.pull -= pull;
            let vel = m.vel + vec3(pull.x, 0., pull.y) * 60.;
            let start = m.pos + Vec3::Y * HALF;
            let key = (epoch != 0).then(|| {
                [
                    epoch,
                    dt.subsec_nanos(),
                    start.x.to_bits(),
                    start.y.to_bits(),
                    start.z.to_bits(),
                    vel.x.to_bits(),
                    vel.y.to_bits(),
                    vel.z.to_bits(),
                ]
            });
            let (pos, landed) = if let Some(k) = key
                && let Some((pos, landed)) = m.last_sweep.get(&k)
            {
                (pos, landed)
            } else {
                let mut landed = false;
                let result = slide.move_and_slide(
                    &self.body,
                    start,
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
                if let Some(k) = key {
                    m.last_sweep.insert(k, (result.position, landed));
                }
                (result.position, landed)
            };
            m.pos = pos - Vec3::Y * HALF;
            if need_neighbors {
                self.neighbors.moved(i, m.pos);
            }
            m.grounded = landed;
            if landed {
                m.vel.y = 0.;
                m.traversing = false;
                m.stride += (m.pos - m.previous).xz().length() * STRIDE_RATE;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct ThreatEntry {
    actor: CharacterId,
    value: f32,
}

impl Default for ThreatEntry {
    fn default() -> Self {
        Self {
            actor: CharacterId(0),
            value: 0.,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Demon {
    #[cfg(headless)]
    #[serde(skip)]
    pub(crate) manual_reward: Option<bool>,
    pub air_ward: bool,
    id: MobId,
    pub kind: Kind,
    pub level: u16,
    pub(crate) home: Option<Home>,
    pub(crate) overhead: bool,
    hunt: leader::Hunt,
    pub(crate) sequence: boss::Sequence,
    pub pos: Vec3,
    pub previous: Vec3,
    pub face: Vec2,
    pub hp: i32,
    pub max: i32,
    elite: bool,
    pub windup: u8,
    pub(crate) windup_target: Option<CharacterId>,
    strike_point: Vec2,
    pub slash: u8,
    pub flash: u8,
    pub damage: i32,
    pub critical: bool,
    pub armor: i32,
    pub slow: u8,
    pub stagger: u8,
    pub weaken: u8,
    pull: Vec2,
    pub number_time: u8,
    pub stride: f32,
    pub grounded: bool,
    pub fallen: u8,
    pub hang: u8,
    pub vel: Vec3,
    hang_y: f32,
    rest: u8,
    traversing: bool,
    #[serde(skip)]
    pub(crate) return_ticks: u8,
    #[serde(skip)]
    focus: Option<CharacterId>,
    #[serde(skip)]
    threats: [ThreatEntry; 4],
    #[serde(skip)]
    last_sweep: crate::simulation::SweepMemo<(Vec3, bool)>,
}

impl Demon {
    pub fn new(x: f32, z: f32, hp: i32, delay: u8) -> Self {
        let pos = vec3(x, 0.003, z);
        Self {
            #[cfg(headless)]
            manual_reward: None,
            id: MobId::fresh(),
            air_ward: false,
            kind: Kind::Guard,
            level: 1,
            home: None,
            overhead: false,
            hunt: default(),
            sequence: default(),
            pos,
            previous: pos,
            face: (-pos.xz()).normalize_or(Vec2::NEG_X),
            hp,
            max: hp,
            elite: false,
            windup: 0,
            windup_target: None,
            strike_point: Vec2::ZERO,
            slash: 0,
            flash: 0,
            damage: 0,
            critical: false,
            armor: 0,
            slow: 0,
            stagger: 0,
            weaken: 0,
            pull: Vec2::ZERO,
            number_time: 0,
            stride: 0.,
            grounded: true,
            fallen: 0,
            hang: 0,
            vel: Vec3::ZERO,
            hang_y: 0.,
            rest: delay,
            traversing: false,
            return_ticks: 0,
            focus: None,
            threats: [ThreatEntry::default(); 4],
            last_sweep: default(),
        }
    }
    pub fn id(&self) -> MobId {
        self.id
    }
    pub fn elite(&self) -> bool {
        use crate::inventory::EnemyRank;
        self.elite
            || matches!(
                self.kind.rank(),
                EnemyRank::Elite | EnemyRank::Leader | EnemyRank::Boss
            )
    }
    pub fn scale(&self) -> f32 {
        if self.kind.is_boss() {
            1.36
        } else if self.kind.is_leader() {
            1.32
        } else if self.elite() {
            1.18
        } else {
            1.
        }
    }
    pub fn defense(&self) -> i32 {
        if self.weaken > 0 {
            self.armor / 2
        } else {
            self.armor
        }
    }

    pub(crate) fn clear_pull_and_threat(&mut self) {
        self.pull = Vec2::ZERO;
        self.focus = None;
        self.threats = [ThreatEntry::default(); 4];
    }

    pub(crate) fn add_threat(&mut self, actor: CharacterId, amount: f32) {
        if self.hp == 0 || amount <= 0. || self.home.is_some_and(|h| h.evading > 0) {
            return;
        }
        let cap = (self.max as f32 * 2.).max(20.);
        if let Some(slot) = self
            .threats
            .iter_mut()
            .find(|e| e.value > 0. && e.actor == actor)
        {
            slot.value = (slot.value + amount).min(cap);
            return;
        }
        if let Some(slot) = self.threats.iter_mut().min_by(|a, b| a.value.total_cmp(&b.value)) {
            *slot = ThreatEntry {
                actor,
                value: amount.min(cap),
            };
        }
    }

    fn threat_of(&self, actor: CharacterId) -> f32 {
        self.threats
            .iter()
            .find(|e| e.value > 0. && e.actor == actor)
            .map_or(0., |e| e.value)
    }

    fn decay_threat(&mut self) {
        for entry in &mut self.threats {
            if entry.value > 0. {
                entry.value *= 0.992;
                if entry.value < 0.5 {
                    *entry = ThreatEntry::default();
                }
            }
        }
    }

    pub(crate) fn pursuit_speed(&self) -> f32 {
        use Kind::*;
        if self.kind == Guard || self.home.is_none() {
            return if self.kind == Guard && self.elite() {
                2.08
            } else {
                2.38
            };
        }
        if self.attack().projectile {
            return 2.85;
        }
        if matches!(
            self.kind.base(),
            Wolf | WolfKing
                | Fox
                | FrostWolf
                | FrostFang
                | PackFang
                | MoonWolf
                | InkHound
                | Otter
                | SandRam
                | Ibex
                | WingLizard
                | CloudEagle
                | AstralDrake
        ) {
            return 3.85;
        }
        if self.elite() && !self.kind.is_leader() && !self.kind.is_boss() {
            3.15
        } else {
            3.45
        }
    }

    #[cfg(test)]
    fn advance_with(&mut self, targets: &mut [Target<'_>], separation: impl FnOnce() -> Vec2) {
        self.advance_with_slide(targets, None, separation);
    }

    // Only a grounded pursuit consumes separation. Deferring it here keeps
    // windups, hits, hangs and leashing on their original control paths.
    fn advance_with_slide(
        &mut self,
        targets: &mut [Target<'_>],
        slide: Option<&MoveAndSlide>,
        separation: impl FnOnce() -> Vec2,
    ) {
        self.previous = self.pos;
        self.flash = self.flash.saturating_sub(1);
        self.weaken = self.weaken.saturating_sub(1);
        if self.grounded {
            self.slow = self.slow.saturating_sub(1);
        }
        self.number_time = self.number_time.saturating_sub(1);
        self.slash = self.slash.saturating_sub(1);
        if self.hp == 0 {
            self.clear_pull_and_threat();
            self.fallen = self.fallen.saturating_sub(1);
            return;
        }
        self.decay_threat();
        if self.hang > 0 {
            self.hang -= 1;
            self.vel = Vec3::Y * ((self.hang_y - self.pos.y) * 60.).clamp(0., 10.2);
            return;
        }
        if self.grounded {
            self.vel = Vec3::ZERO;
            if self.stagger > 0 {
                self.stagger -= 1;
                self.rest = self.rest.saturating_sub(1);
            } else if self.windup > 0 {
                self.advance_windup(targets, slide);
            } else if self.rest > 0 {
                self.rest -= 1;
            } else {
                self.pursue(targets, slide, separation);
            }
        } else if self.traversing {
            self.pursue(targets, slide, separation);
        }
        self.vel.y = (self.vel.y - 0.5).max(-20.);
        // The colonel follows through the committed lane. Both advances
        // use the normal world sweep and stop short of the warned endpoint.
        if self.grounded
            && self.slash > 0
            && (self.kind.base() == Kind::BannerChief || self.charges_forward())
        {
            let speed = (self.strike_point - self.pos.xz())
                .dot(self.face)
                .clamp(0., 0.26)
                * 60.;
            self.vel.x = self.face.x * speed;
            self.vel.z = self.face.y * speed;
        }
    }

    fn pursue(
        &mut self,
        targets: &[Target<'_>],
        slide: Option<&MoveAndSlide>,
        separation: impl FnOnce() -> Vec2,
    ) {
        let distance_sq = |pos: Vec3| self.pos.xz().distance_squared(pos.xz());
        let score = |t: &Target<'_>| {
            let d2 = distance_sq(t.pos);
            let stick = if self.focus == Some(t.id) { 0.60 } else { 1.0 };
            let hate = self.threat_of(t.id);
            let weight = 1.0 + (hate / (self.max as f32 * 0.15).max(10.0)).min(3.0);
            (d2 * stick) / weight
        };
        let Some(target) = targets
            .iter()
            .filter(|t| t.combat.life > 0 && self.can_target(t.pos))
            .min_by(|a, b| score(a).total_cmp(&score(b)).then(a.id.cmp(&b.id)))
        else {
            self.focus = None;
            self.threats = [ThreatEntry::default(); 4];
            if self.grounded {
                self.return_home();
            }
            return;
        };
        self.return_ticks = 0;
        self.focus = Some(target.id);
        let diff = target.pos - self.pos;
        let to = diff.xz().normalize_or(self.face);
        let distance = diff.xz().length();
        if self.grounded {
            self.face = to;
            if self.kind.is_boss() {
                self.plan_boss();
            } else if self.kind.is_leader() {
                self.plan_leader();
            }
            if distance < self.reach() - 0.23
                && self.attack_height(target.pos).abs() < 0.86
                && self.clear_shot(target.pos, slide)
            {
                if self.kind.is_boss() {
                    self.commit_boss();
                } else if self.kind.is_leader() {
                    self.commit_leader();
                } else {
                    self.overhead = !self.overhead;
                    if matches!(self.kind.base(), Kind::HookElder | Kind::TwinKites) {
                        self.face =
                            Vec2::from_angle(if self.overhead { 0.24 } else { -0.24 }).rotate(to);
                    }
                }
                self.windup = self.charge();
                self.windup_target = Some(target.id);
                self.strike_point = target.pos.xz();
                return;
            }
            if self.kind == Kind::CliffDart && self.home.is_some_and(Home::perched) {
                return;
            }
            // Vault a raised slab in the chase path. A player's jump alone
            // never triggers this, only a change in the terrain does.
            let ahead = self.pos.xz() + to * distance.min(1.05);
            if let Some(home) = self.home {
                let surface_y = home.surface_height(ahead);
                if surface_y > self.pos.y + 0.3 && target.pos.y > self.pos.y + 0.3 {
                    self.traversing = true;
                    self.vel.y = 12.6_f32.max(((surface_y - self.pos.y + 0.55) * 60.).sqrt());
                }
            } else if court::height(ahead) > self.pos.y + 0.3 {
                self.traversing = true;
                self.vel.y = 12.6;
            }
            let speed = self.pursuit_speed();
            let speed = if self.slow > 0 { speed * 0.5 } else { speed };
            let v = to * ((distance - 1.02) * 5.).clamp(-speed, speed) + separation();
            self.vel.x = v.x;
            self.vel.z = v.y;
        }
        if self.traversing {
            let v = to * (distance * 4.).min(2.85);
            self.vel.x = v.x;
            self.vel.z = v.y;
        }
    }

    // The bell targets a point on the ground. Moving the victim does not
    // move either the warning or the eventual hit test.
    pub(crate) fn drop_zone(&self) -> Option<(Vec2, f32)> {
        if let crate::wild::species::Area::Drop(radius) = self.attack().area {
            Some((self.strike_point, radius))
        } else {
            None
        }
    }

    // The preview and strike iterate the same locked directions. A target
    // standing in the overlap of the two kites is still struck only once.
    pub(crate) fn lane_directions(&self) -> impl Iterator<Item = Vec2> {
        let other = match self.kind {
            Kind::MirrorBearer => Some(-self.face),
            Kind::TwinKites => {
                Some(Vec2::from_angle(if self.overhead { -0.48 } else { 0.48 }).rotate(self.face))
            }
            _ => None,
        };
        std::iter::once(self.face).chain(other)
    }

    fn advance_windup(&mut self, targets: &mut [Target<'_>], slide: Option<&MoveAndSlide>) {
        // A telegraphed swing keeps its facing and victim, even if a closer
        // character arrives. Losing that victim makes this swing miss.
        let target = targets.iter_mut().find(|t| {
            Some(t.id) == self.windup_target && t.combat.life > 0 && self.can_target(t.pos)
        });
        if target.is_none() {
            self.windup_target = None;
        }
        self.windup -= 1;
        if self.windup != 0 {
            return;
        }
        self.windup_target = None;
        self.slash = 10;
        self.rest = self.attack().recovery;
        if let Some(t) = target {
            let diff = t.pos - self.pos;
            let inside = if let Some((point, radius)) = self.drop_zone() {
                point.distance_squared(t.pos.xz()) <= radius * radius
            } else if let Some(core) = self.safe_core() {
                (core..=self.reach()).contains(&diff.xz().length())
            } else if let Some(width) = self.line_width() {
                self.lane_directions()
                    .any(|dir| in_line(diff.xz(), dir * self.reach(), width))
            } else {
                in_sector(diff.xz(), self.face, self.reach(), self.threat())
            };
            let height = self.attack_height(t.pos);
            if height > -1.1
                && height < 0.90 * self.scale()
                && inside
                && self.clear_shot(t.pos, slide)
            {
                let life = t.combat.life;
                t.combat.hurt(self.strike_damage());
                if self.kind == Kind::IceGuard && t.combat.life < life {
                    t.combat.shove = self.face * 0.68;
                }
                return;
            }
        }
        if self.overhead
            && !self.kind.is_leader()
            && self.attack().braced
            && !matches!(
                self.kind.base(),
                Kind::HookElder | Kind::ChainChief | Kind::BannerChief
            )
        {
            self.rest = self.rest.max(90);
        }
    }

    pub(crate) fn limited_control(&mut self, c: Control) {
        self.control(c);
        if !self.elite() {
            self.pull = self.pull.clamp_length_max(1.2);
        }
    }
    pub fn control(&mut self, c: Control) {
        if self.hp == 0 || self.elite() || self.home.is_some_and(|h| h.evading > 0) {
            return;
        }
        self.pull += c.pull;
        self.stagger = self.stagger.max(c.stagger);
        self.slow = self.slow.max(c.slow);
        self.weaken = self.weaken.max(c.weaken);
        self.hang = self.hang.max(c.hang);
        if c.interrupt {
            self.windup = 0;
            self.windup_target = None;
            self.rest = self.rest.max(20);
        }
        if c.slam {
            self.hang = 0;
            self.vel.y = -15.;
        }
    }

    pub fn hit(&mut self, kind: Strike, origin: Vec3, facing: Vec2, amount: i32, path: bool) {
        if self.home.is_some_and(|h| h.evading > 0) {
            return;
        }
        if kind.aerial() {
            self.air_ward = false;
        }
        let amount = if self.air_ward {
            (amount / 4).max(1)
        } else {
            amount
        };
        let amount = if self.shielding() {
            (amount * 2 / 3).max(1)
        } else {
            amount
        };
        self.damage = self.hp.min(amount);
        self.hp -= self.damage;
        self.number_time = 20;
        self.flash = 10;
        let delta = (self.pos - origin).xz();
        let away = delta.normalize_or(facing);
        if self.hp == 0 {
            self.windup = 0;
            self.windup_target = None;
            self.slash = 0;
            self.fallen = 20;
            self.clear_pull_and_threat();
            if self.kind.is_leader()
                && let Some(home) = &mut self.home
                && home.wait == 0
            {
                // Set immediately so even a same-tick snapshot sees this kill.
                let roll = (self.id.0 as u32).wrapping_mul(0x9e37_79b9).rotate_left(11);
                home.wait = self.kind.rank().encounter().delay(roll);
                home.chase = false;
            }
            return;
        }
        let armored = self.attack().braced && (1..=14).contains(&self.windup);
        if self.kind.is_leader()
            || self.kind.is_boss()
            || path
            || armored
            || self.elite() && !kind.breaks_elite()
        {
            return;
        }
        self.windup = 0;
        self.windup_target = None;
        self.slash = 0;
        self.traversing = false;
        self.hang = 0;
        self.rest = self.rest.max(20);
        match kind {
            Strike::Pierce | Strike::SkyPierce => {}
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
                self.rest = self.rest.max(12);
            }
            k if k.aerial() => {
                self.hang = HANG;
                self.hang_y = self
                    .pos
                    .y
                    .max(origin.y)
                    .max(court::height(self.pos.xz()) + 0.48);
                self.vel = Vec3::ZERO;
                self.rest = self.rest.max(8);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
