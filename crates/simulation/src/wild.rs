//! Field encounters use map-local metres. Every occupied point keeps its own
//! home and countdown, even if the arena's storage is reordered.
use crate::{
    enemy::{Arena, Demon, Target},
    scene::Region,
};
use bevy::prelude::*;
#[cfg(test)]
use std::f32::consts::TAU;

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

    #[cfg(test)]
    fn choose(self, actors: &[Target<'_>], mobs: &[Demon], phase: f32) -> Option<Vec2> {
        // A blocked point stays pending. Never replace another life or warp a
        // player just to satisfy the nominal population count.
        (0..25)
            .map(|i| {
                let radius = 1.45 * ((i + 7) / 8) as f32;
                self.pos + Vec2::from_angle(phase + i as f32 * TAU / 8.) * radius
            })
            .find(|&candidate| self.valid(candidate, actors, mobs))
    }
}

pub struct Population {
    pub region: Region,
    pub full_ai: usize,
    pub visible: usize,
    alerts: Vec<bool>,
    tick: u64,
    seed: u32,
}

impl Arena {
    pub fn wild(region: Region) -> Self {
        formation::populate(region)
    }

    #[cfg(test)]
    fn legacy(region: Region) -> Self {
        let mut arena = Arena::default();
        let mut alerts = Vec::new();
        let mut pack = |zone: u8, x: f32, z: f32, level: u16, count: usize, kinds: &[Kind]| {
            let group = alerts.len();
            alerts.push(false);
            for i in 0..count {
                let dir = Vec2::from_angle(i as f32 * TAU / count as f32);
                let radius = if count == 1 {
                    0.
                } else {
                    1.3 + count as f32 * 0.3
                };
                let mut home = Home {
                    region,
                    pos: vec2(x, z) + dir * radius,
                    pack: group,
                    zone,
                    chase: false,
                    guarded: false,
                    leader: false,
                    active: false,
                    wait: 0,
                };
                home.pos = home
                    .choose(&[], &arena.mobs, 0.)
                    .expect("invalid field spawn point");
                arena
                    .mobs
                    .push(home.spawn(home.pos, kinds[i % kinds.len()], level, i as u8 * 6));
            }
        };
        if region == Region::Chama {
            // 10 slope, 12 tea, 12 shed, 14 pines, 10 bridge, 12 reeds,
            // 12 outside the station, 8 inside. Elites have separate homes.
            pack(0, -20., 50., 1, 2, &[Wolf]);
            pack(0, -32., 41., 2, 3, &[Wolf]);
            pack(0, -9., 62., 3, 5, &[Wolf]);
            pack(1, -56., 59., 3, 3, &[Wolf]);
            pack(1, -68., 72., 4, 5, &[Fox, Wolf]);
            pack(1, -52., 81., 5, 4, &[Wolf, Fox]);
            pack(2, 15., 90., 5, 2, &[Bandit]);
            pack(2, 2., 77., 6, 5, &[Bandit]);
            pack(2, 7., 104., 7, 5, &[Bandit]);
            pack(3, 39., 73., 6, 4, &[Wolf, Bandit]);
            pack(3, 47., 88., 7, 5, &[Wolf, Bandit]);
            pack(3, 38., 104., 9, 5, &[Wolf, Bandit]);
            pack(4, -25., 135., 9, 3, &[Bandit, Bandit, Archer]);
            pack(4, -17., 120., 8, 4, &[Archer, Bandit]);
            pack(4, -35., 127., 10, 3, &[Bandit, Archer]);
            pack(5, 65., 128., 10, 2, &[Archer, Raider]);
            pack(5, 53., 118., 9, 5, &[Raider, Archer]);
            pack(5, 77., 134., 12, 5, &[Raider, Raider, Archer]);
            pack(6, -8., 174., 11, 6, &[Armored, Bandit, Bandit]);
            pack(6, 27., 178., 14, 6, &[Bandit, Armored, Bandit]);
            pack(7, 5., 194., 13, 4, &[Bandit, Archer]);
            pack(7, 5., 203., 15, 4, &[Armored, Archer, Bandit]);
            pack(1, -78., 61., 5, 1, &[WolfKing]);
            pack(3, 59., 89., 10, 1, &[Chief]);
            pack(7, 5., 208., 15, 1, &[Iron]);
        } else {
            let camps = crate::terrain::camps(region).expect("missing field camps");
            for (zone, camp) in camps.iter().enumerate() {
                pack(
                    zone as u8,
                    camp.center.x,
                    camp.center.y,
                    camp.level,
                    camp.count,
                    camp.kinds,
                );
            }
        }
        arena.wild = Some(Population {
            region,
            alerts,
            full_ai: 0,
            visible: 0,
            tick: 0,
            seed: 0x7942_351d,
        });
        arena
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
        };
        let mut mob = home.spawn(pos, Bandit, 13, (i % 6) as u8 * 6);
        mob.face = (STATION - pos).normalize();
        // No despawn/replacement waves in the timed fight. HP is finite:
        // all incoming damage, interruption and launch paths still apply.
        mob.max = 1_000_000;
        mob.hp = mob.max;
        arena.mobs.push(mob);
    }
    arena.wild = Some(Population {
        region,
        full_ai: 0,
        visible: 0,
        alerts: vec![false],
        tick: 0,
        seed: 0x7942_351d,
    });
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
    pub fn reset_boss(&mut self) -> bool {
        let Some(boss) = self.mobs.iter_mut().find(|m| m.kind.is_boss() && m.hp == 0) else {
            return false;
        };
        let Some(home) = boss.home else { return false };
        *boss = home.spawn(home.pos, boss.kind, boss.level, 45);
        true
    }

    pub fn vacant_tick(&mut self) {
        if let Some(pop) = &mut self.wild {
            if let Some(m) = self
                .mobs
                .iter_mut()
                .find(|m| m.kind.is_leader() && m.hp > 0 && m.home.is_some_and(|h| h.chase))
            {
                m.disengage();
            }
            pop.respawn(&mut self.mobs, &[]);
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
        self.respawn(mobs, targets);
        self.tick += 1;
        self.alerts.fill(false);
        self.visible = 0;
        self.full_ai = 0;
        // Broadcast within a pack only. No transitive alert through neighbours.
        for m in &*mobs {
            let Some(home) = m.home else { continue };
            if m.hp == 0 || self.alerts[home.pack] {
                continue;
            }
            let radius = match m.kind {
                Archer | InkSpirit | Blowgun => 8.,
                ReedBow | CliffDart | SunMirror | Needler | Netter | Riveter | FlagGuard
                | BellCaster => 9.,
                _ => 5.8,
            };
            self.alerts[home.pack] = targets.iter().any(|a| {
                a.combat.life > 0
                    && home.in_bounds(home.local(a.pos))
                    && (home.chase
                        || m.flash > 0
                        || m.pos.xz().distance_squared(a.pos.xz()) < radius * radius)
            });
        }
        for m in mobs {
            let Some(home) = &mut m.home else { continue };
            if m.hp == 0 {
                home.active = m.fallen > 0;
                continue;
            }
            let pursuing = home.chase;
            home.chase = self.alerts[home.pack] && home.in_bounds(home.local(m.pos));
            if home.leader && pursuing && !home.chase {
                m.disengage();
            }
            let home = m.home.as_mut().unwrap();
            let mut distance_sq = f32::INFINITY;
            let mut visible = false;
            for target in targets {
                let delta = (target.pos - m.pos).xz();
                distance_sq = distance_sq.min(delta.length_squared());
                visible |= delta.abs().cmple(vec2(10., 8.2)).all();
            }
            self.visible += usize::from(visible);
            // Pursuits, landings and returns complete at 60 Hz. Idle packs in
            // the middle distance tick at 5 Hz. Distant homes only respawn.
            let full = distance_sq <= 15. * 15.
                || home.chase
                || !m.grounded
                || m.hang > 0
                || m.windup > 0
                || home.destination().distance_squared(m.pos.xz()) > 0.01;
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
        self.home.is_none_or(|h| h.in_bounds(h.local(pos)))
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

    pub(crate) fn clear_shot(&self, pos: Vec3) -> bool {
        !self.attack().projectile || self.home.is_some_and(|h| h.clear(self.pos, pos))
    }

    pub(crate) fn return_home(&mut self) {
        let Some(home) = self.home else { return };
        let delta = home.destination() - self.pos.xz();
        if delta.length_squared() <= 0.01 {
            return;
        }
        self.face = delta.normalize();
        let vel = (delta * 5.).clamp_length_max(3.);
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
mod tests {
    use super::*;
    use crate::{character::CharacterId, combat::Combat};
    use std::collections::HashSet;

    fn target(combat: &mut Combat, pos: Vec3) -> Target<'_> {
        Target {
            id: CharacterId(1),
            pos,
            combat,
        }
    }

    #[test]
    fn capacity_uses_live_unique_unobstructed_bandits_including_beyond_melee_range() {
        let origin = Region::Chama.origin();
        let player = origin + vec3(STATION.x, 0., STATION.y);
        let mut combat = Combat::default();
        let mut full = capacity(CAPACITY_LIMIT);
        for count in [0, 1, 8, 93, CAPACITY_LIMIT] {
            let mut arena = capacity(count);
            assert_eq!(arena.mobs.len(), count);
            let population = arena.wild.as_mut().unwrap();
            population.prepare(&mut arena.mobs, &[target(&mut combat, player)]);
            assert_eq!(population.full_ai, count);
            let mut ids = HashSet::new();
            for (index, mob) in arena.mobs.iter().enumerate() {
                assert_eq!(mob.pos, full.mobs[index].pos);
                assert!(ids.insert(mob.id()));
                assert_eq!(
                    (mob.kind, mob.level, mob.defense(), mob.strike_damage()),
                    (Bandit, 13, 13, 18)
                );
                assert_eq!((mob.hp, mob.max), (1_000_000, 1_000_000));
                assert!(mob.home.unwrap().active && mob.can_target(player));
                assert!(mob.pos.xz().distance(player.xz()) >= 1.559);
                for other in &arena.mobs[..index] {
                    assert!(mob.pos.xz().distance(other.pos.xz()) >= 1.559);
                }
            }
        }
        let distant = full.mobs.last().unwrap();
        assert!(distant.pos.xz().distance(player.xz()) > distant.reach());
        full.wild
            .as_mut()
            .unwrap()
            .prepare(&mut full.mobs, &[target(&mut combat, player)]);
        assert!(full.mobs.last().unwrap().can_target(player));
        assert!(!full.mobs.last().unwrap().can_target(player + Vec3::Z * 32.));
    }

    #[test]
    fn pressure_preserves_the_original_prefix_then_adds_ordered_opposite_pairs() {
        let full = capacity(PRESSURE_LIMIT);
        assert_eq!(full.mobs.len(), 926);
        for count in [
            CAPACITY_LIMIT,
            CAPACITY_LIMIT + 1,
            CAPACITY_LIMIT + 2,
            384,
            512,
            768,
            PRESSURE_LIMIT - 1,
        ] {
            let partial = capacity(count);
            assert_eq!(partial.mobs.len(), count);
            for (a, b) in partial.mobs.iter().zip(&full.mobs) {
                assert_eq!((a.pos, a.face), (b.pos, b.face));
            }
        }
        let center = Region::Chama.origin().xz() + STATION;
        let mut previous = 0;
        let (pairs, rest) = full.mobs[CAPACITY_LIMIT..].as_chunks::<2>();
        assert!(rest.is_empty());
        for [a, b] in pairs {
            let d = a.pos.xz() - center;
            let opposite = b.pos.xz() - center;
            assert!((d + opposite).length() < 0.0001);
            let x = (d.x / 0.39).round() as i32;
            let row = (d.y / (0.39 * 3_f32.sqrt())).round() as i32;
            let radius = x * x + 3 * row * row;
            assert!(radius >= previous);
            previous = radius;
        }
    }

    #[test]
    fn pressure_only_uses_clear_unique_midpoints_and_the_normal_shared_alert() {
        let region = Region::Chama;
        let player = region.origin() + vec3(STATION.x, 0., STATION.y);
        let mut arena = capacity(PRESSURE_LIMIT);
        let mut combat = Combat::default();
        let pop = arena.wild.as_mut().unwrap();
        pop.prepare(&mut arena.mobs, &[target(&mut combat, player)]);
        assert_eq!(pop.full_ai, PRESSURE_LIMIT);
        let mut ids = HashSet::new();
        for (i, m) in arena.mobs.iter().enumerate() {
            let pos = m.pos.xz();
            let local = pos - region.origin().xz();
            assert!(region.spawnable(local) && region.clear_line(local, STATION));
            assert!(ids.insert(m.id()) && m.can_target(player));
            assert_eq!((m.kind, m.level, m.hp), (Bandit, 13, 1_000_000));
            assert!(pos.distance(player.xz()) >= 0.7799);
            assert!(
                arena.mobs[..i]
                    .iter()
                    .all(|other| pos.distance(other.pos.xz()) >= 0.7799)
            );
            if i >= CAPACITY_LIMIT {
                // Two original neighbours at half spacing, no extrapolation.
                let ends = arena.mobs[..CAPACITY_LIMIT]
                    .iter()
                    .map(|a| a.pos.xz())
                    .chain([player.xz()])
                    .filter(|&p| pos.distance(p) < 0.7801)
                    .count();
                assert_eq!(ends, 2);
            }
        }
    }

    #[test]
    #[should_panic(expected = "not enough free station cells")]
    fn capacity_never_stacks_overflow_or_substitutes_a_lower_count() {
        capacity(PRESSURE_LIMIT + 1);
    }

    #[test]
    fn legacy_chama_had_ninety_ordinary_and_three_elite_homes() {
        let arena = Arena::legacy(Region::Chama);
        let mut counts = [0; 8];
        let mut elites = Vec::new();
        for m in &arena.mobs {
            let home = m.home.unwrap();
            assert!(home.in_bounds(home.pos));
            assert!(home.region.walkable(home.pos));
            assert!(home.pos.y >= 18. && !(144. ..=156.).contains(&home.pos.y));
            assert!(home.pos.y < 214.);
            if m.elite() {
                elites.push((m.kind, m.level));
            } else {
                counts[usize::from(home.zone)] += 1;
            }
        }
        assert_eq!(counts, [10, 12, 12, 14, 10, 12, 12, 8]);
        assert_eq!(elites, [(WolfKing, 5), (Chief, 10), (Iron, 15)]);
        assert_eq!(
            arena
                .mobs
                .iter()
                .map(Demon::id)
                .collect::<HashSet<_>>()
                .len(),
            93
        );
    }

    #[test]
    fn each_outdoor_route_has_walkable_encounters_within_its_level_band() {
        for (region, low, high) in [
            (Region::Pine, 12, 30),
            (Region::Reed, 15, 35),
            (Region::Gorge, 30, 50),
            (Region::Sun, 80, 100),
            (Region::Dunes, 65, 85),
            (Region::Canyon, 51, 70),
        ] {
            let arena = Arena::wild(region);
            assert_eq!(
                arena.mobs.iter().map(|m| m.level).min(),
                Some(low),
                "{region:?}"
            );
            assert_eq!(
                arena.mobs.iter().map(|m| m.level).max(),
                Some(high),
                "{region:?}"
            );
            assert!(arena.mobs.iter().all(|m| {
                (low..=high).contains(&m.level) && region.walkable((m.pos - region.origin()).xz())
            }));
        }
    }

    #[test]
    fn ridge_camps_use_the_same_road_and_marker_data_and_release_at_the_gate() {
        let region = Region::Pine;
        let mut arena = Arena::wild(region);
        let chief = arena.mobs.iter().find(|m| m.kind == AxeChief).unwrap();
        let &(label, marker) = crate::terrain::stops(region).last().unwrap();
        assert_eq!(label, chief.kind.name());
        assert!(marker.distance((chief.pos - region.origin()).xz()) < 0.01);
        let mut combat = Combat::default();
        let pop = arena.wild.as_mut().unwrap();
        let first = arena.mobs[0].pos;
        pop.prepare(&mut arena.mobs, &[target(&mut combat, first)]);
        let chasing = |mob: &&Demon| mob.home.unwrap().chase;
        assert_eq!(arena.mobs.iter().filter(chasing).count(), 8);
        let safe = region.origin() + vec3(0., 0., region.entry().y);
        pop.prepare(&mut arena.mobs, &[target(&mut combat, safe)]);
        assert_eq!(arena.mobs.iter().filter(chasing).count(), 0);
    }

    #[test]
    fn packs_alert_locally_and_release_targets_past_the_leash() {
        let mut arena = Arena::wild(Region::Chama);
        let pop = arena.wild.as_mut().unwrap();
        let mut c = Combat::default();
        let origin = pop.region.origin();
        let mut hero = target(&mut c, origin + vec3(-20., 0., 50.));
        pop.prepare(&mut arena.mobs, std::slice::from_ref(&hero));
        assert_eq!(
            arena.mobs.iter().filter(|m| m.can_target(hero.pos)).count(),
            8
        );
        assert!((8..289).contains(&pop.full_ai));
        assert!(pop.visible >= 8 && pop.visible <= pop.full_ai);
        let before = arena.mobs[0].pos;
        arena.mobs[0].pos.x += 3.;
        hero.pos = origin + vec3(65., 0., 128.);
        pop.prepare(&mut arena.mobs, std::slice::from_ref(&hero));
        assert!(!arena.mobs[0].can_target(hero.pos));
        arena.mobs[0].return_home();
        assert!(arena.mobs[0].vel.x < 0. && arena.mobs[0].pos.x > before.x);
        assert!(
            arena
                .mobs
                .iter()
                .filter(|m| m.can_target(hero.pos))
                .all(|m| m.home.unwrap().zone == 5)
        );
        hero.pos = origin + vec3(65., 0., 150.);
        pop.prepare(&mut arena.mobs, std::slice::from_ref(&hero));
        assert!(arena.mobs.iter().all(|m| !m.can_target(hero.pos)));
    }

    #[test]
    fn blocked_respawn_retries_then_assigns_a_new_life_independent_of_storage_order() {
        let mut arena = Arena::wild(Region::Chama);
        let old = arena.mobs[0].id();
        let point = arena.mobs[0].pos;
        arena.mobs[0].hp = 0;
        arena.vacant_tick();
        let delay = arena.mobs[0].home.unwrap().wait;
        assert!((599..=899).contains(&delay));
        arena.mobs.reverse();
        for _ in 1..delay {
            arena.vacant_tick();
        }
        let mut actors = [
            Combat::default(),
            Combat::default(),
            Combat::default(),
            Combat::default(),
        ];
        let targets: Vec<_> = actors
            .iter_mut()
            .enumerate()
            .map(|(i, c)| {
                target(
                    c,
                    point
                        + vec3(
                            if i % 2 == 0 { 2. } else { -2. },
                            0.,
                            if i < 2 { 2. } else { -2. },
                        ),
                )
            })
            .collect();
        arena
            .wild
            .as_mut()
            .unwrap()
            .respawn(&mut arena.mobs, &targets);
        let m = arena.mobs.last().unwrap();
        assert_eq!((m.id(), m.hp, m.home.unwrap().wait), (old, 0, 60));
        for _ in 0..60 {
            arena.vacant_tick();
        }
        let m = arena.mobs.last().unwrap();
        assert_ne!(old, m.id());
        assert_eq!(m.hp, m.max);
        assert_eq!(arena.remaining(), 289);
    }

    #[test]
    fn a_boss_requires_an_explicit_restart_and_cannot_be_reset_while_alive() {
        for (r, kind) in [
            (Region::Gorge, Boss),
            (Region::Sun, SunLord),
            (Region::Palace, Puppeteer),
            (Region::Empyrean, Arbiter),
        ] {
            let mut arena = Arena::wild(r);
            assert!(!arena.reset_boss());
            let boss = arena.mobs.last_mut().unwrap();
            assert_eq!(boss.kind, kind);
            let old = boss.id();
            boss.hp = 0;
            for _ in 0..18_001 {
                arena.vacant_tick();
            }
            assert_eq!(arena.mobs.last().unwrap().hp, 0);
            assert!(arena.reset_boss());
            assert_ne!(arena.mobs.last().unwrap().id(), old);
            assert!(!arena.reset_boss());
        }
    }
}

#[cfg(test)]
mod baseline;
#[cfg(test)]
mod site_checks;
#[cfg(test)]
mod survey;
