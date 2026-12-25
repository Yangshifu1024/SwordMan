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
    pub flashes: Vec<(crate::archery::Flight, u8)>,
    pub pictures: Vec<crate::archery::Flight>,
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
                    ..Demon::new(spawn.pos.x, spawn.pos.y, spawn.hp, spawn.delay)
                })
                .collect(),
            ..default()
        }
    }
    pub fn remaining(&self) -> usize {
        self.mobs.iter().filter(|m| m.hp > 0).count()
    }

    pub fn advance(&mut self, targets: &mut [Target<'_>], slide: &MoveAndSlide, dt: Duration) {
        if let Some(pop) = &mut self.wild {
            pop.prepare(&mut self.mobs, targets);
        }
        // prepare() may have replaced a life. Inactive living actors still
        // repel their neighbours, even though their own update is skipped.
        self.neighbors.rebuild(&self.mobs);
        for (i, m) in self.mobs.iter_mut().enumerate() {
            if m.home.is_some_and(|h| !h.active) {
                m.previous = m.pos;
                continue;
            }
            m.advance_with(targets, || self.neighbors.force(i));
            if m.hp == 0 {
                continue;
            }
            // Pull is an additive displacement constrained by the same world
            // sweep as ordinary movement, including during an aerial hold.
            let pull = m.pull.clamp_length_max(0.14);
            m.pull -= pull;
            let vel = m.vel + vec3(pull.x, 0., pull.y) * 60.;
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
            self.neighbors.moved(i, m.pos);
            m.grounded = landed;
            if landed {
                m.vel.y = 0.;
                m.traversing = false;
                m.stride += (m.pos - m.previous).xz().length() * STRIDE_RATE;
            }
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Demon {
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
    windup_target: Option<CharacterId>,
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
}

impl Demon {
    pub fn new(x: f32, z: f32, hp: i32, delay: u8) -> Self {
        let pos = vec3(x, 0.003, z);
        Self {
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
    #[cfg(test)]
    fn advance(&mut self, targets: &mut [Target<'_>], separation: Vec2) {
        self.advance_with(targets, || separation);
    }

    // Only a grounded pursuit consumes separation. Deferring it here keeps
    // windups, hits, hangs and leashing on their original control paths.
    fn advance_with(&mut self, targets: &mut [Target<'_>], separation: impl FnOnce() -> Vec2) {
        self.previous = self.pos;
        self.flash = self.flash.saturating_sub(1);
        self.weaken = self.weaken.saturating_sub(1);
        if self.grounded {
            self.slow = self.slow.saturating_sub(1);
        }
        self.number_time = self.number_time.saturating_sub(1);
        self.slash = self.slash.saturating_sub(1);
        if self.hp == 0 {
            self.fallen = self.fallen.saturating_sub(1);
            return;
        }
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
                self.advance_windup(targets);
            } else if self.rest > 0 {
                self.rest -= 1;
            } else {
                self.pursue(targets, separation);
            }
        } else if self.traversing {
            self.pursue(targets, separation);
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

    fn pursue(&mut self, targets: &[Target<'_>], separation: impl FnOnce() -> Vec2) {
        let distance_sq = |pos: Vec3| self.pos.xz().distance_squared(pos.xz());
        let Some(target) = targets
            .iter()
            .filter(|t| t.combat.life > 0 && self.can_target(t.pos))
            .min_by(|a, b| {
                distance_sq(a.pos)
                    .total_cmp(&distance_sq(b.pos))
                    .then(a.id.cmp(&b.id))
            })
        else {
            if self.grounded {
                self.return_home();
            }
            return;
        };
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
                && self.clear_shot(target.pos)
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
            if self.home.is_none() && court::height(ahead) > self.pos.y + 0.3 {
                self.traversing = true;
                self.vel.y = 12.6;
            }
            let speed = if self.elite() { 2.08 } else { 2.38 };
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

    fn advance_windup(&mut self, targets: &mut [Target<'_>]) {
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
            if height > -1.1 && height < 0.90 * self.scale() && inside && self.clear_shot(t.pos) {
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

    pub fn control(&mut self, c: Control) {
        if self.hp == 0 || self.elite() {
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
            || path
            || armored
            || self.elite() && matches!(kind, Strike::Light | Strike::Return | Strike::Dash)
        {
            return;
        }
        self.windup = 0;
        self.windup_target = None;
        self.slash = 0;
        self.traversing = false;
        self.hang = 0;
        self.rest = 20;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn target(id: u64, x: f32, combat: &mut Combat) -> Target<'_> {
        Target {
            id: CharacterId(id),
            pos: Vec3::X * x,
            combat,
        }
    }

    #[test]
    fn reflected_lanes_hit_the_second_ray_and_keep_the_perpendicular_gap_open() {
        for kind in [Kind::MirrorBearer, Kind::TwinKites] {
            for hit in [false, true] {
                let mut m = Demon::new(0., 0., 100, 0);
                m.kind = kind;
                let mut c = Combat::default();
                let life = c.life;
                m.advance(&mut [target(1, 3., &mut c)], Vec2::ZERO);
                let dirs: Vec<_> = m.lane_directions().collect();
                assert_eq!(dirs.len(), 2);
                let goal = if hit { dirs[1] } else { Vec2::Y } * 3.8;
                assert!(!in_line(goal, dirs[0] * m.reach(), m.line_width().unwrap()));
                for _ in 0..m.charge() {
                    let mut t = target(1, goal.x, &mut c);
                    t.pos.z = goal.y;
                    m.advance(&mut [t], Vec2::ZERO);
                    assert_eq!(m.lane_directions().collect::<Vec<_>>(), dirs);
                }
                assert_eq!(c.life < life, hit, "{kind:?}");
            }
        }
    }
    #[test]
    fn northerners_commit_the_bell_flag_and_shield_before_impact() {
        let mut m = Demon::new(0., 0., 100, 0);
        m.kind = Kind::BellCaster;
        m.strike_point = Vec2::X * 4.;
        assert_eq!(m.drop_zone(), Some((Vec2::X * 4., 1.35)));
        for kind in [Kind::BannerChief, Kind::IceGuard] {
            for immune in [true, false] {
                let mut m = Demon::new(0., 0., 100, 0);
                m.kind = kind;
                let mut c = Combat::default();
                if immune {
                    c.invulnerable = 120;
                }
                let life = c.life;
                m.advance(&mut [target(1, 1.8, &mut c)], Vec2::ZERO);
                assert_eq!(m.windup, m.charge());
                for _ in 0..m.charge() {
                    m.advance(&mut [target(1, 1.8, &mut c)], Vec2::ZERO);
                }
                assert_eq!(c.life == life, immune);
                assert_eq!(c.shove.x > 0., kind == Kind::IceGuard && !immune);
                assert_eq!(m.vel.x > 0., kind == Kind::BannerChief);
            }
        }
    }

    #[test]
    fn sentries_hold_the_deck_and_hit_the_floor_but_miss_a_jump() {
        use crate::{scene::Region, terrain};
        let r = Region::Canyon;
        let mut arena = Arena::wild(r);
        let mut tested = 0;
        let mut sentries = 0;
        for m in &mut arena.mobs {
            if !m.home.is_some_and(Home::perched) {
                continue;
            }
            sentries += 1;
            assert_eq!(m.kind, Kind::CliffDart);
            let from = (m.pos - r.origin()).xz();
            let deck = terrain::height(r, from);
            assert!(deck > 1. && (m.pos.y - deck).abs() < 0.01);
            assert_eq!(m.pos, m.previous);
            let floor = (0..64)
                .map(|i| from + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 64.) * 8.2)
                .find(|&p| r.walkable(p) && terrain::height(r, p) < 0.05 && r.clear_line(from, p));
            let Some(p) = floor else { continue };
            tested += 1;
            let mut c = Combat::default();
            let mob = std::slice::from_mut(m);
            let pop = arena.wild.as_mut().unwrap();
            let mut actor = target(1, 0., &mut c);
            actor.pos = r.origin() + vec3(p.x, 0.003, p.y);
            let actors = std::slice::from_mut(&mut actor);
            pop.prepare(mob, actors);
            let m = &mut mob[0];
            assert!(m.can_target(actors[0].pos));
            m.rest = 0;
            let ground = actors[0].pos;
            actors[0].pos = m.pos + (ground - m.pos) * 1.4;
            m.advance(actors, Vec2::X);
            assert_eq!(m.vel.xz(), Vec2::ZERO);
            assert_eq!(m.windup, 0);
            for jump in [true, false] {
                actors[0].pos = ground;
                m.advance(actors, Vec2::ZERO);
                assert_eq!(m.windup, m.charge());
                if jump {
                    actors[0].pos.y += 1.26;
                }
                let before = actors[0].combat.life;
                for _ in 0..m.charge() {
                    m.advance(actors, Vec2::ZERO);
                }
                assert_eq!(before == actors[0].combat.life, jump);
                m.rest = 0;
            }
        }
        assert_eq!(sentries, 16, "two complete high camps");
        assert_eq!(
            tested, sentries,
            "every sentry needs a clear low-road target"
        );
    }

    #[test]
    fn chase_uses_distance_then_character_id_until_windup_locks_the_victim() {
        let mut guard = Demon::new(0., 0., 96, 0);
        let (mut a, mut b) = (Combat::default(), Combat::default());
        let mut targets = [target(2, -3., &mut b), target(1, 3., &mut a)];
        guard.advance(&mut targets, Vec2::ZERO);
        assert_eq!(guard.face, Vec2::X);
        targets.swap(0, 1);
        guard.advance(&mut targets, Vec2::ZERO);
        assert_eq!(guard.face, Vec2::X);

        targets[1].pos = Vec3::NEG_X;
        guard.advance(&mut targets, Vec2::ZERO);
        assert_eq!(guard.face, Vec2::NEG_X);
        assert_eq!(guard.windup, guard.charge());
        targets.swap(0, 1);
        targets[1].pos = Vec3::NEG_X * 0.5;
        for _ in 0..guard.charge() {
            guard.advance(&mut targets, Vec2::ZERO);
        }
        assert_eq!((a.life, b.life), (100, 90));
    }

    #[test]
    fn losing_a_target_does_not_transfer_the_telegraphed_attack() {
        let mut guard = Demon::new(0., 0., 96, 0);
        let (mut a, mut b) = (Combat::default(), Combat::default());
        let mut targets = [target(1, 1., &mut a), target(2, 1.2, &mut b)];
        guard.advance(&mut targets, Vec2::ZERO);
        for _ in 0..guard.charge() {
            guard.advance(&mut targets[1..], Vec2::ZERO);
        }
        assert_eq!(guard.slash, 10);
        assert_eq!(targets[1].combat.life, 100);
        for _ in 0..=guard.rest {
            guard.advance(&mut targets[1..], Vec2::ZERO);
        }
        assert_eq!(guard.windup_target, Some(CharacterId(2)));
    }

    #[test]
    fn two_guards_finishing_on_the_same_tick_do_not_retarget_after_a_kill() {
        let mut guards = [Demon::new(0., 0., 96, 0), Demon::new(0., 0., 96, 0)];
        let (mut a, mut b) = (Combat::default(), Combat::default());
        a.life = 10;
        let mut targets = [target(1, 1., &mut a), target(2, 1.2, &mut b)];
        for _ in 0..=guards[0].charge() {
            for guard in &mut guards {
                guard.advance(&mut targets, Vec2::ZERO);
            }
        }
        assert_eq!((targets[0].combat.life, targets[1].combat.life), (0, 100));
        let mut fresh = Demon::new(0., 0., 96, 0);
        fresh.advance(&mut targets, Vec2::ZERO);
        assert_eq!(fresh.windup_target, Some(CharacterId(2)));
    }
}
