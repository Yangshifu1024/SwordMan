//! Field encounters use map-local metres. Every occupied point keeps its own
//! home and countdown, even if the arena's storage is reordered.
use crate::{
    enemy::{Arena, Demon, Target},
    scene::Region,
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Guard,
    Wolf,
    Fox,
    Bandit,
    Archer,
    Raider,
    Armored,
    WolfKing,
    Chief,
    Iron,
    Beast,
    Wraith,
    Boss,
    Tusk,
    Charcoal,
    AxeChief,
    Hook,
    ReedBow,
    Claw,
    InkHound,
    Stele,
    InkSpirit,
    Warden,
    CliffBlade,
    CliffDart,
    CliffChief,
    SandRam,
    Blowgun,
    DuneChief,
    BronzeGuard,
    SunMirror,
    SealKeeper,
    SunLord,
    FrostWolf,
    Lumberjack,
    Needler,
    BoughAxe,
    Otter,
    IceThief,
    Netter,
    HookElder,
    MineBeast,
    Pickaxe,
    Riveter,
    ChainChief,
    Ibex,
    Pikeman,
    FlagGuard,
    BannerChief,
    IceGuard,
    Golem,
    BellCaster,
    BronzeGiant,
    Puppeteer,
    HookArmor,
    RedArmor,
    FrostFang,
    NetGuard,
    PackFang,
    Lieutenant,
    StoneGuard,
    MoonWolf,
    RockBoar,
    FloodDragon,
    InkApe,
    RedBlade,
    SandScorpion,
    SunLion,
    SnowBear,
    IceTurtle,
    IronGiant,
    SnowApe,
    FrostSword,
    CoalDeputy,
    ReefDeputy,
    CliffDeputy,
    DuneDeputy,
    SealDeputy,
    BoughDeputy,
    HookDeputy,
    ChainDeputy,
    BannerDeputy,
    BronzeDeputy,
    CragApe,
    CliffSaber,
    StoneSlinger,
    RopeDart,
    CloudEagle,
    WingLizard,
    RopeGuard,
    StarSand,
    TwinKites,
    AstralDrake,
    BladeDoll,
    CryptGuard,
    SwordBox,
    TabletSlave,
    SwordGhost,
    RedMask,
    Ruler,
    Lamplighter,
    Judge,
    Censor,
    GlassLion,
    CloudLance,
    Reflection,
    MirrorBearer,
    SunCrane,
    Arbiter,
}
pub(crate) mod formation;
pub(crate) mod sites;
pub(crate) mod species;
use Kind::*;

impl Kind {
    fn delay(self, roll: u32) -> u16 {
        self.rank().encounter().delay(roll)
    }

    fn life(self, level: u16) -> i32 {
        self.rank().life(level)
    }
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

/// Packs share an alert. Crossing groups does not relay it to the next pack.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) struct Home {
    region: Region,
    pub(crate) pos: Vec2,
    pack: usize,
    zone: u8,
    pub(crate) chase: bool,
    pub(crate) guarded: bool,
    leader: bool,
    pub active: bool,
    pub(crate) wait: u16,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub(crate) evading: u8,
}

impl Home {
    // The opt-in rendered stress test moves packs into the station courtyard.
    // Move the leash with each actor so the normal AI can pursue and attack.
    pub(crate) fn profile_at_station(&mut self, local: Vec2) {
        self.pos = local;
        self.zone = 7;
    }

    fn local(self, p: Vec3) -> Vec2 {
        (p - self.region.origin()).xz()
    }

    pub fn destination(self) -> Vec2 {
        self.region.origin().xz() + self.pos
    }

    pub(crate) fn surface_height(self, world_xz: Vec2) -> f32 {
        crate::terrain::height(self.region, world_xz - self.region.origin().xz())
    }

    pub(crate) fn perched(self) -> bool {
        self.region == Region::Canyon && crate::terrain::perch(self.region, self.pos)
    }

