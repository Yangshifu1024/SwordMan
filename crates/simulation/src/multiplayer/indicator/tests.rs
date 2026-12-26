use super::*;
use crate::scene::{Region, Scene};
#[test]
fn three_teammates_below_the_viewport_get_distinct_badges() {
    let mut app = App::new();
    let scene = Scene::Field(Region::Pine);
    let mut net = Network {
        epoch: 1,
        ..default()
    };
    net.social.line = 1;
    for id in 1..=4 {
        net.social.party.push((id, format!("剑{id}")));
        if id > 1 {
            net.social.members.push(Teammate {
                id,
                line: 1,
                scene,
                pos: [0., 30. + id as f32 * 10.],
                level: 5,
                life: 11,
                max_life: 21,
            });
        }
    }
    app.insert_resource(net)
        .init_resource::<crate::settings::Menu>()
        .init_resource::<crate::panels::Panels>()
        .init_resource::<crate::auto::Halt>()
        .add_systems(Update, (refresh_party, update).chain());
    app.world_mut().spawn((
        LocalPlayer,
        Character::swordsman(CharacterId(1), "剑1", crate::character::WeaponId(1)),
        Visit { scene, ..default() },
        Hero::field(Region::Pine, vec2(0., 10.)),
    ));
    let mut cam = Camera::default();
    cam.computed.target_info = Some(bevy::camera::RenderTargetInfo {
        physical_size: UVec2::new(1152, 648),
        scale_factor: 1.,
    });
    cam.computed.clip_from_view = Mat4::from_scale(vec3(1. / 18., 1. / 10., -0.001));
    let rotation = Quat::from_rotation_x(-crate::town::PITCH);
    let tr = Transform::from_translation(
        scene.origin() + vec3(0., 1.1, 10.) + rotation * (Vec3::Z * 30.),
    )
    .with_rotation(rotation);
    app.world_mut()
        .spawn((crate::view::WorldCamera, cam, GlobalTransform::from(tr)));
    let mut slots = vec![];
    for i in 0..3 {
        slots.push(
            app.world_mut()
                .spawn((EdgeIndicator(i), Node::default(), BorderColor::default()))
                .with_children(|b| {
                    b.spawn((ArrowIcon, ImageNode::default()));
                    b.spawn((BadgeText, Text::default()));
                })
                .id(),
        );
    }
    app.update();
    let positions: Vec<_> = slots
        .iter()
        .map(|e| {
            let n = app.world().get::<Node>(*e).unwrap();
            assert_eq!(n.display, Display::Flex);
            (n.left, n.top)
        })
        .collect();
    for i in 0..3 {
        for j in 0..i {
            assert_ne!(positions[i], positions[j], "队友指引重叠 {positions:?}");
        }
    }
}
