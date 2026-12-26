use super::*;
use crate::{
    character::{Character, CharacterId, WeaponId},
    enemy::Demon,
    input::{Actions, InputQueue, PlayerCommand},
    scene::Arenas,
};
use bevy::prelude::{Vec2, default};

// Observe each fixed pose twice to exercise both replayed frames and hit stop.
fn trace(ticks: u64, guards: &[f32], mut input: impl FnMut(u64, &mut Actions)) -> Vec<(u64, Cue)> {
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
