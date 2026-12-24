//! Photograph each service at its actual counter, then review all silhouettes
//! together at combat scale from the eight movement directions.
use super::*;
use bevy::{
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

pub fn install(app: &mut App) {
    std::fs::create_dir_all("target/residents").expect("NPC preview directory");
    app.insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .init_resource::<crate::demo::Recording>()
        .add_systems(
            PreUpdate,
            advance
                .after(bevy::input::InputSystems)
                .before(crate::panels::input)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
}

fn advance(
    mut frame: Local<usize>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut cmd: Commands,
    player: Single<(&mut Hero, &mut Visit), With<LocalPlayer>>,
    mut actors: Query<(&Resident, &mut Transform)>,
    mut parts: Query<(&mut Transform, &mut Visibility), Without<Resident>>,
    (pending, mut exit): (Query<(), With<Screenshot>>, MessageWriter<AppExit>),
) {
    let (mut hero, mut visit) = player.into_inner();
    let shot = *frame / 12;
    let at = *frame % 12;
    *frame += 1;
    keys.reset_all();
    if shot >= 24 {
        if pending.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    }
    if at == 0 {
        match shot {
            0..10 => {
                let npc = Npc::ALL[shot];
                let side = match npc {
                    Npc::Clerk | Npc::Keeper | Npc::Boatman => -1.,
                    _ => 1.,
                };
                visit.scene = Scene::Town;
                hero.reset_to(Hero::in_town(npc.position() + vec2(1.28 * side, 1.08)));
            }
            10 | 11 => {
                let (region, p) = if shot == 10 {
                    (Region::Chama, DRIVER + vec2(1.32, 1.08))
                } else {
                    (Region::Reed, FERRY + vec2(-1.25, 1.13))
                };
                visit.scene = Scene::Field(region);
                hero.reset_to(Hero::field(region, p));
            }
            _ => {
                visit.scene = Scene::default();
                hero.reset_to(Hero::default());
                for (resident, mut tr) in &mut actors {
                    let index = match resident.scene {
                        Scene::Town => Npc::ALL.iter().position(|n| *n == resident.npc).unwrap(),
                        Scene::Field(Region::Chama) => 10,
                        _ => 11,
                    };
                    tr.translation = vec3(
                        [-6.6, -4.22, -1.86, 1.86, 4.22, 6.6][index % 6],
                        0.,
                        if index < 6 { -1.2 } else { 2.89 },
                    );
                    let angle = if shot < 20 {
                        (shot - 12) as f32 * TAU / 8.
                    } else {
                        0.
                    };
                    tr.rotation = Quat::from_rotation_y(angle);
                    *parts.get_mut(resident.marker).unwrap().1 = Visibility::Hidden;
                    // Finish with the four work poses and cargo attachments
                    // without changing a single quest flag in the live profile.
                    let phase = if shot < 20 {
                        0.
                    } else {
                        [0., 0.9, 2.1, 3.][shot - 20]
                    };
                    let (mut hand, _) = parts.get_mut(resident.working).unwrap();
                    let rotation = if shot < 20 {
                        Quat::IDENTITY
                    } else {
                        resident.npc.motion(phase, false)
                    };
                    hand.rotation = rotation;
                    hand.translation = resident.pivot - rotation * resident.pivot;
                    if let Some(extra) = resident.freight {
                        *parts.get_mut(extra).unwrap().1 = if shot >= 20 {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        };
                    }
                }
            }
        }
    }
    if at == 9 {
        if shot < 12 {
            let expected = Npc::ALL.get(shot).copied().unwrap_or(if shot == 10 {
                Npc::Driver
            } else {
                Npc::Boatman
            });
            assert_eq!(
                nearby(&hero, &visit),
                Some(expected),
                "unreachable service on shot {}",
                shot + 1
            );
        }
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "target/residents/{:02}.png",
                shot + 1
            )));
    }
}
