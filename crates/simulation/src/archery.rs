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
    #[cfg(all(test, not(headless)))]
    #[serde(skip)]
    pub hits: u32,
    #[serde(skip)]
    pub preview: Vec<MobId>,
    // Only produced by prediction, never by the authoritative step. A
    // snapshot replaces it and replay regenerates only unacknowledged shots.
    #[cfg(not(headless))]
    #[serde(skip)]
    pub ghost: Option<ShotPicture>,
    #[serde(skip)]
    stale_pierce: bool,
    memory: u8,
    pending: [u8; 3],
    held: bool,
    release: bool,
    locked: bool,
    air_shots: u8,
    air_retreat: bool,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Draw {
    pub kind: Strike,
    pub start: u64,
    pub tier: usize,
    pub segment: u8,
    pub fired: bool,
    pub at: Option<u8>,
    pub full: bool,
    #[serde(default, skip_serializing_if = "default_stats")]
    pub stats: Stats,
    critical: bool,
    pub range: f32,
    far: f32,
}

fn default_stats(stats: &Stats) -> bool {
    *stats == Stats::default()
}

pub const fn cap(tier: usize) -> usize {
    5 + tier
}

/// Secondary-target multiplier for multi-target volleys (rank 0 = primary target).
pub const fn damage_coeff(full: bool, tier: usize, rank: usize) -> f32 {
    if rank == 0 {
        1.
    } else if !full {
        0.55
    } else if tier >= 4 && rank <= 2 {
        1.
    } else if tier >= 5 {
        0.90
    } else if tier >= 2 {
        0.85
    } else {
        0.80
    }
}

pub fn full_at(tier: usize) -> u8 {
    match tier {
        6 => 32,
        3..=5 => 34,
        _ => 36,
    }
}
impl Draw {
    pub fn full_at(self) -> u8 {
        full_at(self.tier)
    }
    pub fn charge(self, t: u8) -> f32 {
        (f32::from(t.saturating_sub(8)) / f32::from(self.full_at() - 8)).min(1.)
    }
    pub fn duration(self) -> u8 {
        match self.kind.slot() {
            0 => self.frame(20),
            1 => self.at.unwrap_or(60) + 14,
            _ => 24,
        }
    }
    fn frame(&self, t: u8) -> u8 {
        (f32::from(t) / self.stats.attack_speed).ceil() as u8
    }
    pub fn age(&self, tick: u64) -> u8 {
        tick.saturating_sub(self.start).min(255) as u8
    }
}
impl Bow {
    // Remote avatars never predict controls or deal damage. Keep the exact
    // draw start, pitch, animation phase and release identity for rendering.
    #[cfg(any(test, headless))]
    pub(crate) fn pose(&self) -> Self {
        Self {
            draw: self.draw.map(|mut d| {
                d.stats = Stats::default();
                d.critical = false;
                d.far = 0.;
                d.range = 0.;
                d
            }),
            direction: self.direction,
            last_shot: self.last_shot,
            ..default()
        }
    }

    pub fn read(&mut self, input: [SlotInput; 3]) {
        self.held = input[0].held;
        if !input[1].held && !input[1].pressed {
            self.locked = false;
        }
        if self.stale_pierce {
            self.stale_pierce = false;
            if input[1].held && !self.locked {
                self.pending[1] = 9;
            }
        }

        for (slot, key) in input.iter().enumerate() {
            if key.pressed && (slot != 1 || !self.locked) {
                self.pending[slot] = 9;
                if slot == 0 {
                    self.target = None;
                }
            }
        }
    }
    pub fn release_k(&mut self) {
        self.locked = false;
        self.stale_pierce = false;
        self.release =
            self.pending[1] > 0 || self.draw.is_some_and(|d| d.kind.slot() == 1 && !d.fired);
    }
    #[cfg(any(headless, test))]
    pub fn release_stale(&mut self) {
        let was_drawing_pierce =
            self.pending[1] > 0 || self.draw.is_some_and(|d| d.kind.slot() == 1 && !d.fired);
        self.cancel();
        self.stale_pierce = was_drawing_pierce;
    }
    pub fn cancel(&mut self) {
        self.stale_pierce = false;
        self.release = false;
        self.locked = false;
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
            self.air_retreat = false;
        }
        self.memory = self.memory.saturating_sub(1);
        if self.memory == 0 && self.draw.is_none() {
            self.target = None;
        }

