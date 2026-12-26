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
        Strike::Dash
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
            strike: attack.map(|s| s.started_at),
            hit: attack.filter(|s| s.has_hit()).map(|s| s.started_at),
            enemy,
        };
        let Some(prev) = previous.filter(|p| p.scene == scene && p.placement == now.placement)
        else {
            return now;
        };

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
mod tests {
    use super::*;
    use crate::{
        character::{Character, CharacterId, WeaponId},
        enemy::Demon,
        input::{Actions, InputQueue, PlayerCommand},
        scene::Arenas,
    };
    use bevy::prelude::{Vec2, default};

    // Observe each fixed pose twice to exercise both replayed frames and hit stop.
    fn trace(
        ticks: u64,
        guards: &[f32],
        mut input: impl FnMut(u64, &mut Actions),
    ) -> Vec<(u64, Cue)> {
        let mut app = crate::tests::simulation();
        let actor = CharacterId(1);
        let entity = app
            .world_mut()
            .spawn(Character::swordsman(actor, "隼", WeaponId(1)))
            .id();
        app.finish();
        app.cleanup();
        for _ in 0..6 {
            app.update();
        }
        app.world_mut()
            .resource_mut::<Arenas>()
            .get_mut(default())
            .mobs = guards
            .iter()
            .map(|&z| Demon::new(1.55, z, 96, 240))
            .collect();
        let mut prev = None;
        let mut events = vec![];
        for tick in 0..=ticks {
            if tick > 0 {
                let mut actions = Actions::default();
                input(tick, &mut actions);
                app.world_mut()
                    .resource_mut::<InputQueue>()
                    .submit(PlayerCommand {
                        actor,
                        sequence: tick,
                        actions,
                    });
                app.update();
            }
            let h = app.world().get::<Hero>(entity).unwrap();
            for _ in 0..2 {
                prev = Some(Samples::observe(
                    prev.as_ref(),
                    default(),
                    h,
                    1,
                    false,
                    |c| events.push((tick, c)),
                ));
            }
        }
        events
    }

    #[test]
    fn alternating_foot_plants_follow_run_animation_and_region() {
        let steps = trace(60, &[], |_, a| a.direction = Vec2::X);
        assert_eq!(steps.len(), 4);
        assert!(steps.iter().all(|&(_, c)| c == Cue::StepStone));
        assert_eq!(footstep(Scene::Field(Region::Dunes)), Cue::StepEarth);
        assert_eq!(footstep(Scene::Field(Region::Ridge)), Cue::StepSnow);
        assert_eq!(footstep(Scene::Field(Region::Palace)), Cue::StepStone);
    }

    #[test]
    fn only_successful_jumps_and_one_landing_sound() {
        let events = trace(110, &[], |t, a| a.jump = matches!(t, 1 | 19 | 37 | 39));
        assert_eq!(
            events[..3],
            [(1, Cue::Jump), (19, Cue::DoubleJump), (37, Cue::Flip)]
        );
        assert_eq!(events.len(), 4);
        assert_eq!(events[3].1, Cue::Land);
    }

    #[test]
    fn plunge_replaces_landing_and_heavy_and_rush_match_action_windows() {
        let events = trace(50, &[], |t, a| {
            a.jump = t == 1;
            a.slots[1].pressed = t == 12;
        });
        assert_eq!(events.len(), 2);
        assert_eq!(events[0], (1, Cue::Jump));
        assert_eq!(events[1].1, Cue::Plunge);
        assert!(events[1].0 > 12);
        for (slot, frame, cue) in [(1, 15, Cue::Heavy), (2, 4, Cue::Rush)] {
            let events = trace(45, &[], |t, a| a.slots[slot].pressed = t == 1);
            assert_eq!(events, [(frame + 1, cue)]);
        }
    }

    #[test]
    fn each_ground_and_air_slash_hits_once_without_a_false_takeoff() {
        let events = trace(90, &[0.3], |_, a| a.slots[0].held = true);
        let cues = events.into_iter().map(|(_, c)| c).collect::<Vec<_>>();
        let trio = [
            Cue::Blade,
            Cue::Hit,
            Cue::Return,
            Cue::Hit,
            Cue::Rising,
            Cue::Hit,
        ];
        assert_eq!(cues, trio.repeat(2));
        let sweep = trace(15, &[-0.45, 0.45], |t, a| a.slots[0].pressed = t == 1);
        assert_eq!(sweep, [(8, Cue::Blade), (8, Cue::Hit)]);
    }

    #[test]
    fn hurt_survives_same_tick_healing_and_relocation_resets_history() {
        let mut h = Hero::default();
        let mut cues = vec![];
        let mut prev = None;
        let mut observe = |h: &Hero| {
            prev = Some(Samples::observe(
                prev.as_ref(),
                Scene::Town,
                h,
                1,
                false,
                |c| cues.push(c),
            ));
        };
        observe(&h);
        let hp = h.combat.life;
        h.combat.hurt(5);
        h.combat.life = hp;
        observe(&h);
        observe(&h);
        h.reset_to(Hero::default());
        h.combat.hurt(5);
        h.takeoff = Some((1, 1));
        observe(&h);
        assert_eq!(cues, [Cue::Hurt]);
    }
}
