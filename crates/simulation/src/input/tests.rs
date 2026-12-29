use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

fn client() -> (App, Entity, Entity) {
    let mut app = crate::tests::simulation();
    app.add_plugins(LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(Halt(false));
    let window = app
        .world_mut()
        .spawn(Window {
            focused: true,
            ..default()
        })
        .id();
    let actor = app.world().resource_entity::<LocalPlayer>().unwrap();
    let region = crate::scene::Region::Chama;
    app.world_mut().entity_mut(actor).insert((
        Visit {
            scene: crate::scene::Scene::Field(region),
            ..default()
        },
        Hero::field(region, vec2(0., 13.)),
    ));
    app.world_mut()
        .resource_mut::<Arenas>()
        .get_mut(crate::scene::Scene::Field(region));
    app.finish();
    app.cleanup();
    for _ in 0..6 {
        app.update();
    }
    (app, actor, window)
}

fn press(app: &mut App, key: Option<KeyCode>) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    if let Some(key) = key {
        keys.press(key);
    }
    app.update();
}

#[test]
fn remapped_hotkey_and_pointer_share_takeover_and_focus_gates() {
    use KeyCode::*;
    let (mut app, actor, window) = client();
    app.world_mut().resource_mut::<Settings>().extra[11] = KeyO;
    press(&mut app, Some(KeyH));
    assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
    press(&mut app, Some(KeyO));
    assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
    press(&mut app, Some(KeyJ));
    let h = app.world().get::<Hero>(actor).unwrap();
    assert!(h.combat.tick > tick && h.combat.swing.is_none());
    assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    app.update();
    assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
    press(&mut app, Some(KeyJ));
    assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
    let started = app
        .world()
        .get::<Hero>(actor)
        .unwrap()
        .combat
        .swing
        .as_ref()
        .unwrap()
        .started_at;
    for enabled in [true, false] {
        app.world_mut().resource_mut::<Controls>().toggle();
        press(&mut app, None);
        assert_eq!(app.world().get::<Pilot>(actor).unwrap().enabled(), enabled);
        assert_eq!(
            app.world()
                .get::<Hero>(actor)
                .unwrap()
                .combat
                .swing
                .as_ref()
                .unwrap()
                .started_at,
            started
        );
    }
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
    app.world_mut().resource_mut::<Controls>().toggle();
    press(&mut app, Some(KeyO));
    assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
    assert_eq!(app.world().get::<Hero>(actor).unwrap().combat.tick, tick);
}

#[test]
fn automatic_commands_use_the_actor_watermark_and_never_displace_manual_edges() {
    let a = CharacterId(1);
    let b = CharacterId(2);
    let mut queue = InputQueue::default();
    let cursor = InputCursor(71);
    let jump = Actions {
        jump: true,
        ..default()
    };
    queue.submit_auto(a, &cursor, jump);
    queue.submit_auto(b, &cursor, jump);
    queue.submit_auto(b, &cursor, Actions::default());
    queue.submit(PlayerCommand {
        actor: a,
        sequence: 72,
        actions: Actions::default(),
    });
    queue.submit_auto(a, &cursor, jump);
    assert_eq!(queue.automatic.len(), 1);
    let only = &queue.automatic[0];
    assert_eq!(
        (only.actor, only.sequence, only.actions.jump),
        (b, 72, false)
    );
    assert_eq!(queue.pending.len(), 1);
    queue.paused = true;
    queue.clear();
    queue.submit_auto(a, &cursor, jump);
    assert!(queue.automatic.is_empty());
}

#[test]
fn wake_up_stops_auto_even_when_the_monotonic_clock_excludes_sleep() {
    let (mut app, actor, _) = client();
    press(&mut app, Some(KeyCode::KeyH));
    let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
    let now = app.world().resource::<Time<Real>>().last_update().unwrap();
    app.insert_resource(TimeUpdateStrategy::ManualInstant(
        now + Duration::from_millis(17),
    ));
    app.insert_resource(crate::pacing::WakeGuard(Some(
        web_time::SystemTime::now() - Duration::from_secs(600),
    )));
    press(&mut app, None);
    assert_eq!(
        app.world().resource::<Time<Real>>().delta(),
        Duration::from_millis(17)
    );
    assert_eq!(
        app.world().resource::<Time<Virtual>>().delta(),
        Duration::ZERO
    );
    assert_eq!(app.world().get::<Hero>(actor).unwrap().combat.tick, tick);
    assert!(app.world().resource::<Halt>().0);
    assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
}