        if self.draw.is_some_and(|d| d.age(c.tick) >= d.duration()) {
            self.draw = None;
        }
        let allowed = |slot: usize| {
            let Some(d) = self.draw else {
                return true;
            };
            let age = d.age(c.tick);
            match d.kind.slot() {
                0 => {
                    if slot == 0 {
                        d.segment < 2 && age >= d.frame(12)
                    } else {
                        age >= d.frame(8)
                    }
                }
                1 => slot == 2 && (!d.fired || age >= d.at.unwrap_or(60) + 6),
                _ => slot != 2 && age >= 16,
            }
        };
        let segment = self
            .draw
            .filter(|d| d.kind.slot() == 0)
            .map_or(0, |d| d.segment + 1);
        let slot = if self.pending[2] > 0
            && c.cooldown[2] == 0
            && allowed(2)
            && (!air || !self.air_retreat)
        {
            self.air_retreat = air;
            self.pending[1] = 0;
            self.release = false;
            Some(2)
        } else if self.pending[1] > 0 && !self.locked && c.cooldown[1] == 0 && allowed(1) {
            Some(1)
        } else if (self.held || self.pending[0] > 0)
            && (!air || self.air_shots < 3)
            && allowed(0)
            && (segment > 0 || c.cooldown[0] == 0)
        {
            Some(0)
        } else {
            None
        };
        if let Some(i) = slot {
            if i != 0 || segment == 0 {
                c.cooldown[i] = 30;
            }
            let ground = p.school.definition().slots[i];
            let kind = if air {
                ground.technique().definition().airborne
            } else {
                ground
            };
            let stats = p.stats();
            self.draw = Some(Draw {
                kind,
                start: c.tick,
                tier: p.tier(),
                segment: if i == 0 { segment } else { 0 },
                stats,
                far: p.qigong[15] as f32 * 0.0105,
                range: kind.skill(p).reach,
                critical: c.roll(stats.crit),
                fired: false,
                at: None,
                full: false,
            });
            if i == 1 {
                self.direction = Vec3::ZERO;
            }
            self.pending[i] = 0;
        }
        if let Some(d) = &mut self.draw
            && d.kind.slot() == 1
            && !d.fired
            && d.at.is_none()
        {
            let t = d.age(c.tick);
            if self.release || t >= 60 {
                d.at = Some(t.clamp(8, 60));
                self.locked = !self.release;
                self.release = false;
            }
        }
        self.pending = self.pending.map(|n| n.saturating_sub(1));
        if self.pending[1] == 0 {
            self.release = false;
        }
    }
    pub fn retreat(&self, tick: u64) -> Option<Vec2> {
        let d = self.draw?;
        (d.kind.slot() == 2 && (4..=15).contains(&d.age(tick))).then(|| {
            -self.direction.xz().normalize_or(Vec2::X) * d.kind.resolve(d.tier, d.stats).distance
                / 12.
        })
    }
    pub fn speed(&self) -> f32 {
        self.draw.map_or(1., |d| match d.kind.slot() {
            1 => 0.35,
            2 => 0.4,
            _ if d.tier >= 4 => 0.75,
            _ => 0.7,
        })
    }
}
#[derive(Clone)]
pub struct Bolt {
    pub pos: Vec3,
    pub direction: Vec3,
    pub target: Option<MobId>,
    pub rank: u8,
    pub alive: bool,
}

#[derive(Clone)]
pub struct Arrow {
    pub owner: CharacterId,
    pub placement: u64,
    pub start: u64,
    pub origin: Vec3,
    pub speed: f32,
    pub remaining: f32,
    pub distance: f32,
    pub draw: Draw,
    pub base: f32,
    pub bolts: Vec<Bolt>,
    hit: Vec<MobId>,
}

