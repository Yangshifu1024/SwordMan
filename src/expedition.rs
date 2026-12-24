//! Isolated real-render field regression. Every camera cut resets interpolation.
mod north;

use crate::{
    character::LocalPlayer,
    movement::Hero,
    progression::Progress,
    scene::{
        Arenas,
        Region::{self, *},
        Scene,
    },
    town::Visit,
    wild::BOSS_HOME,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};

/// Cuts use local (east, south) metres. Between cuts every step, camera change
/// and combat action passes through the same input adapter as interactive play.
#[derive(Resource)]
struct Tour {
    cuts: &'static [(u32, Region, f32, f32, u16)],
    buttons: &'static [(u32, u32, KeyCode)],
    shots: &'static [(u32, &'static str)],
}

const SKY: Tour = Tour {
    cuts: &[
        (38, Skyway, -24., 103., 151),
        (54, Stars, 24., 122., 168),
        (70, Tombs, 54., 152., 185),
        (86, Citadel, -54., 152., 195),
        (102, Empyrean, 0., 185., 200),
        (118, Empyrean, -1., 224., 200),
    ],
    buttons: &[
        (10, 10, KeyCode::KeyM),
        (18, 18, KeyCode::Tab),
        (27, 27, KeyCode::KeyM),
    ],
    shots: &[
        (8, "sky-town"),
        (15, "sky-town-map"),
        (24, "sky-world-map"),
        (46, "sky-bridge"),
        (62, "sky-stars"),
        (78, "sky-tombs"),
        (94, "sky-citadel"),
        (110, "sky-mirror"),
        (126, "sky-boss"),
    ],
};
const FIELD: Tour = Tour {
    cuts: &[
        (1, Chama, -20., 49., 1),
        (41, Chama, -25., 134., 10),
        (60, Chama, 4., 205., 15),
        (80, Pine, -6., 37., 20),
        (100, Reed, 22., 60., 30),
        (120, Gorge, 6., 219., 50),
        (150, Chama, 5., 193., 200),
        // See the same tea shed between the camera and the hero, then behind them.
        (180, Chama, 22., 89., 10),
        (192, Chama, 22., 95., 10),
        (212, Canyon, -6., 38., 51),
        (230, Dunes, 22., 90., 70),
        (248, Sun, 0., 112., 87),
    ],
    buttons: &[
        (7, 20, KeyCode::KeyJ),
        (26, 26, KeyCode::KeyM),
        (33, 33, KeyCode::KeyM),
        (134, 142, KeyCode::KeyJ),
        (151, 151, KeyCode::KeyK),
    ],
    shots: &[
        (5, "field-5"),
        (17, "field-17"),
        (30, "field-30"),
        (48, "field-48"),
        (68, "field-68"),
        (87, "field-87"),
        (109, "field-109"),
        (130, "field-130"),
        (158, "field-158"),
        (172, "field-172"),
        (187, "field-187"),
        (199, "field-199"),
        (220, "field-canyon"),
        (238, "field-dunes"),
        (256, "field-sun"),
    ],
};

const DECK_FRAME: u32 = 292;
const RIDGE: Tour = Tour {
    cuts: &[
        (1, Pine, -8., 38., 20),
        (36, Pine, 22., 66., 20),
        (54, Pine, 48., 188., 28),
        (72, Pine, 56., 77., 25),
    ],
    buttons: &[
        (18, 18, KeyCode::KeyM),
        (30, 30, KeyCode::KeyM),
        (90, DECK_FRAME, KeyCode::KeyS),
    ],
    shots: &[
        (9, "pine-kilns"),
        (24, "pine-map"),
        (44, "pine-fork"),
        (62, "pine-camp"),
        (81, "pine-foot"),
        (140, "pine-ramp"),
        (DECK_FRAME, "pine-deck"),
    ],
};

