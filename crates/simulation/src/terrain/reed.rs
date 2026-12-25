//! Bailu Crossing. A footbridge and a shallow ford link the two banks.
use super::{Camp, Channel, Kind, Kind::*, Plan, Stonework, at, scenery, y};
use crate::wild::Kind::{Claw, Hook, ReedBow, Wraith};
use bevy::prelude::*;

const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 14.),
    vec2(-6., 38.),
    vec2(20., 64.),
    vec2(8., 76.),
    vec2(-31., 76.),
    vec2(-31., 132.),
    vec2(10., 132.),
    vec2(37., 159.),
    vec2(37., 191.),
    vec2(6., 222.),
    vec2(6., 240.),
];
const MARSH: &[Vec2] = &[
    MAIN[2],
    vec2(-44., 38.),
    vec2(-64., 58.),
    vec2(-64., 76.),
    MAIN[5],
];
const FORD: &[Vec2] = &[
    MAIN[3],
    vec2(19., 79.),
    vec2(19., 128.),
    vec2(19., 141.),
    MAIN[8],
];
const FENS: &[Vec2] = &[
    MAIN[6],
    vec2(-62., 132.),
    vec2(-62., 167.),
    vec2(-36., 193.),
    vec2(-6., 193.),
    vec2(6., 205.),
    MAIN[10],
];
const STOCKADE: &[Vec2] = &[MAIN[8], vec2(54., 159.), vec2(54., 191.), MAIN[9]];

pub(super) const RIVER: Channel = Channel {
    north: 96.,
    south: 112.,
    bridge: (MAIN[5].x, 9.),
    ford: (FORD[1].x, 7.),
};
const MID: f32 = (RIVER.north + RIVER.south) * 0.5;

pub(super) const PLAN: Plan = Plan {
    roads: &[
        (MAIN, 7.4),
        (MARSH, 5.2),
        (FORD, 5.),
        (FENS, 5.4),
        (STOCKADE, 5.6),
    ],
    stops: &[
        ("青墨镇", vec2(0., 9.)),
        ("渡船", crate::residents::FERRY),
        ("白芦荡", MARSH[2]),
        ("晒网埠", MAIN[3]),
        ("听潮桥", vec2(RIVER.bridge.0, MID)),
        ("回雁浅滩", vec2(RIVER.ford.0, MID)),
        ("苇洲", FENS[2]),
        ("水寨", STOCKADE[1]),
        ("南汊", MAIN[9]),
        (Claw.name(), MAIN[10]),
    ],
    camps: &[
        Camp::new(MAIN[2], 15, 3, &[Hook, Wraith, Hook]),
        Camp::new(MARSH[1], 16, 4, &[Wraith, Hook]),
        Camp::new(MAIN[3], 17, 4, &[Hook, ReedBow, Hook]),
        Camp::new(MARSH[2], 18, 5, &[Hook, Wraith, Hook, ReedBow]),
        Camp::new(MAIN[5], 20, 5, &[Wraith, Hook]),
        Camp::new(FORD[1], 21, 4, &[ReedBow, Hook]),
        Camp::new(MAIN[6], 23, 6, &[Hook, Hook, Wraith]),
        Camp::new(FENS[1], 24, 4, &[ReedBow, Wraith]),
        Camp::new(FENS[2], 25, 6, &[Hook, Wraith, Hook]),
        Camp::new(MAIN[7], 26, 6, &[Wraith, Hook, ReedBow]),
        Camp::new(FENS[3], 27, 7, &[Wraith, Wraith, Hook]),
        Camp::new(STOCKADE[1], 28, 5, &[Hook, ReedBow, ReedBow]),
        Camp::new(MAIN[8], 29, 7, &[Hook, Hook, ReedBow, Wraith]),
        Camp::new(FENS[4], 30, 7, &[Wraith, Hook]),
        Camp::new(MAIN[9], 32, 8, &[Hook, ReedBow, Wraith, Hook]),
        Camp::new(STOCKADE[2], 33, 7, &[ReedBow, Hook, Hook]),
        Camp::new(MAIN[10], 35, 1, &[Claw]),
    ],
};