pub fn wall(slide: &MoveAndSlide, origin: Vec3, delta: Vec3) -> Option<f32> {
    static SPHERE: std::sync::LazyLock<Collider> =
        std::sync::LazyLock::new(|| Collider::sphere(RADIUS));
    let (dir, len) = Dir3::new_and_length(delta).ok()?;
    slide
        .spatial_query
        .cast_shape(
            &SPHERE,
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

fn select_targets(
    mobs: &[Demon],
    feet: Vec3,
    face: Vec2,
    range: f32,
    preferred: Option<MobId>,
    limit: usize,
    slide: &MoveAndSlide,
) -> Vec<(MobId, Vec3)> {
    if limit == 0 {
        return Vec::new();
    }
    let chest = feet + Vec3::Y * 1.08;
    let range_sq = range * range;
    let pitch_tan = 55f32.to_radians().tan();
    let mut candidates = Vec::new();
    for m in mobs {
        if m.hp <= 0 || !m.in_archery_bounds(feet) {
            continue;
        }
        let v = m.pos + Vec3::Y * (0.9 * m.scale()) - chest;
        let dist_sq = v.length_squared();
        let flat = v.xz().length();
        if dist_sq > range_sq || (flat > 0.35 && v.y.abs() > flat * pitch_tan) {
            continue;
        }
        let retained = preferred == Some(m.id());
        let cosine = v.xz().normalize_or(face).dot(face);
        candidates.push((!retained, dist_sq, -cosine, m.id(), v));
    }
    candidates.sort_unstable_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.total_cmp(&b.1))
            .then_with(|| a.2.total_cmp(&b.2))
            .then_with(|| a.3.cmp(&b.3))
    });
    let mut selected = Vec::with_capacity(limit.min(candidates.len()));
    for (_, _, _, id, v) in candidates {
        if wall(slide, chest, v).is_some() {
            continue;
        }
        selected.push((id, v));
        if selected.len() == limit {
            break;
        }
    }
    selected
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
        hero.turn_to_face = false;
        return None;
    }
    let k = d.kind.slot() == 1;
    let tracking = k && bow.direction != Vec3::ZERO;
    let age = d.age(c.tick);
    let q = d.charge(d.at.unwrap_or(age));
    let reach = if k {
        8. * d.stats.reach * (1. - q) + d.range * q
    } else {
        d.range
    };
    let search_range = if k { d.range } else { reach };
    let max_targets = cap(d.tier);
    let targets = select_targets(
        mobs,
        feet,
        c.face,
        search_range,
        bow.target,
        max_targets,
        slide,
    );
    let primary = targets.first().copied();
    bow.target = primary.map(|(id, _)| id);
    let face = primary.map_or(
        if tracking {
            bow.direction.xz().normalize_or(c.face)
        } else {
            c.face
        },
        |(_, v)| v.xz().normalize_or(c.face),
    );
    let forward = vec3(face.x, 0., face.y);
    let chest = feet + Vec3::Y * 1.08;
    let origin = chest + forward * 0.28;
    let dir = primary.map_or(forward, |(_, v)| {
        if v.xz().length() <= 0.36 {
            forward
        } else {
            (v - forward * 0.28).normalize_or(forward)
        }
    });
    let dir = if tracking && primary.is_none() {
        bow.direction
    } else {
        dir
    };
    let face = dir.xz().normalize_or(face);
    bow.direction = dir;
    c.face = face;
    hero.yaw = (-face.y).atan2(face.x);
    hero.turn_to_face = false;
    bow.mark = origin + dir * wall(slide, origin, dir * reach).unwrap_or(reach);
    d.full = k && q >= 1.;
    #[cfg(not(headless))]
    {
        bow.preview.clear();
        let reach_sq = reach * reach;
        bow.preview.extend(
            targets
                .iter()
                .filter(|(_, v)| v.length_squared() <= reach_sq)
                .map(|(id, _)| *id),
        );
    }
    bow.draw = Some(d);
    let retreat = d.kind.slot() == 2;
    let release = if retreat {
        3
    } else if k {
        d.at.unwrap_or(60)
    } else {
        d.frame(5)
    };
    if age < release {
        return None;
    }
    d.fired = true;
    bow.draw = Some(d);
    if !hero.grounded && d.kind.slot() == 0 {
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
    let base = if retreat {
        [10., 11., 11., 12., 12., 13., 14.][d.tier] * d.stats.dash
    } else if k {
        14. + if d.tier == 0 { 25. * q } else { 35. * q }
    } else {
        match d.segment {
            0 => 12.,
            1 => 14.,
            _ if d.tier > 0 => 21.,
            _ => 15.,
        }
    };
    let offset = origin - chest;
    let reach_sq = reach * reach;
    let mut bolts: Vec<Bolt> = targets
        .into_iter()
        .filter(|(_, v)| v.length_squared() <= reach_sq)
        .enumerate()
        .map(|(rank, (id, v))| {
            let delta = v - offset;
            let bolt_dir = if rank == 0 && Some(id) == bow.target {
                dir
            } else if delta.xz().length() <= 0.12 {
                let h = v.xz().normalize_or(face);
                vec3(h.x, 0., h.y)
            } else {
                delta.normalize_or(dir)
            };
            Bolt {
                pos: origin,
                direction: bolt_dir,
                target: Some(id),
                rank: rank as u8,
                alive: true,
            }
        })
        .collect();
    if bolts.is_empty() {
        bolts.push(Bolt {
            pos: origin,
            direction: dir,
            target: None,
            rank: 0,
            alive: true,
        });
    }
    Some(Arrow {
        owner,
        placement: hero.placement,
        start: c.tick,
        origin,
        speed: if retreat {
            26.
        } else if k {
            36.
        } else if d.segment == 2 && d.tier >= 2 {
            28.
        } else {
            24.
        },
        remaining: reach,
        distance: 0.,
        base,
        draw: d,
        bolts,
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
        let feet = hero.feet(1.);
        let d = self.draw;
        let max_hits = cap(d.tier);
        let single_pierce = self.bolts.len() == 1 && d.full;
        for bi in 0..self.bolts.len() {
            if !self.bolts[bi].alive {
                continue;
            }
            if self.hit.len() >= max_hits {
                self.bolts[bi].alive = false;
                continue;
            }
            let pos = self.bolts[bi].pos;
            let direction = self.bolts[bi].direction;
            let intended = self.bolts[bi].target;
            let rank = usize::from(self.bolts[bi].rank);
            let delta = direction * len;
            let wall_distance = wall(slide, pos, delta);
            let mut contacts = vec![];
            let check_others = self.bolts.len() > 1;
            for (i, m) in mobs.iter().enumerate() {
                if m.hp <= 0 {
                    continue;
                }
                let origin = pos - m.previous;
                let relative = delta - (m.pos - m.previous);
                if origin.xz().length_squared()
                    > (relative.xz().length() + m.scale() * 0.33 + RADIUS).powi(2)
                {
                    continue;
                }
                let id = m.id();
                if self.hit.contains(&id) || !m.in_archery_bounds(feet) {
                    continue;
                }
                if check_others
                    && self
                        .bolts
                        .iter()
                        .enumerate()
                        .any(|(j, other)| j != bi && other.alive && other.target == Some(id))
                {
                    continue;
                }
                if let Some(t) = contact(origin, relative, m.scale())
                    && wall_distance.is_none_or(|w| t * len < w)
                {
                    contacts.push((t, id, i));
                }
            }
            contacts.sort_unstable_by(|a, b| {
                a.0.total_cmp(&b.0)
                    .then_with(|| (Some(a.1) != intended).cmp(&(Some(b.1) != intended)))
                    .then(a.1.cmp(&b.1))
            });
            for (t, id, i) in contacts {
                let m = &mut mobs[i];
                self.hit.push(id);
                let count = self.hit.len();
                let eff_rank = if single_pierce { count - 1 } else { rank };
                let coeff = damage_coeff(d.full, d.tier, eff_rank);
                let amount = d.stats.scaled_damage(
                    self.base,
                    m.defense(),
                    0,
                    if d.full { d.stats.wave } else { 1. },
                    coeff * (1. + d.far * ((self.distance + t * len - 2.) / 6.).clamp(0., 1.)),
                    d.critical,
                );
                m.critical = d.critical;
                let before = m.hp;
                m.hit(
                    d.kind,
                    pos,
                    direction.xz().normalize_or(Vec2::X),
                    amount,
                    !d.full,
                );
                #[cfg(all(test, not(headless)))]
                if count == 1
                    && before > m.hp
                    && let Some(bow) = &mut hero.combat.bow
                {
                    bow.hits += 1;
                }
                hero.combat.credit(m, before, d.stats);
                if !single_pierce || count >= max_hits {
                    self.bolts[bi].alive = false;
                    break;
                }
            }
            if self.bolts[bi].alive {
                if wall_distance.is_some() {
                    self.bolts[bi].alive = false;
                } else {
                    self.bolts[bi].pos += delta;
                }
            }
        }
        self.remaining -= len;
        self.distance += len;
        self.remaining > 0.0001 && self.bolts.iter().any(|b| b.alive)
    }
}

/// Self-contained visual snapshot. The shared game never consumes these rows as damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight(
    pub CharacterId,
    pub u64,
    pub u64,
    pub [i32; 3],
    pub [i16; 3],
    pub bool,
);

