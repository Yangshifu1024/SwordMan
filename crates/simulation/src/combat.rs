//! Kestrel's 60 Hz move list. All positions and directions use world XZ and feet Y.
use crate::{
    character::{School, Technique},
    enemy::{Demon, MobId},
    input::SlotInput,
    movement::{Hero, JUMP_SPEED},
    progression::{Progress, Stats},
    skills::{Control, DASH_END, DASH_START, PATH_HALF_WIDTH, Skill, in_line},
};
use bevy::prelude::*;
use std::collections::{BTreeMap, VecDeque};

#[cfg(test)]
mod hit_cost;

pub const COOLDOWN: u8 = 30;
pub const PLUNGE_HIT: u8 = 14;
pub const RADIUS: f32 = 3.6;
pub const HANG: u8 = 16;
pub const LIFE: i32 = 100;
pub const ARC: f32 = 120.;
const BUFFER: u8 = 15;
const DASH_TICKS: usize = (DASH_END - DASH_START + 1) as usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    Volley,
    SkyVolley,
    Pierce,
    SkyPierce,
    Retreat,
    SkyRetreat,
    Ink,
    SkyInk,
    Vortex,
    SkyVortex,
    Breeze,
    SkyBreeze,
    Needle,
    SkyNeedle,
    Weave,
    SkyWeave,
    Cinch,
    SkyCinch,
}
use Strike::*;

pub struct Move {
    pub clip: &'static str,
    pub start: u8,
    pub end: u8,
    pub length: u8,
    pub damage: i32,
    pub reach: f32,
    low: f32,
    high: f32,
}

impl Strike {
    pub const ALL: [Self; 9] = [Light, Return, Rising, Air1, Air2, Air3, Heavy, Plunge, Dash];
    pub fn data(self) -> Move {
        // Active frames [start, end), length, damage and reach match the base sword.
        let (clip, start, end, length, damage, reach, low, high) = match self {
            Light => ("Slash01", 7, 11, 24, 10, 2.22, 0.55, 1.4),
            Return => ("Slash02", 8, 13, 28, 14, 2.23, 0.4, 1.5),
            Rising => ("RisingSlash", 6, 11, 26, 16, 2.22, 0.1, 1.95),
            Air1 => ("AirSlash1", 5, 9, 20, 10, 2.22, 0.12, 1.85),
            Air2 => ("AirSlash2", 4, 8, 19, 12, 2.24, 0.1, 2.1),
            Air3 => ("AirSlash3", 6, 10, 23, 16, 2.35, 0.05, 1.95),
            Heavy => ("Heavy", 15, 20, 42, 26, 2.37, 0.1, 1.85),
            Plunge => ("Plunge", PLUNGE_HIT, 15, 36, 36, RADIUS, 0., 0.),
            Volley | SkyVolley => ("Volley", 5, 6, 20, 12, 8., 0., 0.),
            Pierce | SkyPierce => ("Pierce", 8, 9, 74, 14, 8., 0., 0.),
            Retreat | SkyRetreat => ("Retreat", 3, 4, 24, 10, 7., 0., 0.),
            Needle | SkyNeedle => ("Needle", 6, 7, 12, 12, 5.8, 0., 0.),
            Weave | SkyWeave => ("Weave", 15, 16, 16, 16, 0.45, 0., 0.),
            Cinch | SkyCinch => ("Cinch", 7, 8, 22, 8, 0.45, 0., 0.),
            Ink | SkyInk => ("Ink", 5, 6, 13, 10, 4.8, 0., 0.),
            Vortex | SkyVortex => ("Vortex", 8, 9, 24, 8, 2.6, 0., 0.),
            Breeze | SkyBreeze => ("Breeze", 3, 4, 22, 11, 2., 0., 0.),
            Dash => ("Lunge", 8, 15, 36, 18, 2.42, 0.65, 1.2),
        };
        Move {
            clip,
            start,
            end,
            length,
            damage,
            reach,
            low,
            high,
        }
    }
    pub fn aerial(self) -> bool {
        self.technique()
            .school()
            .definition()
            .combo
            .as_ref()
            .map_or(
                matches!(
                    self,
                    SkyVolley
                        | SkyPierce
                        | SkyRetreat
                        | SkyInk
                        | SkyVortex
                        | SkyBreeze
                        | SkyNeedle
                        | SkyWeave
                        | SkyCinch
                ),
                |c| c.air.contains(&self),
            )
    }
    pub fn strong(self) -> bool {
        matches!(self, Heavy | Plunge | Rising | Air3)
    }
    pub const fn breaks_elite(self) -> bool {
        match self {
            Heavy | Plunge | Rising | Air1 | Air2 | Air3 | Pierce | SkyPierce => true,
            Light | Return | Dash | Volley | SkyVolley | Retreat | SkyRetreat | Ink | SkyInk
            | Vortex | SkyVortex | Breeze | SkyBreeze | Needle | SkyNeedle | Weave | SkyWeave
            | Cinch | SkyCinch => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Contact {
    Path,
    Strike,
}

/// A plunge's afterimage can outlive the attack or a mid-combo level-up.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) struct Impact {
    pub origin: Vec3,
    pub skill: Skill,
    pub center_bonus: bool,
}

/// A new swing owns one damage window, including all its active frames.
/// Chaining, cancelling or finishing the strike drops its target history.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Swing {
    pub kind: Strike,
    pub started_at: u64,
    pub t: u8,
    pub skill: Skill,
    stats: Stats,
    hits: BTreeMap<MobId, Contact>,
    frame: u8,
    speed_remainder: u8,
    crit: bool,
    chain: u16,
    pub(crate) center_bonus: bool,
    path: [Vec3; DASH_TICKS + 1],
}

pub fn in_sector(delta: Vec2, face: Vec2, reach: f32, degrees: f32) -> bool {
    let distance = delta.length();
    distance <= reach && delta.dot(face) + 0.0001 >= (degrees * 0.5).to_radians().cos() * distance
}

impl Swing {
    pub(crate) fn hit(&self, id: MobId) -> bool {
        self.hits.contains_key(&id)
    }