pub(super) fn landmarks(mut add: impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    // Keep the ship landing fixed. The east channel widens at the river
    // junction; no water meshes or colliders overlap at the two mouths.
    for (x, z, w, d) in [
        (57., 19., 96., 38.),
        (66., 60., 78., 44.),
        (76., 89., 58., 14.),
        (85., 176., 40., 128.),
        (-81., 58., 22., 46.),
        (-60., 25., 24., 12.),
        (-83., 154., 26., 64.),
        (-35., 164., 14., 33.),
    ] {
        add(Water, x, z, w, d, 10.);
    }
    for (x, z) in [
        (11., 13.),
        (28.8, 60.),
        (68., 160.),
        (-73., 62.),
        (69., 189.),
    ] {
        add(Ferry, x, z, 2.4, 6.4, 0.);
    }
    for z in [4., 7.5, 18., 21.5, 25., 28.5, 32., 35.5] {
        add(Reeds, 9.94, z, 1., 2., 0.);
    }
    for z in [43., 46., 49., 52., 55., 65., 68., 71., 74., 77., 80.] {
        add(Reeds, 26.6, z, 0.8, 1.2, 0.8);
    }
    // Keep the high bank structures separate for camera occlusion.
    for (x, z, w, d) in [
        (-10., 20., 6., 5.),
        (17., 45., 5., 5.),
        (-50., 69., 6., 5.),
        (60., 149., 6., 7.),
        (45., 177., 7., 5.),
        (60., 184., 6., 6.),
        (19., 220., 6., 7.),
    ] {
        add(Shed, x, z, w, d, 3.2);
    }
    for (x, z) in [
        (8., 20.),
        (24., 56.),
        (47., 152.),
        (61., 166.),
        (46., 182.),
        (61., 199.),
        (-22., 126.),
    ] {
        add(Cargo, x, z, 1.4, 1.3, 1.1);
    }
    for z in [145., 172.] {
        add(Wall, 43., z, 9., 0.65, 1.8);
        add(Wall, 61., z, 7., 0.65, 1.8);
        for x in [47., 58.] {
            add(Flag, x, z, 0.32, 0.32, 3.7);
        }
    }
    for (x, z) in [
        (14., 68.),
        (-39., 74.),
        (-23., 126.),
        (26., 133.),
        (30., 189.),
        (-3., 221.),
    ] {
        add(Flag, x, z, 0.28, 0.28, 3.1);
    }
    let (x, width) = RIVER.bridge;
    let length = RIVER.south - RIVER.north + 1.6;
    add(Deck, x, MID, width, length, 0.);
    for side in [-1., 1.] {
        let edge = x + side * (width * 0.5 - 0.15);
        add(Railing, edge, MID, 0.2, length, 0.88);
        for z in [RIVER.north - 1.2, RIVER.south + 1.2] {
            add(Pillar, edge, z, 0.45, 0.45, 2.4);
        }
    }
}

pub(super) fn shore(s: &mut Stonework) {
    // A flat stone causeway over shallow green water. The physical and
    // rendered deck heights agree, including at the flagged banks.
    let (x, width) = RIVER.ford;
    let length = RIVER.south - RIVER.north;
    s.block(at(x, MID) - y(0.051), vec3(width, 0.06, length), 0x5cb8ad);
    // Stagger rounded, split stones and glimpses of the stream. The
    // unobstructed walkable strip remains identical to the collision plane.
    for i in 0..17 {
        let z = RIVER.north + (i as f32 + 0.5) * length / 17.;
        let offset = 0.26 * (z * 1.3).sin();
        for j in -2_i32..=2 {
            if j.abs() == 2 && s.random() < 0.32 {
                continue;
            }
            let center = at(
                x + j as f32 * 1.05 + offset + 0.14 * s.random(),
                z + 0.17 * (s.random() - 0.5),
            );
            let col = [0x929f94, 0x839c91, 0x77938f, 0xb2b7a1][(4. * s.random()) as usize % 4];
            let rx = 0.41 + s.random() * 0.15;
            let rz = 0.32 + s.random() * 0.15;
            let angle = s.random();
            let ring: [Vec3; 7] = std::array::from_fn(|k| {
                let a = k as f32 * std::f32::consts::TAU / 7. + angle;
                at(rx * a.cos(), rz * a.sin()) * (0.85 + 0.17 * s.random())
            });
            for k in 0..7 {
                let (a, b) = (ring[k], ring[(k + 1) % 7]);
                let lip = if k <= 2 { 0x607c79 } else { 0xbabe9e };
                s.up([center, center + a * 0.86, center + b * 0.86], col);
                s.up(
                    [center + a * 0.86, center + b * 0.86, center + a - y(0.017)],
                    lip,
                );
                s.up(
                    [
                        center + b - y(0.017),
                        center + a - y(0.017),
                        center + b * 0.86,
                    ],
                    lip,
                );
            }
        }
        for side in [-1., 1.] {
            let q = at(x + side * (width * 0.47 + s.random() * 0.92), z);
            let radius = 0.07 + s.random() * 0.17;
            if s.random() < 0.56 {
                s.taper(
                    q - y(0.09),
                    q + y(0.026),
                    radius,
                    0.79 * radius,
                    6,
                    0x758984,
                );
            }
            let len = 0.18 + 0.55 * s.random();
            s.up(
                [
                    q - y(0.011),
                    q + at(len, 0.04) - y(0.011),
                    q + at(0.17, 0.069) - y(0.011),
                ],
                0xade1d3,
            );
        }
    }
    // Dark bases and pale reed heads pick out the banks from overhead.
    for i in 0..86 {
        let x = -99. + i as f32 * 2.3;
        if [RIVER.bridge, RIVER.ford]
            .iter()
            .any(|&(center, width)| (x - center).abs() < width * 0.5 + 1.5)
        {
            continue;
        }
        for z in [RIVER.north + 0.26, RIVER.south - 0.26] {
            if x < 45. || (z > MID && x < 64.) {
                scenery::reeds(s, at(x, z));
            }
        }
    }
    for (x, z, n) in [
        (-70.1, 36., 21),
        (-70.1, 124., 30),
        (-42., 148., 14),
        (-28., 148., 14),
    ] {
        for i in 0..n {
            scenery::reeds(s, at(x, z + i as f32 * 2.1));
        }
    }
}