/// Compact extra bolts sharing the same origin and travel distance as `flights[anchor]`.
/// Encoded as `(anchor_index, distance_cm, flat_yaw_pitch_mrad)` to stay within 100-player bandwidth budgets.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Salvo(pub u16, pub u16, pub Vec<i16>);

/// Primary flight plus optional compact extra directions for a single multi-target shot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShotPicture {
    pub anchor: Flight,
    pub dist_cm: u16,
    pub extras: Vec<i16>,
}

pub fn pack_dir(dir: Vec3) -> [i16; 2] {
    let d = dir.normalize_or(Vec3::X);
    let yaw = d.z.atan2(d.x);
    let pitch = d.y.clamp(-1., 1.).asin();
    [
        (yaw * 1000.).round() as i16,
        (pitch * 1000.).round() as i16,
    ]
}

pub fn unpack_dir(yaw_mrad: i16, pitch_mrad: i16) -> Vec3 {
    let yaw = f32::from(yaw_mrad) * 0.001;
    let pitch = f32::from(pitch_mrad) * 0.001;
    let cp = pitch.cos();
    vec3(yaw.cos() * cp, pitch.sin(), yaw.sin() * cp).normalize_or(Vec3::X)
}

impl Arrow {
    pub fn picture(&self, all: bool) -> Option<ShotPicture> {
        let mut iter = self.bolts.iter().filter(|b| all || b.alive);
        let first = iter.next()?;
        let dist = self.distance;
        let dist_cm = (dist * 100.).round().clamp(0., f32::from(u16::MAX)) as u16;
        let anchor_pos = if all {
            self.origin + first.direction * dist
        } else {
            first.pos
        };
        let anchor = Flight(
            self.owner,
            self.placement,
            self.start,
            (anchor_pos * 100.).round().as_ivec3().to_array(),
            first
                .direction
                .to_array()
                .map(|v| (v * 1000.).round() as i16),
            self.draw.full,
        );
        let mut extras = Vec::new();
        for b in iter {
            let [yaw, pitch] = pack_dir(b.direction);
            extras.push(yaw);
            extras.push(pitch);
        }
        Some(ShotPicture {
            anchor,
            dist_cm,
            extras,
        })
    }
}