    fn in_bounds(self, local: Vec2) -> bool {
        if local.y < 18. || local.distance_squared(self.pos) > 18. * 18. {
            return false;
        }
        if self.leader {
            return local.distance_squared(self.pos) <= 14. * 14.
                && crate::terrain::same_bank(self.region, self.pos, local);
        }
        if matches!(self.region, Region::Reed | Region::Lake) {
            return crate::terrain::same_bank(self.region, self.pos, local);
        }
        if matches!(
            self.region,
            Region::Skyway | Region::Stars | Region::Empyrean
        ) && !crate::terrain::same_bank(self.region, self.pos, local)
        {
            return false;
        }
        if let Some(center) = self.region.boss_home() {
            // A pack pursuing a player down the pass must break off at
            // the threshold. The boss has its own leash inside the arena.
            return if self.pos == center {
                local.distance_squared(center) <= 14. * 14.
            } else {
                local.y < center.y - 26.
            };
        }
        if self.region != Region::Chama {
            return true;
        }
        match self.zone {
            0 | 1 => local.y < 87.,
            2..=5 => local.y < 144.,
            _ => (156. ..214.).contains(&local.y),
        }
    }

    pub fn accepts(self, pos: Vec3) -> bool {
        self.chase && self.in_bounds(self.local(pos))
    }

    pub fn clear(self, a: Vec3, b: Vec3) -> bool {
        self.region.clear_line(self.local(a), self.local(b))
    }

    fn spawn(self, pos: Vec2, kind: Kind, level: u16, delay: u8) -> Demon {
        let p = self.region.origin().xz() + pos;
        let mut m = Demon::new(p.x, p.y, kind.life(level), delay);
        m.face = (self.region.entry() - pos).normalize_or(Vec2::NEG_Y);
        if self.perched() {
            m.pos.y += crate::terrain::height(self.region, pos);
            m.previous = m.pos;
        }
        m.kind = kind;
        if kind.is_boss() {
            m.plan_boss();
        }
        m.level = level;
        m.armor = i32::from(level)
            + if matches!(kind, Armored | Stele | HookArmor | RedArmor | NetGuard) {
                18
            } else {
                0
            };
        m.home = Some(self);
        m
    }

    fn valid(self, point: Vec2, actors: &[Target<'_>], mobs: &[Demon]) -> bool {
        self.in_bounds(point)
            && self.region.spawnable(point)
            && (self.region != Region::Canyon
                || self.perched() == crate::terrain::perch(self.region, point))
            && actors
                .iter()
                .all(|a| self.local(a.pos).distance_squared(point) >= 16.)
            && mobs
                .iter()
                .all(|m| m.hp == 0 || self.local(m.pos).distance_squared(point) >= 1.5)
    }
}

pub struct Population {
    pub region: Region,
    pub full_ai: usize,
    pub visible: usize,
    alerts: Vec<bool>,
    tick: u64,
    seed: u32,
    vacant_idle: bool,
    target_scratch: Vec<(Vec2, Vec2, bool)>,
}

impl Population {
    pub(crate) fn with_alerts(region: Region, alerts: Vec<bool>) -> Self {
        Self {
            region,
            full_ai: 0,
            visible: 0,
            alerts,
            tick: 0,
            seed: 0x7942_351d,
            vacant_idle: false,
            target_scratch: Vec::new(),
        }
    }

    pub(crate) fn new(region: Region, groups: usize) -> Self {
        Self::with_alerts(region, vec![false; groups])
    }