    pub fn has_hit(&self) -> bool {
        !self.hits.is_empty()
    }

    pub fn diving(&self) -> bool {
        self.kind == Plunge && self.t < PLUNGE_HIT
    }

    pub fn dash_speed(&self) -> f32 {
        self.skill.distance * (60. / DASH_TICKS as f32)
    }

    pub(crate) fn traveling(&self, frame: u8) -> bool {
        self.kind == Dash && (DASH_START..=DASH_END).contains(&frame)
    }

    pub(crate) fn active(&self, frame: u8) -> bool {
        let d = self.kind.data();
        (d.start..d.end).contains(&frame)
            && !(self.kind == Dash && self.skill.tier > 0 && frame < DASH_END)
    }

    /// Actual swept endpoints, including turns and shortened steps at walls.
    pub(crate) fn path(&self) -> &[Vec3] {
        let end = self.frame.min(DASH_END);
        if self.skill.tier > 0 && self.traveling(end) {
            &self.path[..usize::from(end - DASH_START) + 2]
        } else {
            &[]
        }
    }

    // Sample exactly the pose used by the most recent simulation tick.
    pub fn frame(&self) -> u8 {
        self.frame
    }

    pub(crate) fn set_frame(&mut self, frame: u8) {
        self.frame = frame;
    }

    fn advance(&mut self) {
        self.frame = self.t;
        self.t += 1;
        if self.kind.technique() == Technique::Chain {
            self.speed_remainder += ((self.stats.attack_speed - 1.) * 100.).round() as u8;
            // Keep the first active frame even at maximum speed.
            if self.speed_remainder >= 100 && self.t != self.kind.data().start {
                self.speed_remainder -= 100;
                self.t += 1;
            }
        }
    }

