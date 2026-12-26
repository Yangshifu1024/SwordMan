//! Strike families derive from the already committed warning, including when
//! a phase transition occurs during the anticipation. The rig has no authority
//! over world motion, targets, reach, damage, or cooldown.
use super::*;
use crate::wild::species::Area;

struct Stance {
    load: f32,
    hit: f32,
    turn: f32,
    wobble: f32,
    rise: f32,
    step: f32,
    fall: f32,
    sweep: bool,
    wave: bool,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(in crate::demon) fn pose(m: &Demon, part: Part, step: f32, breath: f32) -> Transform {
    if super::super::sky::belongs(m.kind) {
        let hit = m.slash as f32 / 10.;
        let lift = if m.windup > 0 {
            1. - m.windup as f32 / m.charge() as f32
        } else {
            0.
        };
        return super::super::sky::pose(
            m,
            part,
            super::super::Motion {
                step,
                bob: breath * 0.03,
                lift,
                hit,
                flash: m.flash as f32 / 10.,
            },
            if m.hp <= 0 {
                1. - m.fallen as f32 / 20.
            } else {
                0.
            },
        );
    }
    let k = m.kind;
    let area = m.attack().area;
    let sweep = matches!(area, Area::Sector(_));
    let wave = matches!(area, Area::Ring(_) | Area::Drop(_));
    let lead = m.windup as f32;
    let fall = if m.hp <= 0 {
        ease(1. - m.fallen as f32 / 20.)
    } else {
        0.
    };
    let release = if lead > 0. { 1. - ease(lead / 4.) } else { 0. };
    let load = if lead > 0. {
        ease((1. - lead / m.charge() as f32) * 1.92) * (1. - release)
    } else {
        0.
    };
    let hit = if lead > 0. {
        release
    } else {
        ease(m.slash as f32 / 10.)
    };
    let (weight, precession) = match k {
        IceTurtle => (0.41, 1.73),
        SnowBear => (0.74, 0.72),
        RockBoar => (0.75, 0.44),
        FloodDragon => (0.31, 0.96),
        IronGiant => (0.61, -0.58),
        SnowApe => (1.41, -0.84),
        FrostSword => (0.52, -0.49),
        RedBlade => (0.79, -0.76),
        SandScorpion => (0.52, 0.36),
        SunLion => (1.14, 0.64),
        InkApe => (0.92, -0.47),
        _ => (1., 0.59),
    };
    let turn = if sweep { precession * (load - hit) } else { 0. };
    let rise = weight * (0.047 * step.abs() + 0.021 * breath) - 0.035 * hit;
    let f = Stance {
        load,
        hit,
        step,
        rise,
        fall,
        sweep,
        wave,
        wobble: (m.flash as f32 * 0.1).powi(2) * 0.143,
        turn: turn + precession * 0.37 * fall,
    };
    match k {
        RedBlade | FrostSword | InkApe | SnowApe | IronGiant => upright(k, part, &f),
        SandScorpion => scorpion(part, &f),
        _ => animal(k, part, &f),
    }
}

fn animal(k: Kind, part: Part, f: &Stance) -> Transform {
    let (a, b) = (f.load, f.hit);
    let forward = !(f.wave || f.sweep);
    let (tilt, jump, stride) = match k {
        MoonWolf if f.wave => (0.491 * a - 0.222 * b, 0.157 * a, 0.55),
        MoonWolf => (-0.198 * a + 0.137 * b, 0.187 * b, 0.55),
        RockBoar => (-0.278 * a + 0.204 * b, 0.022 * b, 0.364),
        SnowBear => (0.772 * a - 0.258 * b, 0.363 * a, 0.359),
        FloodDragon => (0.24 * a - 0.208 * b, 0.072 * a, 0.267),
        IceTurtle => (-0.097 * a + 0.057 * b, 0., 0.242),
        SunLion => (0.301 * a - 0.217 * b, 0.145 * a, 0.501),
        _ => unreachable!(),
    };
    let swing = if k == FloodDragon { 0.174 * f.step } else { 0. };
    let reach = if forward { 0.213 * b - 0.096 * a } else { 0. };
    let body = pivot(
        vec3(reach, 0.562 + f.rise + jump - 0.126 * f.fall, 0.),
        tilt + f.wobble,
        f.turn + swing,
    );
    let (side, front) = match part {
        Part::Body => return body,
        Part::Arm(d) => (d, 1.),
        Part::Boot(d) => (d, -1.),
    };
    let wide = if matches!(k, IceTurtle | SnowBear | RockBoar) {
        0.263
    } else {
        0.192
    };
    let mut at = body.transform_point(vec3(0.354 * front, 0., side * wide));
    let gait = front * side * f.step;
    at.y += 0.046 * gait.max(0.);
    let swipe = if front > 0. {
        match k {
            SnowBear => 1.05 * a - 0.14 * b,
            MoonWolf if forward => 0.972 * b - 0.252 * a,
            SunLion => 0.712 * a + 0.315 * b,
            _ => 0.36 * a - 0.122 * b,
        }
    } else {
        -0.389 * jump
    };
    pivot(
        at,
        gait * stride + swipe - front * f.fall * 0.732,
        f.turn + swing,
    )
}

fn upright(k: Kind, part: Part, f: &Stance) -> Transform {
    let (a, b) = (f.load, f.hit);
    let (lean, stride, height) = match k {
        InkApe => (0.361 * a - 0.287 * b, 0.419, 0.465),
        SnowApe => (0.172 * a - 0.373 * b, 0.623, 0.47 + 0.182 * a),
        IronGiant => (0.119 * a - 0.239 * b, 0.35, 0.475),
        RedBlade => (0.216 * a - 0.305 * b, 0.517, 0.467),
        FrostSword => (-0.016 * a - 0.141 * b, 0.264, 0.482),
        _ => unreachable!(),
    };
    let body = pivot(
        vec3(0.128 * b - 0.071 * a, height + f.rise - 0.188 * f.fall, 0.),
        lean + f.wobble,
        f.turn,
    );
    let d = match part {
        Part::Body => return body,
        Part::Boot(d) => {
            return pivot(
                vec3(
                    d * 0.117 * (a + b),
                    0.482 + 0.083 * (d * f.step).max(0.),
                    0.204 * d,
                ),
                stride * d * f.step + d * 0.526 * f.fall,
                0.,
            );
        }
        Part::Arm(d) => d,
    };
    let at = body.transform_point(vec3(0., 0.519, 0.453 * d));
    let (roll, yaw) = match k {
        InkApe if d > 0. => (1.583 * a - 0.359 * b, if f.sweep { b - a } else { 0. }),
        IronGiant if d < 0. => (0.423 * a - 0.281 * b, if f.sweep { a - b } else { 0. }),
        SnowApe if d > 0. && f.sweep => (-0.864 * (a + b), 1.114 * (b - a)),
        FrostSword if f.wave => (0.774 * a - 0.678 * b, -d * 0.54 * a),
        FrostSword if d < 0. => (-0.366 + 0.524 * a - 0.663 * b, 0.451 * a),
        _ if d < 0. => (-0.261 + 0.372 * a - 0.285 * b, 0.142 * b),
        _ if f.sweep => (-1.015 * (a + b), 1.101 * (b - a)),
        SnowApe => (0.916 * a - 1.031 * b, -0.36 * a),
        IronGiant => (0.521 * a - 1.345 * b, -0.173 * a),
        _ => (0.593 * a - 1.237 * b, 0.),
    };
    // Angle resting weapons away from the face. Return to the committed
    // swing plane before release, without changing the hand or its grip.
    let rest = (1. - a - b).max(0.);
    let carry = if d < 0. {
        0.
    } else {
        match k {
            RedBlade => 0.46,
            SnowApe => 0.338,
            IronGiant => 0.721,
            FrostSword => 0.362,
            _ => 0.,
        }
    };
    pivot(
        at,
        roll - rest * carry - 0.174 * f.step * d - 0.511 * f.fall,
        yaw - rest * carry * 0.78 + 0.18 * f.turn,
    )
}

fn scorpion(part: Part, f: &Stance) -> Transform {
    let (a, b) = (f.load, f.hit);
    let bury = if f.wave { 0.301 * a } else { 0. };
    let body = pivot(
        vec3(0.177 * b, 0.516 + f.rise - bury, 0.),
        f.wobble + 0.209 * a - 0.292 * b,
        f.turn,
    );
    match part {
        Part::Body => body,
        Part::Arm(d) => pivot(
            body.transform_point(vec3(0.33, 0., 0.308 * d)),
            0.451 * a - 0.113 * b,
            d * (0.694 * b - 0.66 * a - 0.41 * f.fall),
        ),
        Part::Boot(d) => pivot(
            vec3(
                -0.14,
                0.518 + 0.087 * (d * f.step).max(0.) - bury,
                0.217 * d,
            ),
            0.092 * d * f.step,
            0.18 * f.step,
        ),
    }
}