const MARSH: Tour = Tour {
    cuts: &[
        (1, Reed, 5., 14., 15),
        (20, Reed, 20., 60., 21),
        (54, Reed, -64., 58., 20),
        (72, Reed, -31., 103., 24),
        (90, Reed, 19., 103., 25),
        (108, Reed, 53., 159., 30),
        (128, Reed, 6., 217., 35),
    ],
    buttons: &[(34, 34, KeyCode::KeyM), (47, 47, KeyCode::KeyM)],
    shots: &[
        (10, "reed-ferry"),
        (28, "reed-pier"),
        (40, "reed-map"),
        (62, "reed-marsh"),
        (80, "reed-bridge"),
        (98, "reed-ford"),
        (117, "reed-stockade"),
        (140, "reed-elite"),
    ],
};

const INK_GORGE: Tour = Tour {
    cuts: &[
        (1, Gorge, -6., 38., 30),
        (30, Gorge, -63., 63., 33),
        (42, Gorge, -31., 91., 35),
        (54, Gorge, 0., 122., 40),
        (72, Gorge, 34., 151., 43),
        (90, Gorge, 6., 179., 47),
        (108, Gorge, 6., 196., 50),
        (128, Gorge, BOSS_HOME.x - 2.1, BOSS_HOME.y - 1., 50),
    ],
    buttons: &[(17, 17, KeyCode::KeyM), (29, 29, KeyCode::KeyM)],
    shots: &[
        (9, "gorge-mouth"),
        (23, "gorge-map"),
        (36, "gorge-cliff"),
        (49, "gorge-pass"),
        (62, "gorge-stones"),
        (80, "gorge-stele"),
        (98, "gorge-guard"),
        (117, "gorge-arena"),
        (134, "gorge-boss"),
    ],
};

const SENTRY_FRAME: u32 = 207;
const RED_CANYON: Tour = Tour {
    cuts: &[
        (1, Canyon, 0., 5., 51),
        (31, Canyon, -8., 37., 51),
        (48, Canyon, -64., 63., 54),
        (64, Canyon, 41., 63., 55),
        (82, Canyon, -24., 88., 56),
        (109, Canyon, 6., 219., 70),
        (132, Canyon, -34., 74., 56),
    ],
    buttons: &[
        (12, 12, KeyCode::KeyM),
        (24, 24, KeyCode::KeyM),
        (39, 44, KeyCode::KeyJ),
        (141, SENTRY_FRAME, KeyCode::KeyS),
    ],
    shots: &[
        (8, "canyon-entry"),
        (18, "canyon-map"),
        (37, "canyon-wreck"),
        (55, "canyon-supplies"),
        (71, "canyon-channel"),
        (99, "canyon-sentries"),
        (121, "canyon-chief"),
        (139, "canyon-foot"),
        (166, "canyon-ramp"),
        (SENTRY_FRAME, "canyon-deck"),
    ],
};

const DUNE_ROAD: Tour = Tour {
    cuts: &[
        (1, Dunes, 0., 5., 65),
        (36, Dunes, -9., 37., 65),
        (55, Dunes, -68., 64., 69),
        (73, Dunes, 22., 90., 70),
        (95, Dunes, -37., 108., 74),
        (115, Dunes, -7., 137., 76),
        (148, Dunes, 6., 218., 85),
    ],
    buttons: &[
        (12, 12, KeyCode::KeyM),
        (24, 24, KeyCode::KeyM),
        (77, 86, KeyCode::KeyD),
        (119, 142, KeyCode::KeyS),
        (119, 142, KeyCode::KeyD),
    ],
    shots: &[
        (8, "dunes-entry"),
        (18, "dunes-map"),
        (43, "dunes-post"),
        (64, "dunes-ridge"),
        (87, "dunes-oasis"),
        (104, "dunes-market"),
        (140, "dunes-bypass"),
        (160, "dunes-chief"),
    ],
};

const SUN_COURT: Tour = Tour {
    cuts: &[
        (1, Sun, 0., 5., 80),
        (31, Sun, -7., 37., 80),
        (46, Sun, -28., 76., 85),
        (78, Sun, 0., 112., 87),
        (97, Sun, 43., 158., 94),
        (118, Sun, 0., 177., 98),
        (141, Sun, 0., 195., 100),
        (
            160,
            Sun,
            crate::wild::SUN_HOME.x - 2.1,
            crate::wild::SUN_HOME.y - 1.,
            100,
        ),
    ],
    buttons: &[
        (12, 12, KeyCode::KeyM),
        (24, 24, KeyCode::KeyM),
        (48, 73, KeyCode::KeyS),
        (85, 90, KeyCode::KeyJ),
    ],
    shots: &[
        (8, "sun-entry"),
        (18, "sun-map"),
        (38, "sun-aqueduct"),
        (69, "sun-columns"),
        (87, "sun-mirror"),
        (105, "sun-sluice"),
        (129, "sun-keeper"),
        (149, "sun-gate"),
        (166, "sun-boss"),
    ],
};

