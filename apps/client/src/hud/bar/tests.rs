use super::*;

#[test]
fn air_and_medicine_cues_keep_the_rebound_keys_and_last_cooldown_tick() {
    let mut settings = Settings::default();
    settings.keys[4] = KeyCode::ShiftLeft;
    settings.keys[5] = KeyCode::KeyU;
    settings.keys[6] = KeyCode::KeyI;
    settings.extra[0] = KeyCode::KeyO;
    let mut hero = Hero::default();
    assert_eq!(caption(0, &settings, &hero, false, 0), "U");
    hero.grounded = false;
    hero.combat.air_count = 2;
    assert_eq!(caption(0, &settings, &hero, true, 0), "U  续 2/3");
    assert_eq!(caption(1, &settings, &hero, false, 0), "I  震地");
    assert_eq!(caption(3, &settings, &hero, false, 0), "L Shift");
    assert_eq!(caption(4, &settings, &hero, false, 9900), "O  ×9900");
    settings.extra.swap(1, 3);
    assert_eq!(caption(PICKUP, &settings, &hero, false, 0), "R");
    assert_eq!(caption(RECALL, &settings, &hero, false, 0), "F");
    assert_eq!(countdown(MEDICINE_TICKS), "3.0s");
    assert_eq!(countdown(crate::combat::COOLDOWN.into()), "0.5s");
    assert_eq!(countdown(1), "0.1s");
    assert_eq!(countdown(0), "");
}

#[test]
fn hud_prioritizes_three_attacks_over_utilities_and_navigation() {
    let mut app = App::new();
    app.add_systems(Startup, |mut cmd: Commands| {
        let ink = Ink {
            body: default(),
            serif: default(),
            dawn: default(),
            size: vec2(1600., 960.),
        };
        spawn(&mut cmd, &ink, &Emblems(default()), &mut Assets::default());
    });
    app.update();
    let world = app.world_mut();
    let mut buttons=world.query_filtered::<(&Node,&Children,Option<&Slot>), Or<(With<Slot>, With<shortcuts::Shortcut>)>>();
    let mut count = 0;
    for (button, children, action) in buttons.iter(world) {
        let (height, size) = match action {
            Some(Slot(0..=2)) => (58, 46),
            Some(_) => (48, 34),
            None => (32, 24),
        };
        assert_eq!(button.height, px(height));
        let icon = children
            .iter()
            .find_map(|child| {
                world
                    .get::<ImageNode>(child)
                    .and_then(|_| world.get::<Node>(child))
            })
            .unwrap();
        assert_eq!((icon.width, icon.height), (px(size), px(size)));
        count += 1;
    }
    assert_eq!(count, 7 + 9); // 回镇 replaces 交互 in the court.
    let mut clickable = world.query_filtered::<&Slot, With<RelativeCursorPosition>>();
    let mut slots: Vec<_> = clickable.iter(world).map(|slot| slot.0).collect();
    slots.sort_unstable();
    assert_eq!(slots, [0, 1, 2, 3, 4, 5, 6]);
}
