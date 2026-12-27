use super::*;

#[test]
fn actions_follow_the_scene_and_the_court_entrance() {
    let town = Visit::start();
    let spawn = Hero::in_town(crate::town::SPAWN);
    assert_eq!(Interact.name(&town, &spawn), "交互");
    let hero = Hero::in_town(crate::town::COURT);
    assert_eq!(Interact.name(&town, &hero), "挑战");
    assert!(!Leave.available(&town, false));
    let court = Visit::default();
    assert!(Leave.available(&court, false));
    assert_eq!(Leave.name(&court, &hero), "回镇");
    assert!(!Interact.available(&court, false));
    assert!(!Map.available(&court, false));
    assert!(Map.available(&court, true));
    let field = Visit {
        scene: Scene::Field(crate::scene::Region::Chama),
        ..default()
    };
    for visit in [&town, &field] {
        let enabled: Vec<_> = BUTTONS
            .into_iter()
            .filter(|action| action.available(visit, false))
            .collect();
        assert!(enabled == [Character, Skills, Bag, Training, Tasks, Map, Interact]);
    }
    assert!(!bar::can_pickup_or_practice(&town, &spawn));
    assert!(bar::can_pickup_or_practice(&town, &hero));
    assert!(bar::can_pickup_or_practice(&field, &hero));
}

#[test]
fn clicks_follow_remaps_and_never_press_physical_keys() {
    use crate::{input, panels, settings, waypoints};

    let mut app = crate::tests::simulation();
    app.add_plugins(input::LocalControls)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<panels::Panels>()
        .init_resource::<waypoints::Travel>()
        .add_systems(PreUpdate, (pointer, panels::input).chain())
        .add_systems(Update, sync);
    input::start_in_town(&mut app);
    let actor = app.world().resource_entity::<LocalPlayer>().unwrap();
    let window = app
        .world_mut()
        .spawn(Window {
            focused: true,
            ..default()
        })
        .id();
    let row = app.world_mut().spawn((Row, bar::framed_row())).id();
    let button = app
        .world_mut()
        .spawn((
            Map,
            bar::shortcut_slot(false),
            RelativeCursorPosition {
                cursor_over: true,
                ..default()
            },
        ))
        .id();
    let caption = app.world_mut().spawn((Binding(Bag), Text::default())).id();
    app.finish();
    app.cleanup();
    app.update();
    app.world_mut()
        .resource_mut::<settings::Settings>()
        .extra
        .swap(5, 9);
    let click = |app: &mut App, action| {
        app.world_mut().entity_mut(button).insert(action);
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        mouse.press(MouseButton::Left);
        app.update();
        assert!(
            app.world()
                .resource::<ButtonInput<KeyCode>>()
                .get_pressed()
                .next()
                .is_none()
        );
    };
    click(&mut app, Map);
    assert!(app.world().get::<Visit>(actor).unwrap().map);
    assert_eq!(app.world().get::<Node>(row).unwrap().display, Display::None);
    assert_eq!(app.world().get::<Text>(caption).unwrap().0, "M");
    assert_eq!(
        app.world().get::<Node>(button).unwrap().display,
        Display::None
    );
    app.world_mut().get_mut::<Visit>(actor).unwrap().map = false;
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    click(&mut app, Bag);
    assert!(!app.world().resource::<panels::Panels>().blocks());
    assert_eq!(app.world().get::<Node>(row).unwrap().display, Display::Flex);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    click(&mut app, Interact);
    assert!(app.world().get::<Visit>(actor).unwrap().reading);
    click(&mut app, Bag);
    assert!(app.world().resource::<panels::Panels>().bag_open());
    assert!(app.world().resource::<input::InputQueue>().paused);
}

