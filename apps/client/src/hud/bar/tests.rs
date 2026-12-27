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

fn hud_app(online: bool) -> App {
    let mut app = App::new();
    app.add_systems(Startup, move |mut cmd: Commands| {
        let ink = Ink {
            body: default(),
            serif: default(),
            dawn: default(),
            size: vec2(1600., 960.),
        };
        spawn(
            &mut cmd,
            &ink,
            &Emblems(default()),
            &mut Assets::default(),
            online,
        );
    });
    app
}

#[test]
fn hud_prioritizes_three_attacks_over_utilities_and_navigation() {
    let mut app = hud_app(false);
    app.update();
    let world = app.world_mut();
    let mut buttons=world.query_filtered::<(&Node,&Children,Option<&Slot>), Or<(With<Slot>, With<shortcuts::Shortcut>)>>();
    let mut count = 0;
    for (button, children, action) in buttons.iter(world) {
        let (height, size) = match action {
            Some(Slot(0..=2)) => (46, 36),
            Some(_) => (42, 30),
            None => (44, 32),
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
    assert_eq!(count, 7 + 8);
    let mut clickable = world.query_filtered::<(&Slot, &Rebind), With<RelativeCursorPosition>>();
    let mut slots: Vec<_> = clickable
        .iter(world)
        .map(|(slot, binding)| {
            assert_eq!(binding.0, BINDINGS[slot.0]);
            slot.0
        })
        .collect();
    slots.sort_unstable();
    assert_eq!(slots, [0, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn navigation_stays_in_the_corner_across_scenes() {
    use shortcuts::Shortcut::*;
    for online in [false, true] {
        let mut app = hud_app(online);
        app.init_resource::<crate::waypoints::Travel>()
            .init_resource::<crate::settings::Settings>()
            .add_systems(Update, shortcuts::sync);
        let hero = app
            .world_mut()
            .spawn((
                LocalPlayer,
                Visit::default(),
                Hero::default(),
                crate::inventory::Bag::default(),
            ))
            .id();
        for visit in [Visit::default(), Visit::start(), Visit::default()] {
            *app.world_mut().get_mut::<Visit>(hero).unwrap() = visit;
            app.update();
            let w = app.world_mut();
            let (parent, row, kids) = w
                .query_filtered::<(&ChildOf, &Node, &Children), With<shortcuts::Row>>()
                .single(w)
                .unwrap();
            assert!(w.get::<DisplayArea>(parent.parent()).is_some());
            assert_eq!(row.width, px(layout::dock_width(online)));
            assert_eq!(row.height, px(layout::dock_height(online)));
            assert_eq!(row.right, px(layout::MARGIN));
            assert_eq!(row.bottom, px(layout::BASE));
            let shown: Vec<_> = kids
                .iter()
                .filter(|id| w.get::<Node>(*id).unwrap().display != Display::None)
                .map(|id| *w.get::<shortcuts::Shortcut>(id).unwrap())
                .collect();
            assert!(
                shown
                    == [
                        Character, Skills, Bag, Training, Tasks, Leave, Map, Interact
                    ]
            );
            let bindings: Vec<_> = kids
                .iter()
                .map(|id| w.get::<Rebind>(id).unwrap().0)
                .collect();
            assert_eq!(bindings, [14, 18, 13, 15, 16, 12, 17, 10]);
            let interact = w.get::<Node>(*kids.last().unwrap()).unwrap();
            assert_eq!(interact.position_type == PositionType::Absolute, online);
        }
    }
}