#[cfg(all(test, not(headless)))]
mod tests {
    use super::*;
    use crate::{
        character::{Character, CharacterId, WeaponId},
        enemy::Arena,
        input::{Actions, InputQueue, PlayerCommand},
        movement::Hero,
        scene::{Arenas, Region, Scene},
        terrain,
        town::Visit,
    };

    #[test]
    fn bridge_ford_and_riverbanks_agree_with_the_map_and_enemy_ranges() {
        let region = Region::Reed;
        for &(_, point) in PLAN.stops {
            assert!(region.walkable(point), "inaccessible stop {point}");
        }
        for point in [
            vec2(5., 12.7),
            vec2(22., 60.),
            vec2(53., 159.),
            vec2(6., 217.),
        ] {
            assert!(region.walkable(point), "inaccessible landing {point}");
        }
        for x in -103..=103 {
            let p = vec2(x as f32, MID);
            assert_ne!(terrain::water(region, p), terrain::crossing(region, p));
            if !terrain::crossing(region, p) {
                assert!(!region.walkable(p), "river walkable at {p}");
            }
        }
        for x in [RIVER.bridge.0, RIVER.ford.0] {
            assert!(region.walkable(vec2(x, MID)));
        }
        let mut banks = [false; 2];
        for mob in Arena::wild(region).mobs {
            let point = mob.home.unwrap().destination() - region.origin().xz();
            assert!(region.spawnable(point));
            assert!(terrain::same_bank(crate::scene::Region::Reed, point, point));
            assert!(!terrain::same_bank(
                crate::scene::Region::Reed,
                point,
                vec2(point.x, MID)
            ));
            assert!(mob.reach() < RIVER.south - RIVER.north);
            assert!(point.distance(crate::residents::FERRY) > mob.reach());
            if mob.kind == ReedBow {
                banks[usize::from(point.y > RIVER.south)] = true;
            }
        }
        assert_eq!(banks, [true, true]);
    }

    #[test]
    fn heroes_cross_on_deck_and_stones_but_stop_at_both_banks() {
        let mut app = crate::tests::simulation();
        app.add_systems(Startup, terrain::colliders);
        let region = Region::Reed;
        let scene = Scene::Field(region);
        *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = Arena::default();
        let runners = [
            (1, RIVER.bridge.0, 1.),
            (2, RIVER.ford.0, -1.),
            (3, 0., 1.),
            (4, 0., -1.),
        ]
        .map(|(id, x, sign)| {
            let actor = CharacterId(id);
            let z = if sign > 0. {
                RIVER.north - 3.
            } else {
                RIVER.south + 3.
            };
            let entity = app
                .world_mut()
                .spawn((
                    Character::swordsman(actor, "行者", WeaponId(id)),
                    Visit { scene, ..default() },
                    Hero::field(region, vec2(x, z)),
                ))
                .id();
            app.world_mut()
                .resource_mut::<InputQueue>()
                .submit(PlayerCommand {
                    actor,
                    sequence: 1,
                    actions: Actions {
                        direction: Vec2::Y * sign,
                        ..default()
                    },
                });
            entity
        });
        app.finish();
        app.cleanup();
        for _ in 0..280 {
            app.update();
        }
        let [bridge, ford, north, south] =
            runners.map(|e| app.world().get::<Hero>(e).unwrap().feet(1.).z - region.origin().z);
        assert!(bridge > RIVER.south + 1. && ford < RIVER.north - 1.);
        assert!((RIVER.north - 1.0..RIVER.north).contains(&north), "{north}");
        assert!((RIVER.south..RIVER.south + 1.0).contains(&south), "{south}");
    }
}
