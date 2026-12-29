//! 听雨。每个角色仅有一个飞行槽，跟随 Hero 代次销毁，不写入角色档案。
//! 客户端回放使用空目标切片，只有权威世界能改变怪物和贡献记录。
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

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Rain {
    pub action: Option<Action>,
    #[serde(skip)]
    radius: f32,
    pub flight: Option<Flight>,
    pub guard: u8,
    pub recast: u8,
    haste: u8,
    held: bool,
    request: Option<(u8, u8)>,
    air_hits: u8,
    #[cfg(all(test, not(headless)))]
    #[serde(skip)]
    pub flight_hits: usize,
    pub mist: Option<(Vec3, u8)>,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Action {
    pub slot: u8,
    pub age: u8,
    pub duration: u8,
    pub index: u8,
    pub air: bool,
    pub dir: Vec2,
    distance: f32,
    reach: f32,
    tier: usize,
    #[serde(skip)]
    stats: Stats,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Flight {
    pub start: u64,
    pub pos: Vec3,
    pub age: u8,
    pub extended: bool,
    pub radius: f32,
    target: Vec3,
    tier: usize,
    air: bool,
    #[serde(skip)]
    stats: Stats,
    #[serde(skip)]
    hits: Vec<MobId>,
}
impl Flight {
    pub fn returning(&self) -> u8 {
        if self.extended { 112 } else { 94 }
    }
    fn pulse(&self) -> bool {
        self.age >= 22 && self.age < self.returning() && (self.age - 22).is_multiple_of(18)
    }
}
impl Rain {
    // Observers only animate the hero. Keep flight identity and every
    // rendered phase, without replaying buffered input or cooldowns.
    #[cfg(any(test, headless))]
    pub(crate) fn pose(&self) -> Self {
        Self {
            action: self.action,
            flight: self.flight.clone(),
            guard: self.guard,
            mist: self.mist,
            held: self.glide(),
            ..default()
        }
    }

    pub fn radius(&self) -> f32 {
        self.radius
    }
    pub fn cancel(&mut self) {
        self.held = false;
        self.request = None;
    }
    pub fn interrupt(&mut self) {
        self.cancel();
        if self.guard == 0
            && self.action.is_some_and(|a| {
                a.age
                    < match a.slot {
                        0 => a.duration / 2,
                        1 => 8,
                        _ => 3,
                    }
            })
        {
            self.action = None;
        }
    }
    pub fn read(&mut self, keys: [SlotInput; 3]) {
        self.held = keys[0].held;
        for (i, k) in keys.iter().enumerate().rev() {
            // read 在 begin 推进动作前运行。掷伞第 14 步起才缓存点按。
            if i == 0 && self.action.is_some_and(|a| a.slot == 1 && a.age < 13) {
                continue;
            }
            if k.pressed && !(i == 1 && self.flight.is_some()) {
                self.request = Some((i as u8, 15));
                break;
            }
        }
    }
    pub fn glide(&self) -> bool {
        self.held && self.flight.is_none() && self.action.is_some_and(|a| a.air && a.slot == 0)
    }
    pub fn speed(&self) -> f32 {
        (if self.action.is_some_and(|a| a.slot == 0) {
            0.65
        } else {
            1.
        }) * if self.haste > 0 { 1.2 } else { 1. }
    }
    pub fn slide(&self) -> Option<Vec2> {
        let a = self.action?;
        (a.slot == 2 && (3..=14).contains(&a.age)).then(|| a.dir * a.distance / 12.)
    }
    pub fn begin(&mut self, c: &mut Combat, air: bool, p: &Progress) {
        self.radius = Strike::Vortex.skill(p).reach;
        self.recast = self.recast.saturating_sub(1);
        self.guard = self.guard.saturating_sub(1);
        self.haste = self.haste.saturating_sub(1);
        if !air {
            self.air_hits = 0;
        }
        let mut next = 0;
        if let Some(a) = &mut self.action {
            a.age += 1;
            if a.slot == 2 && a.age == 15 && a.tier >= 2 {
                self.haste = 45;
            }
            if a.age >= a.duration {
                if a.slot == 0 {
                    next = (a.index + 1) % 3;
                }

                self.action = None;
            }
        }
        let Some((slot, ttl)) = self.request.or(self.held.then_some((0, 1))) else {
            return;
        };
        self.request = ttl.checked_sub(2).map(|t| (slot, t + 1));
        let index = if slot == 0 { next } else { 0 };
        if slot == 1 && (self.flight.is_some() || self.recast > 0) {
            self.request = None;
            return;
        }
        if let Some(a) = self.action {
            let can = match a.slot {
                0 => slot != 0 && a.index < 2 && a.age >= 9,
                1 => slot == 0 && a.age >= 22,
                _ => slot != 2 && a.age >= 15,
            };
            if !can {
                return;
            }
        }
        if (slot == 0 && air && self.air_hits >= 3) || (index == 0 && c.cooldown[slot as usize] > 0)
        {
            return;
        }
        let stats = p.stats();
        let duration = match slot {
            0 => ([13., 14., 18.][index as usize] / stats.attack_speed).ceil() as u8,
            1 => 24,
            _ => 22,
        };
        if slot == 0 && air {
            self.air_hits += 1;
        }
        if index == 0 {
            c.cooldown[slot as usize] = crate::combat::COOLDOWN;
        }
        self.request = None;
        self.action = Some(Action {
            slot,
            age: 0,
            duration,
            index,
            air,
            dir: c.face,
            distance: Strike::Breeze.resolve(p.tier(), stats).distance,
            reach: self.radius,
            tier: p.tier(),
            stats,
        });
    }
}

fn visible(slide: &MoveAndSlide, from: Vec3, to: Vec3) -> bool {
    wall(slide, from, to - from).is_none()
}
struct Hit {
    kind: Strike,
    stats: Stats,
    base: f32,
    scale: f32,
    origin: Vec3,
}
impl Hit {
    fn apply(&self, c: &mut Combat, m: &mut Demon, control: Control) {
        let crit = c.roll(self.stats.crit);
        let damage =
            self.stats
                .scaled_damage(self.base, m.defense(), c.chain, self.scale, 1., crit);
        let before = m.hp;
        m.critical = crit;
        m.hit(self.kind, self.origin, c.face, damage, true);
        c.credit(m, before, self.stats);
        m.limited_control(control);
    }
}
impl Action {
    fn launch(self, feet: Vec3, slide: &MoveAndSlide, tick: u64) -> Option<Flight> {
        let pos = feet + Vec3::Y * 0.9;
        let target = if self.air {
            let d = wall(slide, pos, Vec3::NEG_Y * 30.)?;
            pos + Vec3::Y * (0.84 - d)
        } else {
            let dir = vec3(self.dir.x, 0., self.dir.y);
            pos + dir * wall(slide, pos, dir * 4.8).map_or(4.8, |d| (d - 0.3).max(0.))
        };
        Some(Flight {
            start: tick,
            pos,
            age: 8,
            target,
            extended: false,
            radius: self.reach,
            tier: self.tier,
            stats: self.stats,
            air: self.air,
            hits: vec![],
        })
    }
    fn strike(self, c: &mut Combat, feet: Vec3, mobs: &mut [Demon], slide: &MoveAndSlide) {
        let slide_attack = self.slot == 2;
        let kind = match (slide_attack, self.air) {
            (true, true) => Strike::SkyBreeze,
            (true, false) => Strike::Breeze,
            (false, true) => Strike::SkyInk,
            _ => Strike::Ink,
        };
        let skill = kind.resolve(self.tier, self.stats);
        let last = self.index == 2;
        let base = if slide_attack {
            [11., 12., 14., 15., 17., 18., 20.][self.tier]
        } else {
            [10., 12., if self.tier == 0 { 14. } else { 18. }][self.index as usize]
        };
        let origin = feet + Vec3::Y * 0.9;
        let hit = Hit {
            kind,
            stats: self.stats,
            base,
            scale: if slide_attack { self.stats.dash } else { 1. },
            origin,
        };
        let mut targets = Vec::new();
        for (i, m) in mobs.iter().enumerate() {
            let d = m.pos - feet;
            let near = last && d.xz().length() <= 2.8;
            if m.hp > 0
                && d.y.abs() < if self.air { 4. } else { 1.8 }
                && (near
                    || in_sector(
                        d.xz(),
                        self.dir,
                        skill.reach + if last { 0.2 } else { 0. },
                        skill.degrees,
                    ))
                && visible(slide, origin, m.pos + Vec3::Y * 0.9)
            {
                targets.push((d.length_squared(), m.id(), i, near));
            }
        }
        targets.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, _, i, near) in targets.into_iter().take(if slide_attack {
            usize::MAX
        } else {
            3 + usize::from(self.tier >= 5)
        }) {
            let m = &mut mobs[i];
            let delta = (m.pos - feet).xz();
            let dir = delta.normalize_or(self.dir);
            let pull = if slide_attack {
                dir * 0.9
            } else if self.tier >= 6 {
                (self.dir * delta.dot(self.dir) - delta).clamp_length_max(0.6)
            } else if last && self.tier >= 4 {
                -delta.clamp_length_max(0.5)
            } else if near {
                dir * 0.4
            } else {
                Vec2::ZERO
            };
            hit.apply(
                c,
                m,
                Control {
                    pull,
                    slow: if slide_attack && self.tier > 0 { 45 } else { 0 },
                    interrupt: slide_attack && self.tier >= 4 || last && self.tier >= 3,
                    ..default()
                },
            );
        }
    }
}
impl Flight {
    fn advance(
        &mut self,
        c: &mut Combat,
        hand: Vec3,
        mobs: &mut [Demon],
        slide: &MoveAndSlide,
    ) -> bool {
        self.age += 1;
        if self.age <= 22 {
            self.pos = self.pos.lerp(self.target, 1. / f32::from(23 - self.age));
        }
        if self.age < 22 {
            return true;
        }
        let back = self.age >= self.returning();
        let from = self.pos;
        if back {
            self.pos = self.pos.move_towards(hand, 0.4);
        }
        let pulse = self.pulse();
        if pulse || back || self.tier >= 5 {
            let path = self.pos - from;
            for m in mobs.iter_mut().filter(|m| m.hp > 0) {
                let center = m.pos + Vec3::Y * 0.9;
                let t =
                    ((center - from).dot(path) / path.length_squared().max(0.00001)).clamp(0., 1.);
                let point = from + path * t;
                let d = center - point;
                let radius = if back {
                    if self.tier >= 3 { 0.8 } else { 0.65 }
                } else {
                    self.radius
                };
                if d.y.abs() > 1.8 || d.xz().length() > radius || !visible(slide, point, center) {
                    continue;
                }
                if back {
                    if self.hits.contains(&m.id()) || !visible(slide, hand, center) {
                        continue;
                    }
                    self.hits.push(m.id());
                } else if !pulse {
                    m.control(Control {
                        slow: 6,
                        ..default()
                    });
                    continue;
                }
                let inner = d.xz().length() <= self.radius * 0.5;
                let mut scale = self.stats.wave;
                if !back && inner {
                    scale *= if self.tier >= 2 { 1.1 } else { 1.05 };
                }
                let base = match (back, self.tier > 0) {
                    (true, true) => 16.,
                    (true, false) => 13.,
                    (false, true) => 10.,
                    _ => 8.,
                };
                let pull = if back && self.tier < 6 {
                    Vec2::ZERO
                } else {
                    -d.xz()
                        .clamp_length_max(if self.tier >= 2 { 0.85 } else { 0.55 })
                };
                Hit {
                    kind: if self.air {
                        Strike::SkyVortex
                    } else {
                        Strike::Vortex
                    },
                    base,
                    stats: self.stats,
                    scale,
                    origin: point,
                }
                .apply(
                    c,
                    m,
                    Control {
                        pull,
                        slow: if self.tier >= 5 && !back { 18 } else { 0 },
                        weaken: if self.tier >= 4 && matches!(self.age, 40 | 76) {
                            90
                        } else {
                            0
                        },
                        ..default()
                    },
                );
            }
        }
        !(back && (self.pos.distance(hand) < 0.001 || self.age >= self.returning() + 89))
    }
}
pub fn step(h: &mut Hero, mobs: &mut [Demon], slide: &MoveAndSlide) {
    let Some(mut r) = h.combat.rain.take() else {
        return;
    };
    let feet = h.feet(1.);
    let hand = feet + Vec3::Y * 0.9;
    let c = &mut h.combat;
    if let Some(f) = &mut r.flight
        && !f.advance(c, hand, mobs, slide)
    {
        if f.tier >= 6 && f.pos.distance(hand) < 0.001 {
            r.guard = 60;
        }
        r.flight = None;
    }
    #[cfg(all(test, not(headless)))]
    {
        r.flight_hits = c.damage_log.len();
    }
    if let Some(a) = r.action {
        match (a.slot, a.age) {
            (1, 8) => {
                r.flight = a.launch(feet, slide, c.tick);
                if r.flight.is_some() {
                    r.recast = 98;
                } else {
                    c.cooldown[1] = 0;
                    r.action = None;
                }
            }
            (2, 3) => {
                if a.tier >= 3
                    && let Some(f) = &mut r.flight
                    && (22..94).contains(&f.age)
                    && !f.extended
                    && (f.pos - hand).xz().normalize_or_zero().dot(a.dir)
                        >= std::f32::consts::FRAC_1_SQRT_2
                {
                    f.extended = true;
                    r.recast += 18;
                }
                if a.tier >= 5 {
                    r.mist = Some((hand, 60));
                }
                a.strike(c, feet, mobs, slide);
            }
            (0, t) if t == a.duration / 2 => a.strike(c, feet, mobs, slide),
            _ => {}
        }
    }
    if let Some((point, t)) = r.mist {
        for m in mobs
            .iter_mut()
            .filter(|m| m.hp > 0 && (m.pos + Vec3::Y * 0.9).distance(point) <= 2.)
        {
            if visible(slide, point, m.pos + Vec3::Y * 0.9) {
                m.control(Control {
                    slow: 20,
                    ..default()
                });
            }
        }
        r.mist = (t > 1).then_some((point, t - 1));
    }
    c.rain = Some(r);
}