#[derive(Resource, Default)]
struct Frame(u32);

fn route(flag: &str) -> Option<Tour> {
    match flag {
        "--north-preview" => Some(north::TOUR),
        "--world-preview" => Some(Tour {
            cuts: &[(1, Chama, 0., 13., 15), (10, Pine, 0., 13., 15)],
            buttons: &[
                (17, 17, KeyCode::KeyM),
                (24, 24, KeyCode::Tab),
                (30, 30, KeyCode::ArrowLeft),
                (34, 34, KeyCode::Enter),
                (40, 40, KeyCode::Enter),
            ],
            shots: &[
                (7, "world-road"),
                (22, "world-region-map"),
                (29, "world-overview-map"),
                (38, "world-confirm-map"),
                (86, "world-arrive"),
            ],
        }),
        "--sky-preview" => Some(SKY),
        "--field-preview" => Some(FIELD),
        "--pine-preview" => Some(RIDGE),
        "--reed-preview" => Some(MARSH),
        "--gorge-preview" => Some(INK_GORGE),
        "--canyon-preview" => Some(RED_CANYON),
        "--dunes-preview" => Some(DUNE_ROAD),
        "--sun-preview" => Some(SUN_COURT),
        _ => None,
    }
}

pub fn requested() -> bool {
    std::env::args().any(|flag| route(&flag).is_some())
}

