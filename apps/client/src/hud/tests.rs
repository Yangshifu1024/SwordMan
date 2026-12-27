use super::*;

#[test]
fn fps_is_frames_over_elapsed_time_including_a_stall() {
    let mut sample = FrameSample::default();
    assert_eq!(sample.push(0.), None);
    for _ in 0..19 {
        assert_eq!(sample.push(1. / 60.), None);
    }
    assert!((sample.push(1. / 60.).unwrap() - 60.).abs() < 1e-6);
    assert_eq!(sample.push(0.1), None);
    assert_eq!(sample.push(0.4), Some(4.));
}

#[test]
fn overhead_roots_pass_input_and_keep_ordered_viewport_slots() {
    use bevy::ui::FocusPolicy;

    let mut app = App::new();
    app.add_systems(Startup, |mut cmd: Commands| {
        crate::nameplates::setup(&mut cmd, default());
        damage_numbers(&mut cmd, &Handle::default());
    });
    app.update();
    let world = app.world_mut();
    let mut roots = world.query_filtered::<Entity, (With<Node>, Without<ChildOf>)>();
    let mut layers = Vec::new();
    for root in roots.iter(world) {
        assert_eq!(world.get::<Pickable>(root), Some(&Pickable::IGNORE));
        assert!(matches!(
            world.get::<FocusPolicy>(root),
            Some(FocusPolicy::Pass)
        ));
        let z = world.get::<GlobalZIndex>(root).unwrap().0;
        layers.push(z);
        let slots = world.get::<Children>(root).unwrap();
        assert_eq!(
            slots.len(),
            crate::demon::pool_size() + usize::from(z == -2)
        );
        for (index, slot) in slots.iter().enumerate() {
            assert!(world.get::<FixedNode>(slot).is_some());
            assert!(world.get::<GlobalZIndex>(slot).is_none());
            let node = world.get::<Node>(slot).unwrap();
            assert_eq!(node.position_type, PositionType::Absolute);
            assert_eq!(node.display, Display::None);
            if z == -2 {
                assert_eq!(world.get::<Pickable>(slot), Some(&Pickable::IGNORE));
                assert_eq!(world.get::<Children>(slot).unwrap().len(), 2);
            } else {
                assert_eq!(world.get::<Damage>(slot).unwrap().index, index);
                assert!(world.get::<Text>(slot).is_some());
            }
        }
    }
    layers.sort_unstable();
    assert_eq!(layers, [-2, 0]);
}

#[test]
fn action_art_is_cached_once_per_form_and_quick_item() {
    let mut images = Assets::default();
    let (icons, medicines) = load_icons(&mut images);
    // Three shared slots (jump, medicine and recall) reuse the base assets.
    let forms = icons.0[0].len() - 3;
    assert_eq!(
        images.len(),
        icons.0.len() * forms + 2 + Item::MEDICINES.len()
    );
    let mut silk = std::collections::HashSet::new();
    for tier in &icons.0 {
        for icon in &tier[20..26] {
            assert!(images.contains(icon));
            assert!(silk.insert(icon.id()));
        }
    }
    assert_eq!(silk.len(), 7 * 6);
    for item in Item::MEDICINES {
        assert!(images.contains(&medicines.0[&item]));
    }
    for tier in &icons.0 {
        assert_eq!(tier[3], icons.0[0][3]);
        assert_eq!(tier[4], medicines.0[&Item::default()]);
        assert_eq!(tier[5], icons.0[0][5]);
    }
}

#[test]
fn portraits_decode_all_schools_and_switch_with_character_school() {
    use crate::character::{CharacterId, School, WeaponId};

    let mut images = Assets::default();
    let dawn = images.add(load_png(
        include_bytes!("../../../../docs/ui/qingmo-dawn.png"),
        "embedded Qingmo dawn PNG",
    ));
    let portraits = load_portraits(&mut images, dawn.clone());
    // A separately allocated copy of a shortcut icon also has a unique handle.
    // Verify the art behind the handles before exercising live school changes.
    for (school, png) in [
        (
            School::Archer,
            &include_bytes!("../../../../assets/portraits/archer.png")[..],
        ),
        (
            School::Umbrella,
            &include_bytes!("../../../../assets/portraits/umbrella.png")[..],
        ),
        (
            School::Embroiderer,
            &include_bytes!("../../../../assets/portraits/embroiderer.png")[..],
        ),
    ] {
        let image = images.get(portraits.avatar(school).0).unwrap();
        let expected = load_portrait_png(png, "school portrait");
        assert_eq!(image.size(), UVec2::splat(320), "{school:?} portrait size");
        assert!(image.data == expected.data, "{school:?} portrait art");
    }
    let expected = [
        (
            School::Swordsman,
            dawn,
            Some(SWORDSMAN_PORTRAIT),
            portraits.character_icons[0].clone(),
        ),
        (
            School::Archer,
            portraits.archer.clone(),
            None,
            portraits.character_icons[1].clone(),
        ),
        (
            School::Umbrella,
            portraits.umbrella.clone(),
            None,
            portraits.character_icons[2].clone(),
        ),
        (
            School::Embroiderer,
            portraits.embroiderer.clone(),
            None,
            portraits.character_icons[3].clone(),
        ),
        (
            School::Swordsman,
            portraits.swordsman.clone(),
            Some(SWORDSMAN_PORTRAIT),
            portraits.character_icons[0].clone(),
        ),
    ];

    let mut app = App::new();
    app.insert_resource(portraits)
        .insert_resource(LocalPlayer)
        .add_systems(Update, sync_portraits);
    let actor = app.world().resource_entity::<LocalPlayer>().unwrap();
    app.world_mut().spawn(Character::new(
        School::Umbrella,
        CharacterId(2),
        "同场玩家",
        WeaponId(2),
    ));
    app.world_mut().entity_mut(actor).insert(Character::new(
        School::Swordsman,
        CharacterId(1),
        "测试",
        WeaponId(1),
    ));
    let avatar = app.world_mut().spawn((Portrait, ImageNode::default())).id();
    let shortcut_icon = app
        .world_mut()
        .spawn((shortcuts::CharacterIcon, ImageNode::default()))
        .id();

    for (school, image, rect, icon) in expected {
        app.world_mut().get_mut::<Character>(actor).unwrap().school = school;
        app.update();
        let av = app.world().get::<ImageNode>(avatar).unwrap();
        assert_eq!((&av.image, av.rect), (&image, rect), "{school:?} avatar");
        let ic = app.world().get::<ImageNode>(shortcut_icon).unwrap();
        assert_eq!(ic.image, icon, "{school:?} character shortcut icon");
    }
}