#[test]
fn pickup_and_recall_clicks_follow_their_action_bar_bindings() {
    let mut app = App::new();
    let mut settings = crate::settings::Settings::default();
    settings.extra.swap(1, 3);
    app.insert_resource(settings)
        .insert_resource(LocalPlayer)
        .init_resource::<Controls>()
        .init_resource::<crate::panels::Panels>()
        .init_resource::<crate::settings::Menu>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(Update, pointer);
    crate::input::start_in_town(&mut app);
    let actor = app.world().resource_entity::<LocalPlayer>().unwrap();
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    let button = app
        .world_mut()
        .spawn(RelativeCursorPosition {
            cursor_over: true,
            ..default()
        })
        .id();
    let click = |app: &mut App, index| {
        app.world_mut()
            .entity_mut(button)
            .insert(super::super::Slot(index));
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        mouse.press(MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<Controls>().shortcut.take()
    };
    assert_eq!(click(&mut app, 1), None);
    assert_eq!(app.world().resource::<Controls>().held_slot, Some(1));
    app.world_mut()
        .get_mut::<RelativeCursorPosition>(button)
        .unwrap()
        .cursor_over = false;
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
    app.update();
    assert_eq!(app.world().resource::<Controls>().held_slot, Some(1));
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    app.update();
    assert_eq!(app.world().resource::<Controls>().held_slot, None);
    app.world_mut()
        .get_mut::<RelativeCursorPosition>(button)
        .unwrap()
        .cursor_over = true;
    assert_eq!(click(&mut app, bar::PICKUP), None);
    app.world_mut()
        .entity_mut(actor)
        .insert(Hero::in_town(crate::town::COURT));
    assert_eq!(click(&mut app, bar::PICKUP), Some(KeyCode::KeyR));
    app.world_mut().get_mut::<Visit>(actor).unwrap().scene =
        Scene::Field(crate::scene::Region::Chama);
    assert_eq!(click(&mut app, bar::PICKUP), Some(KeyCode::KeyR));
    assert_eq!(click(&mut app, bar::RECALL), Some(KeyCode::KeyF));
    app.world_mut().get_mut::<Visit>(actor).unwrap().map = true;
    assert_eq!(click(&mut app, bar::PICKUP), None);
    assert_eq!(click(&mut app, bar::RECALL), None);
}

#[test]
fn unavailable_map_keeps_its_remapped_key_and_only_allows_rebinding() {
    let mut app = App::new();
    let mut settings = crate::settings::Settings::default();
    settings.extra.swap(9, 5);
    app.insert_resource(settings)
        .init_resource::<crate::waypoints::Travel>()
        .init_resource::<Controls>()
        .init_resource::<crate::panels::Panels>()
        .init_resource::<crate::settings::Menu>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_systems(Update, (sync, pointer).chain());
    app.world_mut().spawn(Window {
        focused: true,
        ..default()
    });
    let actor = app
        .world_mut()
        .spawn((
            LocalPlayer,
            Visit::default(),
            Hero::default(),
            crate::inventory::Bag::default(),
        ))
        .id();
    app.world_mut().spawn((Row, bar::nav_frame(false)));
    let button = app
        .world_mut()
        .spawn((
            Map,
            crate::hud::Rebind(Map.binding()),
            bar::shortcut_slot(false),
            RelativeCursorPosition {
                cursor_over: true,
                ..default()
            },
        ))
        .id();
    let title = app.world_mut().spawn((Caption(Map), Text::default())).id();
    let key = app.world_mut().spawn((Binding(Map), Text::default())).id();
    for enabled in [false, true] {
        if enabled {
            *app.world_mut().get_mut::<Visit>(actor).unwrap() = Visit::start();
        }
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        mouse.press(MouseButton::Left);
        app.update();
        let w = app.world();
        assert_eq!(w.get::<Node>(button).unwrap().display, Display::Flex);
        assert_eq!(w.get::<Text>(title).unwrap().0, "地图");
        assert_eq!(w.get::<Text>(key).unwrap().0, "B");
        assert_eq!(w.get::<TextColor>(title).unwrap().0 == DISABLED, !enabled);
        assert_eq!(w.get::<TextColor>(key).unwrap().0 == DISABLED, !enabled);
        assert_eq!(
            w.resource::<Controls>().shortcut,
            enabled.then_some(KeyCode::KeyB)
        );
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        mouse.press(MouseButton::Right);
        app.update();
        assert_eq!(
            app.world().resource::<Controls>().edit_binding,
            Some(Map.binding())
        );
    }
    app.world_mut().get_mut::<Visit>(actor).unwrap().map = true;
    app.update();
    assert_eq!(app.world().resource::<Controls>().edit_binding, None);
}

#[test]
fn long_binding_gets_its_own_line_and_returns_to_inline_when_reset() {
    let mut app = App::new();
    app.init_resource::<crate::settings::Settings>()
        .add_systems(
            Update,
            fit_labels.run_if(resource_changed::<crate::settings::Settings>),
        );
    let label = app.world_mut().spawn((KeyLabel(Map), Node::default())).id();
    for (key, direction) in [
        (KeyCode::KeyM, FlexDirection::Row),
        (KeyCode::ShiftLeft, FlexDirection::Column),
        (KeyCode::KeyM, FlexDirection::Row),
    ] {
        app.world_mut()
            .resource_mut::<crate::settings::Settings>()
            .extra[9] = key;
        app.update();
        assert_eq!(
            app.world().get::<Node>(label).unwrap().flex_direction,
            direction
        );
    }
}
