//! Read confirmed simulation changes once, even across hit stop or extra render frames.
use super::{Cue, Hero, Region, Scene};
use crate::{
    archery::Bow,
    combat::{Combat, Strike},
    rain::Flight,
};

pub(super) struct Samples {
    scene: Scene,
    placement: u64,
    level: u16,
    invulnerable: u8,
    step: u32,
    takeoff: Option<(u64, u8)>,
    landing: u8,
    pub(super) draw: Option<u64>,
    full: bool,
    shot: u64,
    flower: bool,
    flight: Option<FlightSample>,
    chain: u16,
    strike: Option<u64>,
    hit: Option<u64>,
    enemy: bool,
}

fn footstep(scene: Scene) -> Cue {
    use Region::*;
    match scene {
        Scene::Field(Frost | Lake | Ridge) => Cue::StepSnow,
        Scene::Field(Chama | Pine | Reed | Dunes | Canyon) => Cue::StepEarth,
        Scene::Field(Gorge | Mine | Sun | Palace | Skyway | Stars | Tombs | Citadel | Empyrean)
        | Scene::Town
        | Scene::Chixia
        | Scene::Beiming
        | Scene::Tianque
        | Scene::Court(_)
        | Scene::Trial(..) => Cue::StepStone,
    }
}

// 位移技能同样累加步幅，滑行时没有交替落脚。走射和普通移动仍保留脚步。
fn walking(c: &Combat) -> bool {
    c.swing.is_none()
        && c.bow.as_ref().is_none_or(|b| b.retreat(c.tick).is_none())
        && c.rain.as_ref().is_none_or(|r| r.slide().is_none())
        && c.silk.as_ref().is_none_or(|s| s.slide().is_none())
}

// 挥剑、挥伞和针线动作同一时刻只能有一个。飞伞和箭矢则可在下一招期间命中。
fn action(c: &Combat) -> Option<(u64, Cue)> {
    if let Some(s) = &c.swing {
        let frame = s.frame();
        // 低帧率可能越过整个有效窗口，收势时仍补一次。
        if !s.active(frame) && !s.traveling(frame) && frame < s.kind.data().end {
            return None;
        }
        let cue = match s.kind {
            Strike::Light => Cue::Blade,
            Strike::Return => Cue::Return,
            Strike::Rising => Cue::Rising,
            Strike::Air1 => Cue::AirBlade,
            Strike::Air2 => Cue::AirReturn,
            Strike::Air3 => Cue::AirFinish,
            Strike::Heavy => Cue::Heavy,
            Strike::Plunge => Cue::Plunge,
            Strike::Dash => Cue::Rush,
            _ => return None,
        };
        return Some((s.started_at, cue));
    }
    let (age, at, cue) = if let Some(r) = &c.rain {
        let a = r.action?;
        match a.slot {
            0 => {
                let cue = if r.flight.is_some() {
                    Cue::Ink
                } else if a.index == 2 {
                    Cue::Unfurl
                } else {
                    Cue::Canopy
                };
                (a.age, a.duration / 2, cue)
            }
            2 => (a.age, 3, Cue::Breeze),
            _ => return None, // 掷伞只在成功生成飞伞时发声。
        }
    } else {
        let a = c.silk.as_ref()?.action?;
        match a.slot {
            0 => {
                let cue = match a.index {
                    0 => Cue::Needle,
                    1 => Cue::NeedleBack,
                    _ => Cue::NeedleLast,
                };
                (a.age, a.duration / 2, cue)
            }
            1 => (a.age, 3, Cue::Weave),
            2 => (a.age, 7, Cue::Cinch),
            _ => return None,
        }
    };
    (age >= at).then_some((c.tick.saturating_sub(u64::from(age)), cue))
}

fn release(bow: &Bow) -> Cue {
    match bow.draw.filter(|d| d.fired) {
        Some(d) if d.kind.slot() == 1 && d.full => Cue::FullPierce,
        Some(d) if d.kind.slot() == 1 => Cue::Pierce,
        Some(d) if d.kind.slot() == 2 => Cue::Retreat,
        _ => Cue::BowLoose,
    }
}

struct FlightSample {
    start: u64,
    pulses: u8,
    extended: bool,
}

impl From<&Flight> for FlightSample {
    fn from(f: &Flight) -> Self {
        // 与 rain::Flight::pulse 一致。跳帧时只补最近一次，回程不再切割。
        let age = f.age.min(f.returning() - 1);
        let pulses = if age < 22 { 0 } else { 1 + (age - 22) / 18 };
        Self {
            start: f.start,
            pulses,
            extended: f.extended,
        }
    }
}