    pub(crate) fn mark_active(&mut self) {
        self.vacant_idle = false;
    }
}

impl Arena {
    pub fn wild(region: Region) -> Self {
        formation::populate(region)
    }
}

pub const BOSS_HOME: Vec2 = Vec2::new(6., 222.);
pub const SUN_HOME: Vec2 = Vec2::new(0., 222.);
pub const PALACE_HOME: Vec2 = Vec2::new(0., 222.);
pub const BALANCE_HOME: Vec2 = Vec2::new(0., 222.);

pub(crate) const STATION: Vec2 = Vec2::new(5., 199.);
// 7 rows of 17 and 8 staggered rows of 16, less the player's cell.
// This bounds the initial layout, not the number visible or in pursuit.
pub(crate) const CAPACITY_LIMIT: usize = 7 * 17 + 8 * 16 - 1;

// Pressure diagnostic only. One refinement adds the midpoint of each edge
// between adjacent 1.56 m cells, including edges from the empty player cell.
// 7 wide rows, 8 narrow rows, and 14 gaps with 32 diagonals each. A second
// refinement would start capsules 0.39 m apart, less than their 0.64 m width.
pub(crate) const PRESSURE_LIMIT: usize = CAPACITY_LIMIT + 7 * 16 + 8 * 15 + 14 * 32;

fn station_midpoints() -> Vec<(i32, Vec2)> {
    // Doubled lattice coordinates. Generate just one half-plane: the
    // caller emits each opposite pair together, as in the original replay.
    let mut pairs = Vec::with_capacity((PRESSURE_LIMIT - CAPACITY_LIMIT) / 2);
    let mut add = |x: i32, row: i32| {
        let offset = vec2(x as f32, row as f32 * 3_f32.sqrt()) * (1.56 / 4.);
        pairs.push((x * x + 3 * row * row, offset));
    };
    for row in 0_i32..=7 {
        let edge = 16 - row % 2;
        for x in (-edge..edge).step_by(2) {
            if row != 0 || x >= 0 {
                add(2 * x + 2, 2 * row);
            }
        }
        if row < 7 {
            for x in (-31..=31).step_by(2) {
                add(x, 2 * row + 1);
            }
        }
    }
    pairs.sort_by_key(|&(radius, _)| radius);
    pairs
}

/// Only the capacity replay uses this arena. All loads share the same
/// prefix. Counts beyond CAPACITY_LIMIT use a different initial density.
pub(crate) fn capacity(count: usize) -> Arena {
    assert!(count <= PRESSURE_LIMIT, "not enough free station cells");
    let region = Region::Chama;
    let mut arena = Arena::default();
    let mut pairs = Vec::with_capacity(CAPACITY_LIMIT / 2);
    for row in 0_i32..=7 {
        for x in ((-16 + row % 2)..=16).step_by(2) {
            if row == 0 && x <= 0 {
                continue;
            }
            // Keep opposite pairs together. Integer squared distances avoid
            // breaking ties differently because of floating-point rounding.
            let offset = vec2(x as f32, row as f32 * 3_f32.sqrt()) * (1.56 / 2.);
            pairs.push((x * x + 3 * row * row, offset));
        }
    }
    pairs.sort_by_key(|&(radius, _)| radius);
    if count > CAPACITY_LIMIT {
        pairs.extend(station_midpoints());
    }
    let sites = pairs
        .into_iter()
        .flat_map(|(_, d)| [STATION + d, STATION - d]);
    for (i, pos) in sites.take(count).enumerate() {
        assert!(region.spawnable(pos) && region.clear_line(pos, STATION));
        // One pack. The closest bandits raise the ordinary shared alert
        // on the first simulation step. Never override the leash or AI.
        let home = Home {
            region,
            pos,
            pack: 0,
            zone: 7,
            chase: false,
            guarded: false,
            leader: false,
            active: false,
            wait: 0,
            evading: 0,
        };
        let mut mob = home.spawn(pos, Bandit, 13, (i % 6) as u8 * 6);
        mob.face = (STATION - pos).normalize();
        // No despawn/replacement waves in the timed fight. HP is finite:
        // all incoming damage, interruption and launch paths still apply.
        mob.max = 1_000_000;
        mob.hp = mob.max;
        arena.mobs.push(mob);
    }
    arena.wild = Some(Population::new(region, 1));
    arena
}

impl Region {
    pub(crate) const fn boss_home(self) -> Option<Vec2> {
        match self {
            Self::Gorge => Some(BOSS_HOME),
            Self::Sun => Some(SUN_HOME),
            Self::Palace => Some(PALACE_HOME),
            Self::Empyrean => Some(BALANCE_HOME),
            _ => None,
        }
    }
}

impl Arena {
    #[cfg(headless)]
    pub(crate) fn manage_mob(&mut self, id: u64, action: &str) -> Result<(), String> {
        let i = self
            .mobs
            .iter()
            .position(|mob| mob.id().number() == id && mob.hp > 0)
            .ok_or("目标已离场")?;
        let original = &self.mobs[i];
        let home = original.home.ok_or("仅支持野外目标")?;
        match action {
            "despawn" if original.manual_reward.is_some() => {
                self.mobs.remove(i);
            }
            "despawn" if !original.kind.is_leader() && !original.kind.is_boss() => {
                self.mobs[i].hp = 0
            }
            "refresh_mob" => {
                let mut replacement = home.spawn(home.pos, original.kind, original.level, 45);
                replacement.manual_reward = original.manual_reward;
                self.mobs[i] = replacement;
            }
            "spawn" | "extra_spawn" => {
                if self
                    .mobs
                    .iter()
                    .filter(|m| m.manual_reward.is_some())
                    .count()
                    >= 20
                {
                    return Err("该场景手工生成数量已达上限".into());
                }
                let mut extra = home.spawn(home.pos, original.kind, original.level, 45);
                extra.manual_reward = Some(action == "extra_spawn");
                self.mobs.push(extra);
            }
            _ => return Err("常规首领不可直接清理".into()),
        }
        Ok(())
    }
    pub fn reset_boss(&mut self) -> bool {
        let Some(boss) = self.mobs.iter_mut().find(|m| m.kind.is_boss() && m.hp == 0) else {
            return false;
        };
        let Some(home) = boss.home else { return false };
        *boss = home.spawn(home.pos, boss.kind, boss.level, 45);
        true
    }

