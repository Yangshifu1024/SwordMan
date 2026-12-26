//! Songyan Ridge. The western charcoal trail branches from the approach.
//! At the eastern fork a raised timber path and a sheltered low road reconnect.
use super::{Camp, Kind, Kind::*, Plan};
use crate::wild::Kind::{AxeChief, Charcoal, Tusk, Wolf};
use bevy::prelude::*;

const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 14.),
    vec2(-6., 38.),
    vec2(22., 66.),
    vec2(-10., 98.),
    vec2(-42., 98.),
    vec2(-42., 134.),
    vec2(-16., 160.),
    vec2(20., 160.),
    vec2(48., 188.),
    vec2(14., 222.),
    vec2(14., 240.),
];
const KILNS: &[Vec2] = &[
    MAIN[2],
    vec2(-42., 38.),
    vec2(-70., 66.),
    vec2(-70., 106.),
    MAIN[6],
];
const LOW: &[Vec2] = &[
    MAIN[3],
    vec2(22., 98.),
    vec2(8., 112.),
    vec2(8., 132.),
    vec2(20., 144.),
    MAIN[8],
];
const HIGH: &[Vec2] = &[
    MAIN[3],
    vec2(56., 66.),
    vec2(56., 80.),
    vec2(56., 92.),
    vec2(56., 134.),
    vec2(56., 146.),
    vec2(56., 160.),
    MAIN[8],
];
const HEIGHT: f32 = 2.7;
const WIDTH: f32 = 6.;
const ELITE: Vec2 = MAIN[10];

pub(super) fn raised_route() -> super::Route {
    (&HIGH[2..=5], WIDTH)
}

pub(super) const PLAN: Plan = Plan {
    roads: &[(MAIN, 8.4), (KILNS, 5.5), (LOW, 6.4), (HIGH, WIDTH)],
    stops: &[
        ("青墨镇", vec2(0., 9.)),
        ("松烟窑场", MAIN[2]),
        ("老松坡", KILNS[2]),
        ("分岭亭", MAIN[3]),
        ("伐木场", MAIN[5]),
        ("负炭径", LOW[3]),
        ("云松栈道", vec2(56., 113.)),
        ("落松坳", MAIN[7]),
        ("山寨", MAIN[9]),
        (AxeChief.name(), ELITE),
    ],
    camps: &[
        Camp::new(MAIN[2], 12, 3, &[Wolf, Tusk]),
        Camp::new(MAIN[3], 14, 4, &[Charcoal, Wolf]),
        Camp::new(KILNS[1], 15, 4, &[Wolf, Tusk]),
        Camp::new(HIGH[1], 16, 3, &[Charcoal, Wolf]),
        Camp::new(MAIN[4], 17, 5, &[Tusk, Wolf, Charcoal]),
        Camp::new(KILNS[2], 18, 5, &[Wolf, Tusk, Wolf]),
        Camp::new(LOW[1], 19, 5, &[Tusk, Charcoal]),
        Camp::new(MAIN[5], 20, 6, &[Charcoal, Wolf, Tusk]),
        Camp::new(KILNS[3], 21, 6, &[Wolf, Tusk, Tusk]),
        Camp::new(MAIN[6], 22, 7, &[Tusk, Wolf, Charcoal]),
        Camp::new(LOW[3], 23, 6, &[Charcoal, Tusk]),
        Camp::new(MAIN[7], 24, 8, &[Wolf, Tusk, Charcoal]),
        Camp::new(HIGH[6], 25, 4, &[Charcoal, Wolf]),
        Camp::new(MAIN[8], 26, 8, &[Tusk, Wolf, Charcoal]),
        Camp::new(MAIN[9], 28, 8, &[Charcoal, Charcoal, Tusk]),
        Camp::new(ELITE, 30, 1, &[AxeChief]),
    ],
};

pub(super) fn landmarks(mut add: impl FnMut(Kind, f32, f32, f32, f32, f32)) {
    // Twin kiln mouths, charcoal stacks and golden standards mark the trail.
    for (x, z) in [
        (-15., 34.),
        (-15., 42.),
        (-40., 29.),
        (-81., 67.),
        (-33., 107.),
    ] {
        add(Kiln, x, z, 4.8, 4.8, 3.6);
        add(Timber, x + 4.3, z, 2.5, 2.3, 1.35);
    }
    for (x, z) in [
        (-30., 43.),
        (-50., 105.),
        (-50., 109.),
        (1., 136.),
        (27., 146.),
    ] {
        add(Timber, x, z, 3.7, 2.7, 1.7);
    }
    for (x, z) in [
        (-51., 90.),
        (30., 57.),
        (31., 181.),
        (56., 199.),
        (0., 225.),
    ] {
        add(Shed, x, z, 7., 5., 3.5);
    }
    for (x, z) in [
        (15., 68.),
        (29., 70.),
        (-47., 121.),
        (35., 165.),
        (46., 172.),
        (8., 214.),
    ] {
        add(Flag, x, z, 0.28, 0.28, 3.3);
    }
    for i in 0..7 {
        add(
            Pine,
            6.5 + i as f32 * 0.8,
            14. + i as f32 * 3.,
            0.65,
            0.65,
            5.5,
        );
    }

    // Fluted escarpments flank the walk. Breaks at both ends leave the
    // ground-level forks open for melee encounters.
    for i in 0..8 {
        let z = 78. + i as f32 * 10.;
        add(
            Cliff,
            66. + (i % 2) as f32,
            z,
            11.,
            10.2,
            7. + (i % 3) as f32 * 1.7,
        );
    }
    for i in 0..6 {
        let z = 78. + i as f32 * 9.;
        add(Cliff, -83., z, 10., 9.3, 5.2 + (i % 3) as f32 * 1.4);
        add(Cliff, 38., z, 8., 9.2, 3.8 + (i % 2) as f32 * 1.2);
    }
    for (i, kind) in [(2, RampUp), (3, Deck), (4, RampDown)] {
        let (a, b) = (HIGH[i], HIGH[i + 1]);
        let z = (a.y + b.y) * 0.5;
        add(kind, a.x, z, WIDTH, b.y - a.y, HEIGHT);
        if kind == Deck {
            for side in [-1., 1.] {
                add(
                    Railing,
                    a.x + side * (WIDTH * 0.5 - 0.12),
                    z,
                    0.2,
                    b.y - a.y,
                    HEIGHT + 0.9,
                );
            }
        }
    }
}

#[cfg(all(test, not(headless)))]
mod tests;
