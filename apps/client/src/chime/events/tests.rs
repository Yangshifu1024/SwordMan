use super::*;
use crate::{
    character::{Character, CharacterId, School, WeaponId},
    enemy::Demon,
    input::{Actions, InputQueue, PlayerCommand},
    progression::Progress,
    scene::Arenas,
};
use bevy::prelude::{Vec2, default};

// Observe each fixed pose twice to exercise both replayed frames and hit stop.
fn trace(ticks: u64, guards: &[f32], input: impl FnMut(u64, &mut Actions)) -> Vec<(u64, Cue)> {
    let mobs = guards
        .iter()
        .map(|&z| Demon::new(1.55, z, 96, 240))
        .collect();
    trace_as(School::Swordsman, 1, ticks, mobs, input)
}

fn trace_as(
    school: School,
    level: u16,
    ticks: u64,
    mobs: Vec<Demon>,
    mut input: impl FnMut(u64, &mut Actions),
) -> Vec<(u64, Cue)> {
    let mut app = crate::tests::simulation();
    let actor = CharacterId(1);
    let entity = app
        .world_mut()
        .spawn((
            Character::new(school, actor, "隼", WeaponId(1)),
            Progress {
                school,
                level,
                ..default()
            },
        ))
        .id();
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    app.world_mut()
        .resource_mut::<Arenas>()
        .get_mut(default())
        .mobs = mobs;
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
                level,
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
    let combo = [
        Cue::Blade,
        Cue::Hit,
        Cue::Return,
        Cue::Hit,
        Cue::Rising,
        Cue::Hit,
        Cue::AirBlade,
        Cue::Hit,
        Cue::AirReturn,
        Cue::Hit,
        Cue::AirFinish,
        Cue::Hit,
    ];
    assert_eq!(cues, combo);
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

#[test]
fn heavy_contact_has_weight_only_on_a_confirmed_hit() {
    let sweep = trace(35, &[-0.45, 0.45], |t, a| a.slots[1].pressed = t == 1);
    assert_eq!(sweep, [(16, Cue::Heavy), (16, Cue::HeavyHit)]);
}

#[test]
fn bow_distinguishes_volley_charge_retreat_and_cancel() {
    use Cue::*;
    let volley = trace_as(
        School::Archer,
        1,
        20,
        vec![
            Demon::new(5., 0.2, 200, 240),
            Demon::new(5., -0.2, 200, 240),
        ],
        |t, a| a.slots[0].pressed = t == 1,
    );
    assert_eq!(volley, [(6, BowLoose), (16, BowHit)]);
    let charge = |release, retreat, cancel| {
        trace_as(School::Archer, 1, 65, vec![], |t, a| {
            a.slots[1].pressed = t == 1;
            a.slots[1].held = t < release;
            a.released = if t == release { 2 } else { 0 };
            a.slots[2].pressed = t == retreat;
            a.cancel = t == cancel;
        })
    };
    assert_eq!(charge(5, 0, 0), [(1, BowDraw), (9, Pierce)]);
    assert_eq!(
        charge(42, 0, 0),
        [(1, BowDraw), (37, BowFull), (42, FullPierce)]
    );
    assert_eq!(
        charge(99, 0, 0),
        [(1, BowDraw), (37, BowFull), (61, FullPierce)]
    );
    assert_eq!(charge(25, 12, 0), [(1, BowDraw), (15, Retreat)]);
    assert_eq!(charge(25, 0, 12), [(1, BowDraw)]);
}

#[test]
fn umbrella_held_and_detached_actions_have_their_own_timing() {
    use Cue::*;
    let combo = trace_as(School::Umbrella, 1, 44, vec![], |_, a| {
        a.slots[0].held = true
    });
    assert_eq!(combo, [(7, Canopy), (21, Canopy), (37, Unfurl)]);
    let flight = trace_as(School::Umbrella, 1, 110, vec![], |t, a| {
        a.slots[1].pressed = t == 1;
        a.slots[0].pressed = t == 23;
    });
    assert_eq!(
        flight,
        [
            (9, Cast),
            (23, Spin),
            (29, Ink),
            (41, Spin),
            (59, Spin),
            (77, Spin),
            (106, Catch)
        ]
    );
}

#[test]
fn concurrent_breeze_extension_and_spin_include_one_multi_target_contact() {
    use Cue::*;
    let events = trace_as(
        School::Umbrella,
        90,
        130,
        vec![
            Demon::new(4.8, -0.2, 24000, 255),
            Demon::new(4.8, 0.2, 24000, 255),
        ],
        |t, a| {
            a.slots[1].pressed = t == 1;
            a.slots[2].pressed = t == 38;
        },
    );
    assert_eq!(
        events
            .iter()
            .filter(|(t, _)| *t == 41)
            .map(|e| e.1)
            .collect::<Vec<_>>(),
        [Extend, Spin, Breeze, RainHit]
    );
    assert_eq!(events.iter().filter(|e| e.1 == Spin).count(), 5);
    assert_eq!(events.iter().filter(|e| e.1 == Catch).count(), 1);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e.1, Blade | Return | Rush | BowFull | StepStone))
    );
}

#[test]
fn needle_and_thread_distinguish_misses_contact_and_confirmed_flower() {
    use Cue::*;
    let stitch = |mobs, weave| {
        trace_as(School::Embroiderer, 1, 80, mobs, |t, a| {
            a.slots[0].held = t <= 40;
            if weave && t == 43 {
                a.direction = Vec2::ONE;
                a.slots[1].pressed = true;
            }
            a.slots[2].pressed = t == if weave { 59 } else { 43 };
        })
    };
    assert_eq!(
        stitch(vec![], false),
        [(7, Needle), (19, NeedleBack), (34, NeedleLast)]
    );
    let straight = stitch(crate::demo::thread_targets(), false);
    assert_eq!(
        straight,
        [
            (7, Needle),
            (7, Stitch),
            (19, NeedleBack),
            (19, Stitch),
            (34, NeedleLast),
            (34, Stitch),
            (50, Cinch),
            (50, Stitch)
        ]
    );
    let crossed = stitch(crate::demo::thread_targets(), true);
    assert_eq!(
        &crossed[6..],
        &[
            (46, Weave),
            (58, Stitch),
            (66, Cinch),
            (66, Stitch),
            (66, Clasp)
        ]
    );
}

#[test]
fn walking_volley_keeps_ordinary_footfalls() {
    let events = trace_as(School::Archer, 1, 40, vec![], |_, a| {
        a.slots[0].held = true;
        a.direction = Vec2::X;
    });
    assert!(events.iter().any(|e| e.1 == Cue::StepStone));
    assert!(events.iter().any(|e| e.1 == Cue::BowLoose));
    assert!(!events.iter().any(|e| e.1 == Cue::BowHit));
}

#[test]
fn spin_skips_stale_pulses_and_does_not_repeat_on_correction() {
    let mut cues = vec![];
    let mut previous = None;
    for (pulses, extended) in [(0, false), (3, true), (2, false), (3, true), (4, true)] {
        let mut sample = FlightSample {
            start: 8,
            pulses,
            extended,
        };
        sample.advance(previous.as_ref(), &mut |cue| cues.push(cue));
        previous = Some(sample);
    }
    assert_eq!(cues, [Cue::Cast, Cue::Extend, Cue::Spin, Cue::Spin]);
}