pub fn install(app: &mut App) {
    let tour = std::env::args()
        .find_map(|flag| route(&flag))
        .expect("field preview");
    if std::env::args().any(|arg| arg == "--north-preview") {
        app.add_systems(
            PreUpdate,
            north::stage
                .after(advance)
                .before(crate::panels::input)
                .run_if(not(resource_exists::<crate::loading::Loading>)),
        );
    }
    app.init_resource::<Frame>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(crate::demo::interval()))
        .insert_resource(tour)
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
    (tour, mut frame): (Res<Tour>, ResMut<Frame>),
    mut warning: Local<Option<u32>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut cmd: Commands,
    mut arenas: ResMut<Arenas>,
    local: Single<(&mut Hero, &mut Visit, &mut Progress), With<LocalPlayer>>,
    (pending, mut exit): (Query<(), With<Screenshot>>, MessageWriter<AppExit>),
) {
    let (mut h, mut v, mut p) = local.into_inner();
    frame.0 += 1;
    let n = frame.0;
    keys.reset_all();
    if n == 1 && tour.cuts[0].1 == Skyway {
        v.scene = Scene::Tianque;
        *p = Progress {
            level: 150,
            ..default()
        };
        h.reset_to(Hero::in_city(v.scene, crate::town::tianque::ARRIVAL));
        h.combat.life = p.stats().max_life;
    }
    for &(start, r, x, z, level) in tour.cuts {
        if n == start {
            v.scene = Scene::Field(r);
            v.map = false;
            let arena = arenas.get_mut(v.scene);
            if arena.wild.is_none() {
                *arena = crate::enemy::Arena::wild(r);
            }
            *p = Progress {
                level,
                enhancement: (level / 2) as u8,
                ..default()
            };
            h.reset_to(Hero::field(r, vec2(x, z)));
            h.combat.life = p.stats().max_life;
            if let Some(center) = r.boss_home()
                && center.distance(vec2(x, z)) < 5.
            {
                let dir = (center - vec2(x, z)).normalize_or(Vec2::Y);
                h.combat.face = dir;
                h.yaw = (-dir.y).atan2(dir.x);
            }
        }
    }
    for &(start, end, key) in tour.buttons {
        if (start..=end).contains(&n) {
            keys.press(key);
        }
    }
    if let Some((_, name)) = tour.shots.iter().find(|(frame, _)| *frame == n) {
        if n == DECK_FRAME && v.scene == Scene::Field(Pine) {
            let feet = h.feet(1.) - Pine.origin();
            assert!(
                (feet.x - 56.).abs() < 1. && (92.0..134.).contains(&feet.z) && feet.y > 2.5,
                "failed to climb the timber walk, feet at {feet:?}"
            );
        }
        if *name == "world-arrive" {
            assert_eq!(v.scene, Scene::Field(Chama));
            assert!(!v.map);
            assert!(v.position(&h).distance(vec2(0., 13.)) < 0.1);
        }
        if name.ends_with("-map") {
            assert!(v.map, "failed to open the map for {name}");
        }
        if name.ends_with("-entry") {
            let Scene::Field(r) = v.scene else {
                panic!("missing field entrance")
            };
            assert!((h.feet(1.) - r.origin()).xz().distance(r.entry()) < 0.5);
            assert!(
                arenas
                    .get(v.scene)
                    .mobs
                    .iter()
                    .all(|m| (m.pos - r.origin()).z >= 18.)
            );
        }
        if n == SENTRY_FRAME && v.scene == Scene::Field(Canyon) {
            let feet = h.feet(1.) - Canyon.origin();
            let height = crate::terrain::height(Canyon, feet.xz());
            assert!(
                crate::terrain::perch(Canyon, feet.xz()) && (feet.y - height).abs() < 0.15,
                "failed to climb the sentry ramp, feet at {feet:?}"
            );
        }
        cmd.spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/{name}.png")));
    }
    let mut last = tour.shots.last().unwrap().0;
    // When finishing at the boss, observe the live attack clock. Its first
    // wind-up can start at different times as sight lines or pursuit evolve.
    if let Some(&(arrival, r, x, z, _)) = tour.cuts.last()
        && let Some(center) = r.boss_home()
        && center.distance(vec2(x, z)) < 5.
        && n >= arrival
    {
        if warning.is_none() {
            let boss = arenas
                .get(v.scene)
                .mobs
                .iter()
                .find(|m| m.kind.is_boss())
                .unwrap();
            if (5..=boss.charge() / 2).contains(&boss.windup) {
                cmd.spawn(Screenshot::primary_window())
                    .observe(save_to_disk(match r {
                        Sun => "target/sun-warning.png",
                        Empyrean => "target/sky-warning.png",
                        Palace => "target/north-palace-warning.png",
                        _ => "target/gorge-warning.png",
                    }));
                *warning = Some(n);
            } else {
                assert!(n < arrival + 120, "no visible boss wind-up in four seconds");
                return;
            }
        }
        last = last.max(warning.unwrap());
    }
    if n >= last + 9 && pending.is_empty() {
        exit.write(AppExit::Success);
    }
}

#[test]
fn landmark_scripts_start_on_walkable_ground_and_leave_time_for_capture() {
    for tour in [
        RIDGE,
        MARSH,
        INK_GORGE,
        RED_CANYON,
        DUNE_ROAD,
        SUN_COURT,
        SKY,
        north::TOUR,
    ] {
        let first_field = tour.cuts.first().unwrap().0;
        assert_eq!(
            first_field,
            if tour.cuts[0].1 == Frost {
                north::FIRST_FIELD
            } else if tour.cuts[0].1 == Skyway {
                38
            } else {
                1
            }
        );
        for &(_, r, x, z, level) in tour.cuts {
            // A zero-height footbridge is walkable, but deliberately not
            // a valid enemy spawn. Elevated decks are reached by walking.
            let point = vec2(x, z);
            assert!(
                r.walkable(point) && crate::terrain::height(r, point) == 0.,
                "{r:?}: {x}, {z}"
            );
            let (min, max) = r.levels();
            assert!((min..=max).contains(&level));
        }
        assert!(tour.shots.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for &(frame, _) in tour.shots {
            if frame < first_field {
                continue;
            }
            let cut = tour.cuts.iter().rev().find(|cut| cut.0 <= frame).unwrap();
            assert!(frame >= cut.0 + 5);
        }
    }
}