#[test]
fn sleeping_for_two_seconds_discards_catchup_and_requires_deliberate_restart() {
    let (mut app, actor, _) = client();
    press(&mut app, Some(KeyCode::KeyH));
    let tick = app.world().get::<Hero>(actor).unwrap().combat.tick;
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(2)));
    press(&mut app, None);
    assert!(app.world().resource::<Halt>().0);
    assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
    assert_eq!(
        app.world().resource::<Time<Virtual>>().delta(),
        Duration::ZERO
    );
    let dt = app.world().resource::<Time<Fixed>>().timestep();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(dt));
    press(&mut app, Some(KeyCode::KeyD));
    press(&mut app, Some(KeyCode::KeyH));
    assert_eq!(app.world().get::<Hero>(actor).unwrap().combat.tick, tick);
    assert!(!app.world().resource::<Halt>().0);
    assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
    press(&mut app, None);
    press(&mut app, Some(KeyCode::KeyH));
    assert!(app.world().get::<Pilot>(actor).unwrap().enabled());
}

#[test]
fn enter_and_numpad_enter_acknowledge_halt_without_restarting_pilot() {
    for key in [KeyCode::Enter, KeyCode::NumpadEnter] {
        let (mut app, actor, _) = client();
        press(&mut app, Some(KeyCode::KeyH));
        app.world_mut().resource_mut::<Halt>().0 = true;
        app.world_mut().get_mut::<Pilot>(actor).unwrap().stop("暂停");
        press(&mut app, Some(key));
        assert!(!app.world().resource::<Halt>().0);
        assert!(!app.world().get::<Pilot>(actor).unwrap().enabled());
    }
}

#[test]
fn hud_capture_follows_remaps_and_releases_only_after_both_inputs_lift() {
    let mut k = Keyboard::default();
    let mut prefs = Settings::default();
    prefs.keys.swap(5, 6);
    let mut keys = ButtonInput::default();
    let start = k.sample(&keys, &prefs, None, Some(1));
    assert!(start.slots[1].pressed && start.slots[1].held);
    assert!(!k.sample(&keys, &prefs, None, Some(1)).slots[1].pressed);
    keys.press(KeyCode::KeyJ);
    assert!(!k.sample(&keys, &prefs, None, Some(1)).slots[1].pressed);
    keys.clear();
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 0);
    keys.release(KeyCode::KeyJ);
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 2);
    keys.clear();
    k.sample(&keys, &prefs, None, Some(1));
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 2);
    assert_eq!(k.sample(&keys, &prefs, None, None).released, 0);
    assert!(k.sample(&keys, &prefs, Some(prefs.keys[4]), None).jump);
    assert!(k.sample(&keys, &prefs, Some(prefs.extra[0]), None).medicine);
}

#[test]
fn gamepad_sample_drives_movement_combat_slots_jump_and_interact() {
    let mut k = Keyboard::default();
    let prefs = Settings::default();
    let keys = ButtonInput::default();
    let aim = vec2(0.6, -0.8);
    let actions = k.sample_with_pad(
        &keys,
        PadSample {
            direction: aim,
            slots_pressed: [true, false, false],
            slots_just_pressed: [true, false, false],
            jump: true,
            interact: true,
            ..default()
        },
        &prefs,
        None,
        None,
    );
    assert!(actions.direction.abs_diff_eq(aim, 1e-5));
    assert!(actions.jump);
    assert_eq!(actions.travel, Some(Travel::Interact));
    assert!(actions.slots[0].pressed && actions.slots[0].held);
    let released = k.sample_with_pad(
        &keys,
        PadSample {
            slots_just_released: [true, false, false],
            ..default()
        },
        &prefs,
        None,
        None,
    );
    assert_eq!(released.released, 1);
}