    pub fn vacant_tick(&mut self) {
        #[cfg(headless)]
        self.mobs.retain(|m| m.manual_reward.is_none() || m.hp > 0);
        if let Some(pop) = &mut self.wild {
            if pop.vacant_idle {
                return;
            }
            for m in &mut self.mobs {
                if m.hp == 0 {
                    continue;
                }
                if m.kind.is_leader() {
                    if m.home.is_some_and(|h| h.chase) {
                        m.disengage();
                    }
                } else if m.hp < m.max
                    || m.home.is_some_and(|h| {
                        h.chase
                            || h.evading > 0
                            || h.destination().distance_squared(m.pos.xz()) > 0.04
                    })
                {
                    m.snap_home();
                }
            }
            pop.respawn(&mut self.mobs, &[]);
            pop.vacant_idle = !self
                .mobs
                .iter()
                .any(|m| m.hp == 0 && !m.kind.is_boss() && m.home.is_some());
        }
    }
}

impl Population {
    fn random(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed
    }

    fn respawn(&mut self, mobs: &mut [Demon], targets: &[Target<'_>]) {
        for i in 0..mobs.len() {
            let m = &mobs[i];
            #[cfg(headless)]
            if m.manual_reward.is_some() {
                continue;
            }
            if m.hp > 0 || m.kind.is_boss() {
                continue;
            }
            let Some(mut home) = m.home else { continue };
            if home.wait == 0 {
                home.wait = m.kind.delay(self.random());
                home.chase = false;
            }
            home.wait -= 1;
            if home.wait == 0 {
                if home.valid(home.pos, targets, mobs) {
                    mobs[i] = home.spawn(home.pos, m.kind, m.level, 18);
                    continue;
                }
                home.wait = 60;
            }
            mobs[i].home = Some(home);
        }
    }

    pub fn prepare(&mut self, mobs: &mut [Demon], targets: &[Target<'_>]) {
        self.vacant_idle = false;
        self.respawn(mobs, targets);
        self.tick += 1;
        self.alerts.fill(false);
        self.visible = 0;
        self.full_ai = 0;
        let origin = self.region.origin();
        let origin_xz = origin.xz();
        self.target_scratch.clear();
        self.target_scratch.reserve(targets.len());
        let mut any_alive = false;
        for a in targets {
            let alive = a.combat.life > 0;
            any_alive |= alive;
            self.target_scratch
                .push((a.pos.xz(), (a.pos - origin).xz(), alive));
        }
        // Broadcast within a pack only. No transitive alert through neighbours.
        if any_alive {
            for m in &*mobs {
                let Some(home) = m.home else { continue };
                if m.hp == 0 || self.alerts[home.pack] {
                    continue;
                }
                debug_assert_eq!(home.region, self.region);
                let radius = match m.kind {
                    Archer | InkSpirit | Blowgun => 8.,
                    ReedBow | CliffDart | SunMirror | Needler | Netter | Riveter | FlagGuard
                    | BellCaster => 9.,
                    _ => 5.8,
                };
                let radius_sq = radius * radius;
                let m_xz = m.pos.xz();
                self.alerts[home.pack] =
                    self.target_scratch.iter().any(|&(t_xz, local_xz, alive)| {
                        alive
                            && home.in_bounds(local_xz)
                            && (home.chase
                                || m.flash > 0
                                || m_xz.distance_squared(t_xz) < radius_sq)
                    });
            }
        }
        for m in mobs {
            let Some(home) = &mut m.home else { continue };
            if m.hp == 0 {
                home.active = m.fallen > 0;
                continue;
            }
            debug_assert_eq!(home.region, self.region);
            let pursuing = home.chase;
            let m_xz = m.pos.xz();
            home.chase =
                home.evading == 0 && self.alerts[home.pack] && home.in_bounds(m_xz - origin_xz);
            let should_evade = if home.leader {
                if pursuing && !home.chase {
                    m.disengage();
                }
                false
            } else {
                !home.chase && home.evading == 0 && m.hp < m.max
            };
            if should_evade {
                m.begin_evade();
            }
            let home = m.home.as_mut().unwrap();
            let mut distance_sq = f32::INFINITY;
            let mut visible = false;
            for &(t_xz, _, _) in &self.target_scratch {
                let delta = t_xz - m_xz;
                distance_sq = distance_sq.min(delta.length_squared());
                visible |= delta.abs().cmple(vec2(10., 8.2)).all();
            }
            self.visible += usize::from(visible);
            // Pursuits, landings and returns complete at 60 Hz. Idle packs in
            // the middle distance tick at 5 Hz. Distant homes only respawn.
            let full = distance_sq <= 15. * 15.
                || home.chase
                || home.evading > 0
                || !m.grounded
                || m.hang > 0
                || m.windup > 0
                || (origin_xz + home.pos).distance_squared(m_xz) > 0.01;
            home.active = full
                || distance_sq < 36. * 36. && (self.tick + home.pack as u64).is_multiple_of(12);
            self.full_ai += usize::from(full);
        }
    }
}

impl Demon {
    pub(crate) fn protected_pack(&self) -> bool {
        self.elite() || self.home.is_some_and(|h| h.guarded)
    }

    // A first hit can alert an idle camp, but never from outside its leash.
    pub(crate) fn in_archery_bounds(&self, pos: Vec3) -> bool {
        self.home
            .is_none_or(|h| h.evading == 0 && h.in_bounds(h.local(pos)))
    }
    pub(crate) fn can_target(&self, pos: Vec3) -> bool {
        self.home.is_none_or(|h| h.accepts(pos))
    }

    // High sentries aim at the ground under the target. A jumping player
    // crosses the same evasion threshold on the deck, slope and valley floor.
    pub(crate) fn attack_height(&self, pos: Vec3) -> f32 {
        if self.kind == CliffDart
            && let Some(h) = self.home
            && h.perched()
        {
            return pos.y - crate::terrain::height(h.region, h.local(pos));
        }
        pos.y - self.pos.y
    }

    pub(crate) fn clear_shot(
        &self,
        pos: Vec3,
        slide: Option<&avian3d::prelude::MoveAndSlide>,
    ) -> bool {
        if self.kind == CliffDart && self.home.is_some_and(Home::perched) {
            return self.home.is_some_and(|h| h.clear(self.pos, pos));
        }
        if let Some(s) = slide {
            let from = self.pos + Vec3::Y * (1.20 * self.scale());
            let Ok((dir, len)) = Dir3::new_and_length(pos + Vec3::Y * 1.22 - from) else {
                return true;
            };
            return s
                .spatial_query
                .cast_ray(from, dir, len, true, &default())
                .is_none();
        }
        !self.attack().projectile || self.home.is_some_and(|h| h.clear(self.pos, pos))
    }

    pub(crate) fn begin_evade(&mut self) {
        let Some(home) = &mut self.home else { return };
        home.chase = false;
        home.evading = 120;
        self.windup = 0;
        self.windup_target = None;
        self.slash = 0;
        self.stagger = 0;
        self.slow = 0;
        self.weaken = 0;
        self.hang = 0;
        self.clear_pull_and_threat();
    }

    pub(crate) fn snap_home(&mut self) {
        let Some(mut home) = self.home else { return };
        home.chase = false;
        home.evading = 0;
        let dest = home.destination();
        let y = if home.perched() {
            0.003 + crate::terrain::height(home.region, home.pos)
        } else {
            0.003 + home.surface_height(dest).max(0.)
        };
        self.pos = vec3(dest.x, y, dest.y);
        self.previous = self.pos;
        self.home = Some(home);
        self.hp = self.max;
        self.windup = 0;
        self.windup_target = None;
        self.slash = 0;
        self.flash = 0;
        self.number_time = 0;
        self.stagger = 0;
        self.slow = 0;
        self.weaken = 0;
        self.hang = 0;
        self.vel = Vec3::ZERO;
        self.grounded = true;
        self.return_ticks = 0;
        self.clear_pull_and_threat();
        if self.kind.is_boss() {
            self.sequence = default();
            self.plan_boss();
        }
    }

    pub(crate) fn return_home(&mut self) {
        let Some(mut home) = self.home else { return };
        let delta = home.destination() - self.pos.xz();
        if home.evading > 0 {
            home.evading -= 1;
            self.hp = (self.hp + (self.max / 35).max(1)).min(self.max);
            self.home = Some(home);
            if delta.length_squared() <= 0.04 || home.evading == 0 {
                self.snap_home();
                return;
            }
        } else if delta.length_squared() <= 0.01 {
            self.return_ticks = 0;
            return;
        } else {
            self.return_ticks = self.return_ticks.saturating_add(1);
            let stalled =
                self.return_ticks > 6 && (self.pos - self.previous).xz().length_squared() < 0.0004;
            if stalled || self.return_ticks >= 180 {
                self.snap_home();
                return;
            }
        }
        self.face = delta.normalize();
        let speed = if home.evading > 0 { 5.2 } else { 3. };
        let vel = (delta * 5.).clamp_length_max(speed);
        self.vel.x = vel.x;
        self.vel.z = vel.y;
    }

    pub(crate) fn strike_damage(&self) -> i32 {
        match self.kind {
            Guard if self.elite() => 15,
            Guard => 10,
            _ if self.kind.is_boss() => 40 + 3 * i32::from(self.level),
            _ if self.kind.is_leader() => 22 + 2 * i32::from(self.level),
            _ if self.elite() => 12 + 2 * i32::from(self.level),
            _ => 5 + i32::from(self.level),
        }
    }
}

#[cfg(test)]
mod baseline;
#[cfg(test)]
mod site_checks;
#[cfg(test)]
mod survey;

#[cfg(test)]
mod tests;