    pub fn animation_frame(&self) -> f32 {
        let f = self.frame;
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

    // Only query life IDs inside the hit volume. Return the source of this
    // life’s damage: an earlier path hit still permits endpoint control once.
    #[cfg(test)]
    fn strike(&mut self, m: &Demon, delta: Vec3, face: Vec2) -> Option<Contact> {
        self.strike_if(m, delta, face, || true)
    }

    fn strike_if(
        &mut self,
        m: &Demon,
        delta: Vec3,
        face: Vec2,
        clear: impl FnOnce() -> bool,
    ) -> Option<Contact> {
        if m.hp == 0
            || m.home.is_some_and(|h| h.evading > 0)
            || self.hits.get(&m.id()) == Some(&Contact::Strike)
            || !self.connects(delta, face, m)
            || !clear()
        {
            return None;
        }
        match self.hits.insert(m.id(), Contact::Strike) {
            Some(Contact::Strike) => None,
            Some(Contact::Path) => Some(Contact::Path),
            None => Some(Contact::Strike),
        }
    }

    fn connects(&self, delta: Vec3, facing: Vec2, m: &Demon) -> bool {
        let d = self.kind.data();
        if self.kind == Plunge {
            let top = if m.grounded { 0.95 } else { 3.5 };
            return (-0.95..=top).contains(&delta.y)
                && delta.length_squared() <= self.skill.reach * self.skill.reach;
        }
        let low = if self.t == d.start && matches!(self.kind, Air1 | Air3) {
            1.
        } else {
            d.low
        };
        delta.y + 1.75 * m.scale() > low
            && delta.y + 0.05 < d.high
            && in_sector(delta.xz(), facing, self.skill.reach, self.skill.degrees)
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Combat {
    pub face: Vec2,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silk: Option<Box<crate::silk::Silk>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rain: Option<Box<crate::rain::Rain>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bow: Option<Box<crate::archery::Bow>>,
    pub swing: Option<Swing>,
    pub air_count: usize,
    pub stop: u8,
    pub hang: u8,
    pub cooldown: [u8; 3],
    stats: Stats,
    #[serde(skip)]
    rolls: u32,
    field: bool,
    pub life: i32,
    pub invulnerable: u8,
    pub(crate) shove: Vec2,
    pub(crate) wave: Option<(Impact, u8)>,
    pub tick: u64,
    pub chain: u16,
    pub kills: Vec<MobId>,
    /// 同队共享经验与掉落，不计入个人击杀或委托进度。
    #[serde(skip)]
    pub(crate) party_loot: Vec<MobId>,
    #[serde(skip)]
    pub damage_log: Vec<(MobId, i32)>,
    chain_time: u8,
    held: Option<Strike>,
    queue: VecDeque<Strike>,
    ttl: u8,
}

impl Default for Combat {
    fn default() -> Self {
        Self {
            face: Vec2::X,
            bow: None,
            rain: None,
            silk: None,
            swing: None,
            air_count: 0,
            stop: 0,
            hang: 0,
            cooldown: [0; 3],
            stats: Stats::default(),
            rolls: 0x8a31_d62f,
            field: false,
            life: LIFE,
            invulnerable: 0,
            shove: Vec2::ZERO,
            wave: None,
            tick: 0,
            chain: 0,
            kills: Vec::new(),
            party_loot: Vec::new(),
            damage_log: vec![],
            chain_time: 0,
            held: None,
            queue: VecDeque::new(),
            ttl: 0,
        }
    }
}

impl Combat {
    pub fn busy(&self) -> bool {
        self.silk.as_ref().is_some_and(|s| s.action.is_some())
            || self
                .rain
                .as_ref()
                .is_some_and(|r| r.action.is_some() || r.flight.is_some())
            || self.swing.is_some()
            || self.bow.as_ref().is_some_and(|b| b.draw.is_some())
    }
    pub fn diving(&self) -> bool {
        self.swing.as_ref().is_some_and(Swing::diving)
    }
    pub(crate) fn credit(&mut self, m: &Demon, before: i32, stats: Stats) {
        if m.hp >= before {
            return;
        }
        self.damage_log.push((m.id(), before - m.hp));
        self.chain = self.chain.saturating_add(1);
        self.chain_time = 66;
        if m.hp == 0 && self.field {
            self.kills.push(m.id());
            self.life = (self.life + stats.regen).min(stats.max_life);
        }
    }
    pub fn lifted(&self) -> bool {
        self.swing
            .as_ref()
            .is_some_and(|a| a.kind == Rising && a.has_hit())
    }
    // Per-combat simulation stream. Drawing extra frames consumes no rolls.
    pub(crate) fn roll(&mut self, probability: f32) -> bool {
        self.rolls ^= self.rolls << 13;
        self.rolls ^= self.rolls >> 17;
        self.rolls ^= self.rolls << 5;
        (self.rolls as f32) < probability * u32::MAX as f32
    }

    pub fn hurt(&mut self, damage: i32) {
        if self.invulnerable != 0 || self.life == 0 || damage <= 0 {
            return;
        }
        if (self.field || self.stats.dodge > 0.03) && self.roll(self.stats.dodge) {
            return;
        }
        // Guard damage already includes a level-one swordsman's 5 defense.
        let damage = (damage as f32 * 105. / (100. + self.stats.defense as f32)).round() as i32;
        let damage = if self.rain.as_ref().is_some_and(|r| r.guard > 0) {
            damage * 4 / 5
        } else {
            damage
        };
        self.life = (self.life - damage.max(1)).max(0);
        self.invulnerable = 48;
        if let Some(r) = &mut self.rain {
            r.interrupt();
        }
        if let Some(s) = &mut self.silk {
            s.interrupt(self.tick);
        }
        if let Some(b) = &mut self.bow {
            b.cancel();
        }
        if self.life == 0 {
            self.silk = None;
            self.rain = None;
            self.bow = None;
            self.swing = None;
            self.held = None;
            self.queue.clear();
            self.ttl = 0;
            self.hang = 0;
            self.stop = 0;
        }
    }
    pub fn release(&mut self) {
        if let Some(s) = &mut self.silk {
            s.cancel();
        }
        if let Some(r) = &mut self.rain {
            r.cancel();
        }
        if let Some(b) = &mut self.bow {
            b.cancel();
        }
        self.held = None;
        self.queue.clear();
    }
    #[cfg(any(headless, test))]
    pub fn release_stale(&mut self) {
        if let Some(s) = &mut self.silk {
            s.cancel();
        }
        if let Some(r) = &mut self.rain {
            r.cancel();
        }
        if let Some(b) = &mut self.bow {
            b.release_stale();
        }
        self.held = None;
        self.queue.clear();
    }
    pub fn read(&mut self, inputs: [SlotInput; 3], airborne: bool, slots: [Strike; 3]) {
        if slots[0] == Needle {
            self.silk
                .get_or_insert_with(default)
                .read(inputs, self.face);
            return;
        }
        if slots[0] == Ink {
            self.rain.get_or_insert_with(default).read(inputs);
            return;
        }
        if slots[0] == Volley {
            self.bow.get_or_insert_with(default).read(inputs);
            return;
        }
        let buttons = slots.into_iter().zip(inputs);
        self.held = buttons.clone().find_map(|(kind, key)| {
            (key.held && kind.technique().definition().hold).then_some(kind)
        });
        if airborne
            && let Some((kind, _)) = buttons
                .clone()
                .find(|(kind, key)| key.pressed && kind.technique() == Technique::Cleave)
        {
            if !self.diving() && self.cooldown[kind.slot()] <= 10 {
                self.queue.clear();
                self.queue.push_back(kind.technique().definition().airborne);
                self.ttl = BUFFER;
            }
            return;
        }
        for (kind, key) in buttons {
            let art = kind.technique();
            if !key.pressed || art != Technique::Chain && self.cooldown[kind.slot()] > 10 {
                continue;
            }
            if art == Technique::Chain {
                let Some(combo) = &art.school().definition().combo else {
                    continue;
                };
                let spent = if airborne {
                    combo.ground.len() + self.air_count
                } else {
                    self.swing
                        .as_ref()
                        .and_then(|s| combo.ground.iter().position(|&k| k == s.kind))
                        .map_or(0, |index| index + 1)
                };
                if spent + self.queue.iter().filter(|&&s| s == kind).count()
                    >= combo.ground.len() + combo.air.len()
                {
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
        if let Some(a) = &self.swing {
            if kind == Dash {
                return BUFFER.max(a.kind.data().end.saturating_sub(a.t) + 1);
            }
            if kind == Heavy && a.kind == Rising {
                return BUFFER.max(a.kind.data().length.saturating_sub(a.t) + 1);
            }
        }
        BUFFER
    }

    fn continuing(&self, air: bool) -> bool {
        self.swing
            .as_ref()
            .is_some_and(|a| a.kind.technique() == Technique::Chain)
            || air && self.air_count > 0
    }

    pub fn can_chain(&self, air: bool) -> bool {
        self.continuing(air)
            && self
                .allowed(Technique::Chain.definition().ground, air)
                .is_some()
    }

    fn allowed(&self, key: Strike, air: bool) -> Option<Strike> {
        let art = key.technique();
        let combo = art.school().definition().combo.as_ref()?;
        if self.diving()
            || self.cooldown[key.slot()] != 0 && !(art == Technique::Chain && self.continuing(air))
        {
            return None;
        }
        if key == Plunge {
            return air.then_some(Plunge);
        }
        if air
            && art == Technique::Cleave
            && let Some(a) = &self.swing
            && (a.kind.aerial() || a.kind == Rising)
        {
            return (a.t
                >= if a.kind == Rising {
                    combo.launch_follow
                } else {
                    a.kind.data().end
                })
            .then_some(art.definition().airborne);
        }
        if air && art == Technique::Chain {
            let ready = match &self.swing {
                None => true,
                Some(a) if a.kind.aerial() => a.t >= combo.air_follow,
                Some(a) if a.kind == Rising => a.t >= combo.launch_follow,
                Some(a) if matches!(a.kind, Light | Return) => a.t >= a.kind.data().end,
                _ => false,
            };
            return if ready {
                combo.air.get(self.air_count).copied()
            } else {
                None
            };
        }
        let Some(swing) = &self.swing else {
            return Some(key);
        };
        if art == Technique::Rush && swing.t >= swing.kind.data().end {
            return Some(key);
        }
        let step = combo.ground.iter().position(|&k| k == swing.kind)?;
        let &(start, end) = combo.windows.get(step)?;
        if !(start..=end).contains(&swing.t) {
            return None;
        }
        match art {
            Technique::Chain => combo.ground.get(step + 1).copied(),
            Technique::Cleave => Some(key),
            _ => None,
        }
    }

    pub fn begin_for(&mut self, school: School, air: bool, progress: &Progress, field: bool) {
        self.tick += 1;
        self.stats = school.stats(progress);
        self.field = field;
        for cd in &mut self.cooldown {
            *cd = cd.saturating_sub(1);
        }
        self.invulnerable = self.invulnerable.saturating_sub(1);
        self.chain_time = self.chain_time.saturating_sub(1);
        if self.chain_time == 0 {
            self.chain = 0;
        }
        self.wave = self
            .wave
            .and_then(|(impact, t)| (t < 27).then_some((impact, t + 1)));
        if school == School::Embroiderer {
            let mut s = self.silk.take().unwrap_or_default();
            s.begin(self, air, progress);
            self.silk = Some(s);
            return;
        }
        if school == School::Umbrella {
            let mut r = self.rain.take().unwrap_or_default();
            r.begin(self, air, progress);
            self.rain = Some(r);
            return;
        }
        if school == School::Archer {
            let mut b = self.bow.take().unwrap_or_default();
            b.advance(self, progress, air);
            self.bow = Some(b);
            return;
        }
        let request = self.queue.front().copied().or(self.held);
        let next = request.and_then(|key| self.allowed(key, air));
        if let Some(kind) = next {
            debug_assert_eq!(kind.technique().school(), school);
            if kind.technique() != Technique::Chain || !self.continuing(air) {
                self.cooldown[kind.slot()] = kind.cooldown();
            }
            if kind.aerial() {
                self.air_count += 1;
            } else {
                self.hang = 0;
            }
            // One roll per attack avoids making damage depend on mob ordering.
            let crit = (field || self.stats.crit > 0.05) && self.roll(self.stats.crit);
            self.swing = Some(Swing {
                kind,
                t: 0,
                started_at: self.tick,
                hits: BTreeMap::new(),
                skill: kind.resolve(progress.tier(), self.stats),
                stats: self.stats,
                frame: 0,
                speed_remainder: 0,
                crit,
                chain: self.chain,
                center_bonus: false,
                path: [Vec3::ZERO; DASH_TICKS + 1],
            });
        }
        self.ttl = self.ttl.saturating_sub(1);
        if next.is_some()
            || self.ttl == 0
            || self.queue.front() == Some(&Dash) && self.cooldown[Dash.slot()] > 6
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

fn melee_clear(
    slide: Option<&avian3d::prelude::MoveAndSlide>,
    origin: Vec3,
    m: &Demon,
) -> bool {
    let Some(s) = slide else {
        return true;
    };
    let chest = origin + Vec3::Y * 1.22;
    let target = m.pos + Vec3::Y * (1.20 * m.scale());
    let Ok((dir, len)) = Dir3::new_and_length(target - chest) else {
        return true;
    };
    s.spatial_query
        .cast_ray(chest, dir, len, true, &default())
        .is_none()
}

impl Hero {
    #[cfg(any(test, headless))]
    pub fn resolve(&mut self, mobs: &mut [Demon]) {
        self.resolve_with(mobs, None, true);
    }

    pub(crate) fn resolve_with(
        &mut self,
        mobs: &mut [Demon],
        slide: Option<&avian3d::prelude::MoveAndSlide>,
        hit_stop: bool,
    ) {
        let Some(mut a) = self.combat.swing.take() else {
            return;
        };
        let origin = self.feet(1.);
        if a.diving() {
            if !self.grounded {
                a.frame = a.t;
                a.t = (a.t + 1).min(PLUNGE_HIT - 1);
                self.combat.swing = Some(a);
                return;
            }
            a.t = PLUNGE_HIT;
        }

        let d = a.kind.data();
        let face = self.combat.face;
        let active = a.active(a.t);
        if active && !a.center_bonus && a.skill.tier >= 6 && matches!(a.kind, Heavy | Plunge) {
            // Resolve the bonus before iterating so the first mob also benefits.
            a.center_bonus = mobs.iter().any(|m| {
                let delta = m.pos - origin;
                m.hp > 0
                    && m.home.is_none_or(|h| h.evading == 0)
                    && a.connects(delta, face, m)
                    && a.skill.center(a.kind, delta.xz(), face)
                    && melee_clear(slide, origin, m)
            });
        }
        if active && a.kind == Plunge {
            self.combat.wave = Some((
                Impact {
                    origin,
                    skill: a.skill,
                    center_bonus: a.center_bonus,
                },
                0,
            ));
        }
        if a.skill.tier > 0 && a.traveling(a.t) {
            let i = usize::from(a.t - DASH_START);
            a.path[i] = self.feet(0.);
            a.path[i + 1] = origin;
            let from = a.path[i].xz();
            for m in mobs
                .iter_mut()
                .filter(|m| m.hp > 0 && m.home.is_none_or(|h| h.evading == 0) && !m.elite())
            {
                let dy = m.pos.y - origin.y;
                if dy + 1.75 > d.low
                    && dy + 0.05 < d.high
                    && in_line(m.pos.xz() - from, origin.xz() - from, PATH_HALF_WIDTH)
                    && !a.hits.contains_key(&m.id())
                    && melee_clear(slide, origin, m)
                {
                    a.hits.insert(m.id(), Contact::Path);
                    self.damage(&a, m, origin, Contact::Path, hit_stop);
                    if a.skill.tier >= 2 {
                        m.control(Control {
                            stagger: 14,
                            ..default()
                        });
                    }
                }
                if a.t == DASH_END && a.skill.tier >= 3 && a.hit(m.id()) {
                    m.control(a.skill.path_finish((m.pos - origin).xz(), face));
                }
            }
        }
        if active {
            for m in mobs {
                let delta = m.pos - origin;
                let Some(contact) = a.strike_if(m, delta, face, || melee_clear(slide, origin, m))
                else {
                    continue;
                };
                let airborne = !m.grounded;
                if contact == Contact::Strike {
                    self.damage(&a, m, origin, contact, hit_stop);
                }
                if m.hp > 0 && !m.elite() {
                    if a.kind == Rising && a.skill.tier >= 3 {
                        // Align heights over the first quarter second without teleporting.
                        m.vel.y = (JUMP_SPEED - delta.y * 4.).clamp(3., 13.);
                    }
                    m.control(a.skill.control(a.kind, delta.xz(), face, airborne));
                }
            }
        }
        a.advance();
        self.combat.swing = (a.t < d.length).then_some(a);
    }

    fn apply_self_hit_feedback(&mut self, a: &Swing, hit_stop: bool) {
        if a.kind == Rising && self.grounded {
            self.launch(JUMP_SPEED);
        } else if a.kind.aerial() {
            self.combat.hang = if a.kind == Air3 && a.skill.tier >= 5 {
                HANG + 10
            } else {
                HANG
            };
            self.velocity *= 0.35;
            self.velocity.y = 0.;
        }
        if hit_stop {
            self.combat.stop = match a.kind {
                Heavy | Plunge => 5,
                Rising => 4,
                k if k.aerial() => 2,
                _ => 3,
            };
        }
    }

    fn damage(&mut self, a: &Swing, m: &mut Demon, origin: Vec3, contact: Contact, hit_stop: bool) {
        // Both callers have just inserted a previously unrecorded life.
        if a.hits.len() == 1 {
            self.apply_self_hit_feedback(a, hit_stop);
        }
        let central = a.center_bonus
            || a.skill
                .center(a.kind, (m.pos - origin).xz(), self.combat.face);
        let bonus = a.skill.bonus(a.kind, central, !m.grounded);
        let amount = a.stats.damage(a.kind, m.defense(), a.chain, bonus, a.crit);
        m.critical = a.crit;
        let before = m.hp;
        m.hit(
            a.kind,
            origin,
            self.combat.face,
            amount,
            contact == Contact::Path,
        );
        self.combat.credit(m, before, a.stats);
    }

    pub(crate) fn predict_swing(
        &mut self,
        mobs: &[Demon],
        slide: &avian3d::prelude::MoveAndSlide,
    ) {
        let Some(mut a) = self.combat.swing.take() else {
            return;
        };
        let origin = self.feet(1.);
        if a.diving() {
            if !self.grounded {
                a.frame = a.t;
                a.t = (a.t + 1).min(PLUNGE_HIT - 1);
                self.combat.swing = Some(a);
                return;
            }
            a.t = PLUNGE_HIT;
        }
        let d = a.kind.data();
        let face = self.combat.face;
        let active = a.active(a.t);
        if active && !a.center_bonus && a.skill.tier >= 6 && matches!(a.kind, Heavy | Plunge) {
            a.center_bonus = mobs.iter().any(|m| {
                let delta = m.pos - origin;
                m.hp > 0
                    && m.home.is_none_or(|h| h.evading == 0)
                    && a.connects(delta, face, m)
                    && a.skill.center(a.kind, delta.xz(), face)
                    && melee_clear(Some(slide), origin, m)
            });
        }
        if active && a.kind == Plunge {
            self.combat.wave = Some((
                Impact {
                    origin,
                    skill: a.skill,
                    center_bonus: a.center_bonus,
                },
                0,
            ));
        }
        if a.skill.tier > 0 && a.traveling(a.t) {
            let i = usize::from(a.t - DASH_START);
            a.path[i] = self.feet(0.);
            a.path[i + 1] = origin;
            let from = a.path[i].xz();
            for m in mobs
                .iter()
                .filter(|m| m.hp > 0 && m.home.is_none_or(|h| h.evading == 0) && !m.elite())
            {
                let dy = m.pos.y - origin.y;
                if dy + 1.75 > d.low
                    && dy + 0.05 < d.high
                    && in_line(m.pos.xz() - from, origin.xz() - from, PATH_HALF_WIDTH)
                    && !a.hits.contains_key(&m.id())
                    && melee_clear(Some(slide), origin, m)
                {
                    a.hits.insert(m.id(), Contact::Path);
                    if a.hits.len() == 1 {
                        self.apply_self_hit_feedback(&a, false);
                    }
                }
            }
        }
        if active {
            for m in mobs {
                let delta = m.pos - origin;
                if let Some(Contact::Strike) =
                    a.strike_if(m, delta, face, || melee_clear(Some(slide), origin, m))
                    && a.hits.len() == 1
                {
                    self.apply_self_hit_feedback(&a, false);
                }
            }
        }
        a.advance();
        self.combat.swing = (a.t < d.length).then_some(a);
    }
}

#[cfg(test)]
mod test_support;