impl FlightSample {
    fn advance(&mut self, old: Option<&Self>, emit: &mut impl FnMut(Cue)) {
        if old.is_none() {
            emit(Cue::Cast);
        }
        if self.extended && old.is_none_or(|old| !old.extended) {
            emit(Cue::Extend);
        }
        if self.pulses > old.map_or(0, |old| old.pulses) {
            emit(Cue::Spin);
        }
        // 快照校正可能暂时回到上一个切割窗口。
        if let Some(old) = old {
            self.pulses = self.pulses.max(old.pulses);
            self.extended |= old.extended;
        }
    }
}

impl Samples {
    pub(super) fn observe(
        previous: Option<&Self>,
        scene: Scene,
        h: &Hero,
        level: u16,
        enemy: bool,
        mut emit: impl FnMut(Cue),
    ) -> Self {
        let c = &h.combat;
        let attack = action(c);
        let contact = c.swing.as_ref().filter(|s| s.has_hit());
        let draw = c
            .bow
            .as_ref()
            .and_then(|b| b.draw)
            .filter(|d| d.kind.slot() == 1 && !d.fired);
        let mut now = Self {
            scene,
            placement: h.placement,
            level,
            // A kill can heal damage in the same tick. Only a successful hurt
            // starts invulnerability, including when the hit was fatal.
            invulnerable: h.combat.invulnerable,
            // Run samples 12 frames per metre. The feet plant at frames 0 and 14.
            step: (h.stride_at(1.) * 12. / 14.) as u32,
            takeoff: h.takeoff,
            landing: h.landing,
            draw: draw.map(|d| d.start),
            full: draw.is_some_and(|d| d.full),
            shot: c.bow.as_ref().map_or(0, |b| b.last_shot),
            flower: c.silk.as_ref().is_some_and(|s| s.flower.is_some()),
            flight: c
                .rain
                .as_ref()
                .and_then(|r| r.flight.as_ref())
                .map(FlightSample::from),
            chain: c.chain,
            strike: attack.map(|(start, _)| start),
            hit: contact.map(|s| s.started_at),
            enemy,
        };
        let Some(prev) = previous.filter(|p| p.scene == scene && p.placement == now.placement)
        else {
            return now;
        };

        if now.draw.is_some() && now.draw != prev.draw {
            emit(Cue::BowDraw);
        }
        if now.full && (!prev.full || now.draw != prev.draw) {
            emit(Cue::BowFull);
        }
        if now.shot > prev.shot
            && let Some(bow) = &c.bow
        {
            emit(release(bow));
        }
        // 旋伞延长和切割可以同帧发生，也可与指诀、滑步并行。
        if let Some(f) = &mut now.flight {
            let old = prev.flight.as_ref().filter(|old| old.start == f.start);
            f.advance(old, &mut emit);
        } else if prev.flight.is_some() && c.life > 0 && c.rain.is_some() {
            emit(Cue::Catch);
        }
        if let Some((start, cue)) = attack
            && Some(start) > prev.strike
        {
            emit(cue);
        }
        if let Some(s) = contact
            && now.hit > prev.hit
        {
            emit(match s.kind {
                Strike::Heavy | Strike::Plunge => Cue::HeavyHit,
                _ => Cue::Hit,
            });
        }
        // 连击数只在实际伤害结算时增加，多目标同一步共用一次命中声。
        if now.chain > prev.chain {
            if c.bow.is_some() {
                emit(Cue::BowHit);
            } else if c.rain.is_some() {
                emit(Cue::RainHit);
            } else if c.silk.is_some() {
                emit(Cue::Stitch);
            }
        }
        if now.flower && !prev.flower {
            emit(Cue::Clasp);
        }
        // 短暂回退到起手帧再重演时，保留已经听过的招式与命中。
        now.strike = now.strike.max(prev.strike);
        now.hit = now.hit.max(prev.hit);
        now.shot = now.shot.max(prev.shot);
        if now.invulnerable > prev.invulnerable {
            emit(Cue::Hurt);
        }
        if level > prev.level {
            emit(Cue::Level);
        }
        if enemy && !prev.enemy {
            emit(Cue::Enemy);
        }

        if now.takeoff != prev.takeoff
            && let Some((_, stage)) = now.takeoff
        {
            emit(match stage {
                1 => Cue::Jump,
                2 => Cue::DoubleJump,
                _ => Cue::Flip,
            });
        } else if now.landing > prev.landing {
            if !matches!(attack, Some((_, Cue::Plunge))) {
                emit(Cue::Land);
            }
        } else if h.running() && now.step > prev.step && h.landing == 0 && walking(c) {
            emit(footstep(scene));
        }
        now
    }
}

#[cfg(test)]
mod tests;
