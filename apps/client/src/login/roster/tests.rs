use super::*;
use bevy::ecs::system::RunSystemOnce;

fn units(value: Val) -> f32 {
    let Val::VMin(v) = value else {
        panic!("需使用名册统一比例")
    };
    v * 7.56
}

#[test]
fn both_rosters_show_all_slots_and_separate_confirmation_from_entry() {
    for online in [false, true] {
        let mut world = World::new();
        world
            .run_system_once(move |mut cmd: Commands| {
                let ink = crate::hud::Ink {
                    body: default(),
                    serif: default(),
                    dawn: default(),
                    size: Vec2::ONE,
                };
                let mut focus = InputFocus::default();
                cmd.spawn_empty().with_children(|root| {
                    spawn(
                        root,
                        &ink,
                        &mut Assets::default(),
                        (!online).then_some((&mut focus, false)),
                    );
                });
            })
            .unwrap();
        let total = crate::save::LOCAL_SLOTS;
        for mode in [
            Mode::First,
            Mode::Returning,
            Mode::Delete,
            Mode::Rename,
            Mode::Recovery,
            Mode::Quit,
        ] {
            world
                .run_system_once(move |mut ui: Ui| {
                    let mut cards: Vec<_> = (0..total).map(|_| Card::Empty).collect();
                    if mode != Mode::First {
                        cards[0] = Card::Role {
                            name: "山间明月清风如故".into(),
                            school: Some(School::Archer),
                            level: 200,
                            status: "",
                        };
                    }
                    ui.draw(View {
                        cards: &cards,
                        slot: 1,
                        mode,
                        school: Some(School::Swordsman),
                        focus: None,
                        name: "",
                        preedit: "",
                        composing: false,
                        detail: String::new(),
                        notice: "",
                        online,
                        can_delete: true,
                        can_choose: true,
                    });
                })
                .unwrap();
            let mut controls = vec![];
            let mut bounds = Vec::new();
            for (&action, node) in world.query::<(&Control, &Node)>().iter(&world) {
                if node.display == Display::None {
                    continue;
                }
                let x = units(node.left);
                let mut y = units(node.top);
                if !matches!(action, Control::Slot(_)) {
                    y += DETAIL;
                }
                let rect = Rect::new(x, y, x + units(node.width), y + units(node.height));
                assert!(rect.max.x <= WIDTH + 0.01 && rect.max.y <= HEIGHT + 0.01);
                for previous in &bounds {
                    assert!(rect.intersect(*previous).is_empty(), "{mode:?} {action:?}");
                }
                bounds.push(rect);
                controls.push(action);
            }
            for i in 1..=total {
                assert!(controls.contains(&Control::Slot(i)));
            }
            for &school in creation_schools() {
                assert_eq!(
                    controls.contains(&Control::Class(school)),
                    mode == Mode::First
                );
            }
            assert_eq!(controls.contains(&Control::Submit), mode != Mode::Delete);
            assert_eq!(
                controls.contains(&Control::Refresh),
                online && mode == Mode::Returning
            );
            if mode == Mode::Returning {
                assert!(controls.contains(&Control::Secondary));
            }
            assert_eq!(controls.contains(&Control::Delete), mode == Mode::Returning);
            assert_eq!(
                controls.contains(&Control::ConfirmDelete),
                mode == Mode::Delete
            );
        }
    }
}
