//! Presentation-only interpolation for combat animations. Never fed back into
//! authoritative state, prediction, collision, or serialization.
use crate::{archery, combat::Strike, movement::Hero};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct RainActionPose {
    pub slot: u8,
    pub index: u8,
    pub duration: u8,
    pub air: bool,
    pub age: f32,
    pub dir: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RainFlightPose {
    pub start: u64,
    pub pos: Vec3,
    pub age: f32,
    pub extended: bool,
    pub radius: f32,
}

impl RainFlightPose {
    pub(crate) fn returning(self) -> f32 {
        if self.extended { 112. } else { 94. }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RainPose {
    pub action: Option<RainActionPose>,
    pub flight: Option<RainFlightPose>,
    pub mist: Option<(Vec3, f32)>,
    pub guard: u8,
    pub glide: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BowDrawPose {
    pub kind: Strike,
    pub start: u64,
    pub tier: usize,
    pub segment: u8,
    pub fired: bool,
    pub at: Option<u8>,
    pub full: bool,
    pub duration: u8,
}

impl BowDrawPose {
    pub(crate) fn full_at(self) -> u8 {
        archery::full_at(self.tier)
    }

    pub(crate) fn age(self, tick: f64) -> f32 {
        (tick - self.start as f64).clamp(0., 255.) as f32
    }

    pub(crate) fn charge(self, age: f32) -> f32 {
        ((age - 8.).max(0.) / f32::from(self.full_at() - 8)).min(1.)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BowPose {
    pub draw: Option<BowDrawPose>,
    pub direction: Vec3,
    pub last_shot: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CombatPose {
    pub tick: f64,
    pub rain: Option<RainPose>,
    pub bow: Option<BowPose>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PoseSpan {
    pub a_tick: u64,
    pub b_tick: u64,
    pub a_hand: Vec3,
    pub b_hand: Vec3,
    pub hand: Vec3,
    pub t: f32,
}

impl CombatPose {
    pub(crate) fn from_hero(hero: &Hero) -> Self {
        let rain = hero.combat.rain.as_deref().map(|r| RainPose {
            action: r.action.map(|a| RainActionPose {
                slot: a.slot,
                index: a.index,
                duration: a.duration,
                air: a.air,
                age: f32::from(a.age),
                dir: a.dir,
            }),
            flight: r.flight.as_ref().map(|f| RainFlightPose {
                start: f.start,
                pos: f.pos,
                age: f32::from(f.age),
                extended: f.extended,
                radius: f.radius,
            }),
            mist: r.mist.map(|(pos, ttl)| (pos, f32::from(ttl))),
            guard: r.guard,
            glide: r.glide() && !hero.grounded,
        });
        let bow = hero.combat.bow.as_deref().map(|b| BowPose {
            draw: b.draw.map(|d| BowDrawPose {
                kind: d.kind,
                start: d.start,
                tier: d.tier,
                segment: d.segment,
                fired: d.fired,
                at: d.at,
                full: d.full,
                duration: d.duration(),
            }),
            direction: b.direction,
            last_shot: b.last_shot,
        });
        Self {
            tick: hero.combat.tick as f64,
            rain,
            bow,
        }
    }

    pub(crate) fn interpolate(a: Self, b: Self, s: PoseSpan) -> Self {
        if s.b_tick <= s.a_tick {
            return if s.t < 1. { a } else { b };
        }
        let span = (s.b_tick - s.a_tick) as f32;
        let time = s.a_tick as f64 + f64::from(span) * f64::from(s.t);
        let tick = a.tick + (b.tick - a.tick) * f64::from(s.t);
        let rain = match (a.rain, b.rain) {
            (Some(ra), Some(rb)) => Some(interpolate_rain(ra, rb, s, span, time)),
            (Some(ra), None) if s.t < 1. => Some(ra),
            (None, Some(rb)) if s.t >= 1. => Some(rb),
            _ => None,
        };
        let bow = match (a.bow, b.bow) {
            (Some(ba), Some(bb)) => Some(interpolate_bow(ba, bb, s.t, tick)),
            (Some(ba), None) if s.t < 1. => Some(ba),
            (None, Some(bb)) if s.t >= 1. => Some(bb),
            _ => None,
        };
        Self { tick, rain, bow }
    }
}

fn interpolate_rain(a: RainPose, b: RainPose, s: PoseSpan, span: f32, time: f64) -> RainPose {
    let flight = match (a.flight, b.flight) {
        (Some(fa), Some(fb)) if fa.start == fb.start => Some(RainFlightPose {
            start: fa.start,
            pos: fa.pos + (fb.pos - fa.pos) * s.t,
            age: fa.age + (fb.age - fa.age) * s.t,
            extended: fa.extended || fb.extended,
            radius: fa.radius + (fb.radius - fa.radius) * s.t,
        }),
        (Some(fa), Some(fb)) => {
            let launch_elapsed = (fb.age - 8.).max(0.);
            let launch_time = s.b_tick as f64 - f64::from(launch_elapsed);
            if time >= launch_time {
                interpolate_flight_start(fb, s, span, time)
            } else {
                interpolate_flight_end(fa, s, span)
            }
        }
        (Some(fa), None) => interpolate_flight_end(fa, s, span),
        (None, Some(fb)) => interpolate_flight_start(fb, s, span, time),
        (None, None) => None,
    };

    let action = match (a.action, b.action) {
        (Some(aa), Some(ab)) => {
            let same = aa.slot == ab.slot
                && aa.index == ab.index
                && aa.duration == ab.duration
                && aa.air == ab.air
                && aa.dir == ab.dir
                && ab.age >= aa.age
                && ab.age - aa.age <= span + 0.5;
            if same {
                Some(RainActionPose {
                    age: aa.age + (ab.age - aa.age) * s.t,
                    ..aa
                })
            } else {
                let b_start = s.b_tick as f64 - f64::from(ab.age);
                if time >= b_start {
                    Some(RainActionPose {
                        age: (time - b_start).max(0.) as f32,
                        ..ab
                    })
                } else {
                    let age = aa.age + span * s.t;
                    (age < f32::from(aa.duration)).then_some(RainActionPose { age, ..aa })
                }
            }
        }
        (None, Some(ab)) => {
            if s.t >= 1. {
                Some(ab)
            } else {
                let b_start = s.b_tick as f64 - f64::from(ab.age);
                (time >= b_start).then_some(RainActionPose {
                    age: (time - b_start).max(0.) as f32,
                    ..ab
                })
            }
        }
        (Some(aa), None) => {
            if s.t >= 1. {
                None
            } else {
                let age = aa.age + span * s.t;
                (age < f32::from(aa.duration)).then_some(RainActionPose { age, ..aa })
            }
        }
        (None, None) => None,
    };

    let mist = match (a.mist, b.mist) {
        (Some((pa, ta)), Some((pb, tb))) if pa == pb && ta >= tb => {
            Some((pa, ta + (tb - ta) * s.t))
        }
        (Some((pa, ta)), Some((pb, tb))) => {
            if s.t >= 1. {
                Some((pb, tb))
            } else {
                let b_start = s.b_tick as f64 - f64::from((60. - tb).max(0.));
                if time >= b_start {
                    Some((pb, (60. - (time - b_start) as f32).clamp(0., 60.)))
                } else {
                    let ttl = ta - span * s.t;
                    (ttl > 0.).then_some((pa, ttl))
                }
            }
        }
        (Some((pa, ta)), None) => {
            if s.t >= 1. {
                None
            } else {
                let ttl = ta - span * s.t;
                (ttl > 0.).then_some((pa, ttl))
            }
        }
        (None, Some((pb, tb))) => {
            if s.t >= 1. {
                Some((pb, tb))
            } else {
                let b_start = s.b_tick as f64 - f64::from((60. - tb).max(0.));
                (time >= b_start).then_some((pb, (60. - (time - b_start) as f32).clamp(0., 60.)))
            }
        }
        (None, None) => None,
    };

    let guard = match (a.guard, b.guard) {
        (ga, gb) if ga > 0 && gb > 0 => {
            if gb <= ga {
                ((f32::from(ga) + (f32::from(gb) - f32::from(ga)) * s.t).round() as u8).max(1)
            } else {
                let b_start = s.b_tick as f64 - f64::from(60u8.saturating_sub(gb));
                if time >= b_start { gb } else { ga }
            }
        }
        (ga, 0) if ga > 0 => {
            if s.t >= 1. {
                0
            } else {
                (f32::from(ga) - span * s.t).max(0.).ceil() as u8
            }
        }
        (0, gb) if gb > 0 => {
            if s.t >= 1. {
                gb
            } else {
                let b_start = s.b_tick as f64 - f64::from(60u8.saturating_sub(gb));
                if time >= b_start {
                    (60. - (time - b_start) as f32).clamp(1., 60.).ceil() as u8
                } else {
                    0
                }
            }
        }
        _ => 0,
    };

    let glide = (if s.t < 1. { a.glide } else { b.glide }) && flight.is_none();

    RainPose {
        action,
        flight,
        mist,
        guard,
        glide,
    }
}

fn interpolate_flight_end(fa: RainFlightPose, s: PoseSpan, span: f32) -> Option<RainFlightPose> {
    let ret = fa.returning();
    if s.t >= 1. || fa.age + span < ret {
        return None;
    }
    let elapsed = span * s.t;
    let age = fa.age + elapsed;
    if age >= ret + 89. {
        return None;
    }
    let ret_delay = (ret - fa.age).max(0.);
    if elapsed < ret_delay {
        return Some(RainFlightPose { age, ..fa });
    }
    let ret_elapsed = elapsed - ret_delay;
    let ret_span = (span - ret_delay).max(1e-3);
    let dist_end = fa.pos.distance(s.b_hand);
    let speed = if dist_end <= 0.4 * ret_span + 1.5 {
        0.4_f32.max(dist_end / ret_span)
    } else {
        0.4
    };
    let step = speed * ret_elapsed;
    if step >= fa.pos.distance(s.hand) {
        None
    } else {
        Some(RainFlightPose {
            pos: fa.pos.move_towards(s.hand, step),
            age,
            ..fa
        })
    }
}

fn interpolate_flight_start(
    fb: RainFlightPose,
    s: PoseSpan,
    span: f32,
    time: f64,
) -> Option<RainFlightPose> {
    if s.t >= 1. {
        return Some(fb);
    }
    let launch_elapsed = (fb.age - 8.).max(0.);
    let launch_time = s.b_tick as f64 - f64::from(launch_elapsed);
    if launch_time < s.a_tick as f64 || time < launch_time {
        return None;
    }
    let launch_t = ((launch_time - s.a_tick as f64) as f32 / span).clamp(0., 1.);
    let launch_hand = s.a_hand.lerp(s.b_hand, launch_t);
    let u = if launch_elapsed <= 0. {
        1.
    } else {
        ((time - launch_time) as f32 / launch_elapsed).clamp(0., 1.)
    };
    Some(RainFlightPose {
        pos: launch_hand.lerp(fb.pos, u),
        age: 8. + (fb.age - 8.) * u,
        ..fb
    })
}

fn interpolate_bow(a: BowPose, b: BowPose, t: f32, tick: f64) -> BowPose {
    let direction = a.direction.lerp(b.direction, t).normalize_or(b.direction);
    let last_shot = if b.last_shot != a.last_shot && tick >= b.last_shot as f64 {
        b.last_shot
    } else {
        a.last_shot
    };
    let draw = match (a.draw, b.draw) {
        (Some(da), Some(db))
            if (da.start, da.kind, da.segment) == (db.start, db.kind, db.segment) =>
        {
            let age = db.age(tick);
            let fired = if t >= 1. || da.fired {
                db.fired
            } else if db.fired {
                db.at.is_some_and(|at| age >= f32::from(at))
            } else {
                false
            };
            let full = if t >= 1. || da.full {
                db.full
            } else if db.full {
                age >= f32::from(db.full_at())
            } else {
                false
            };
            Some(BowDrawPose { fired, full, ..db })
        }
        (Some(da), Some(db)) => {
            if t >= 1. || tick >= db.start as f64 {
                Some(resolve_bow_draw(db, tick, t >= 1.))
            } else {
                (da.age(tick) < f32::from(da.duration)).then_some(da)
            }
        }
        (None, Some(db)) => {
            if t >= 1. {
                Some(db)
            } else {
                (tick >= db.start as f64).then_some(resolve_bow_draw(db, tick, false))
            }
        }
        (Some(da), None) => {
            if t >= 1. {
                None
            } else {
                (da.age(tick) < f32::from(da.duration)).then_some(da)
            }
        }
        (None, None) => None,
    };
    BowPose {
        draw,
        direction,
        last_shot,
    }
}

fn resolve_bow_draw(draw: BowDrawPose, tick: f64, at_end: bool) -> BowDrawPose {
    if at_end {
        return draw;
    }
    let age = draw.age(tick);
    BowDrawPose {
        fired: draw.fired && draw.at.is_some_and(|at| age >= f32::from(at)),
        full: draw.full && age >= f32::from(draw.full_at()),
        ..draw
    }
}