impl Salvo {
    pub fn expand(&self, anchor: &Flight) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        let dist = f32::from(self.1) * 0.01;
        let origin = anchor.position() - anchor.direction() * dist;
        self.2.as_chunks::<2>().0.iter().map(move |&[yaw, pitch]| {
            let dir = unpack_dir(yaw, pitch);
            (origin + dir * dist, dir)
        })
    }
}

impl ShotPicture {
    #[cfg(not(headless))]
    pub fn bolts(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        let dist = f32::from(self.dist_cm) * 0.01;
        let origin = self.anchor.position() - self.anchor.direction() * dist;
        std::iter::once((self.anchor.position(), self.anchor.direction())).chain(
            self.extras
                .as_chunks::<2>()
                .0
                .iter()
                .map(move |&[yaw, pitch]| {
                    let dir = unpack_dir(yaw, pitch);
                    (origin + dir * dist, dir)
                }),
        )
    }
}

impl Flight {
    pub fn position(&self) -> Vec3 {
        IVec3::from_array(self.3).as_vec3() * 0.01
    }
    pub fn direction(&self) -> Vec3 {
        Vec3::from_array(self.4.map(f32::from)).normalize_or(Vec3::X)
    }
    #[cfg(any(test, headless))]
    pub fn near(&self, viewer: Vec3) -> bool {
        let grid = |p: Vec3| (p.xz() / 48.).floor();
        (grid(viewer) - grid(self.position())).abs().max_element() <= 1.
    }
}

#[cfg(test)]
mod tests;
