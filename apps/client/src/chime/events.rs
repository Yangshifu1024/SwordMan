//! Read confirmed simulation changes once, even across hit stop or extra render frames.
use super::{Cue, Hero, Region, Scene};
use crate::combat::Strike;

pub(super) struct Samples {
    scene: Scene,
    placement: u64,
    level: u16,
    invulnerable: u8,
    step: u32,
    takeoff: Option<(u64, u8)>,
    landing: u8,
    bow: (Option<u64>, bool, u64, u16),
    silk: Option<(u64, u8, bool)>,
    rain: Option<(u64, u8, bool)>,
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

fn swing(kind: Strike) -> Cue {
    match kind {
        Strike::Light | Strike::Air1 => Cue::Blade,
        Strike::Return | Strike::Air2 => Cue::Return,
        Strike::Rising | Strike::Air3 => Cue::Rising,
        Strike::Heavy => Cue::Heavy,
        Strike::Plunge => Cue::Plunge,
        Strike::Needle
        | Strike::SkyNeedle
        | Strike::Cinch
        | Strike::SkyCinch
        | Strike::Weave
        | Strike::SkyWeave
        | Strike::Ink
        | Strike::SkyInk
        | Strike::Vortex
        | Strike::SkyVortex
        | Strike::Breeze
        | Strike::SkyBreeze
        | Strike::Dash
        | Strike::Volley
        | Strike::SkyVolley
        | Strike::Retreat
        | Strike::SkyRetreat
        | Strike::Pierce
        | Strike::SkyPierce => Cue::Rush,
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
        let attack = h.combat.swing.as_ref().filter(|s| {
            let frame = s.frame();
            // A slow render frame may have skipped the entire active window.
            s.active(frame) || s.traveling(frame) || frame >= s.kind.data().end
        });
        let now = Self {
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
            bow: h.combat.bow.as_ref().map_or(Default::default(), |b| {
                (
                    b.draw
                        .filter(|d| d.kind.slot() == 1 && !d.fired)
                        .map(|d| d.start),
                    b.draw.is_some_and(|d| d.full && !d.fired),
                    b.last_shot,
                    h.combat.chain,
                )
            }),
            silk: h.combat.silk.as_ref().and_then(|s| {
                let a = s.action?;
                let at = [a.duration / 2, 3, 7][a.slot as usize];
                (a.age >= at).then_some((
                    h.combat.tick.saturating_sub(u64::from(a.age)),
                    a.slot,
                    s.flower.is_some(),
                ))
            }),
            rain: h
                .combat
                .rain
                .as_ref()
                .and_then(|r| r.flight.as_ref())
                .map(|f| {
                    (
                        f.start,
                        if f.age < 22 {
                            0
                        } else {
                            ((f.age - 22) / 18 + 1).min(if f.extended { 5 } else { 4 })
                        },
                        f.extended,
                    )
                }),
            strike: attack.map(|s| s.started_at),
            hit: attack.filter(|s| s.has_hit()).map(|s| s.started_at),
            enemy,
        };
        let Some(prev) = previous.filter(|p| p.scene == scene && p.placement == now.placement)
        else {
            return now;
        };

        if let Some((start, slot, flower)) = now.silk {
            if prev.silk.is_none_or(|(t, _, _)| t != start) {
                emit(match slot {
                    0 => Cue::Needle,
                    1 => Cue::Weave,
                    _ => Cue::Cinch,
                });
            }
            if flower && prev.silk.is_none_or(|(_, _, was_open)| !was_open) {
                emit(Cue::Clasp);
            }
        }
        match (prev.rain, now.rain) {
            (None, Some(_)) => emit(Cue::Rush),
            (Some(_), None) if h.combat.life > 0 => emit(Cue::Return),
            (Some(a), Some(b)) if b.2 && !a.2 => emit(Cue::BowFull),
            (Some(a), Some(b)) if b.1 > a.1 => emit(Cue::Blade),
            _ => {}
        }
        if now.bow.0.is_some() && now.bow.0 != prev.bow.0 {
            emit(Cue::BowDraw);
        }
        if now.bow.1 && !prev.bow.1 {
            emit(Cue::BowFull);
        }
        if now.bow.2 > prev.bow.2 {
            emit(Cue::BowLoose);
        }
        if now.bow.3 > prev.bow.3 {
            emit(Cue::BowHit);
        }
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
            if attack.is_none_or(|s| s.kind != Strike::Plunge) {
                emit(Cue::Land);
            }
        } else if h.running() && now.step > prev.step && h.landing == 0 && h.combat.swing.is_none()
        {
            emit(footstep(scene));
        }
        if let Some(s) = attack
            && now.strike != prev.strike
        {
            emit(swing(s.kind));
        }
        if now.hit.is_some() && now.hit != prev.hit {
            emit(Cue::Hit);
        }
        now
    }
}

#[cfg(test)]
mod tests;
