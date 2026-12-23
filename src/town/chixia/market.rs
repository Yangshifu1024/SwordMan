//! Caravan yard, street merchants, dry well and water gauges.
use super::*;
use crate::court::geometry::mm;
use architecture::canopy;

pub(super) fn furnish(t: &mut Town) {
    cart(t, at(-12.1, -3.1));
    cart(t, at(53., 38.4));
    forge(t);
    well(t, at(WELL.x, WELL.y));
    gauge(t);
    for (i, (x, z)) in [
        (44., -7.1),
        (50., -7.1),
        (56., -7.1),
        (62., -7.1),
        (57., 7.),
        (68., 7.),
        (55., -28.),
        (-32., -32.),
        (10., 42.),
        (10., 57.),
        (-22., 52.),
        (-33., 38.),
    ]
    .into_iter()
    .enumerate()
    {
        market(t, at(x, z), i);
    }
    for (i, (x, z)) in [
        (-15.1, -1.),
        (6.4, -5.8),
        (-6.8, 7.),
        (4.9, 20.),
        (-18., -17.),
        (-29., -5.),
        (-60., -6.),
        (-39., -16.),
        (-54., -27.),
        (-64., 14.),
        (-48., 17.),
        (-37., 33.),
        (-57., 44.),
        (-39., 47.),
        (-5.4, 45.),
        (5.7, 48.),
        (18., 29.),
        (17., 14.),
        (17., -26.),
        (14., -50.),
        (46., 7.),
        (69., -5.),
        (69., 18.),
        (42., 34.),
        (69., 40.),
        (77., -40.),
        (44., -30.),
        (61., -42.),
    ]
    .into_iter()
    .enumerate()
    {
        poplar(t, at(x, z), i);
    }
    for (i, (x, z, n)) in [
        (-15., -5.2, 2),
        (-17., -5., 2),
        (9., -6., 3),
        (-18.8, 43., 2),
        (18., 54., 3),
        (-33., -27., 2),
        (-54., -7., 2),
        (59., 35., 3),
        (60., 44., 3),
        (41., -34., 2),
    ]
    .into_iter()
    .enumerate()
    {
        let p = at(x, z);
        let mut s = Stonework::default();
        for j in 0..n {
            let q = at(j as f32 - (n - 1) as f32 * 0.5, 0.);
            props::crate_box(&mut s, q, 0.98);
            if i % 2 == 0 && j == 0 {
                props::crate_box(&mut s, q + y(0.99), 0.81);
            }
        }
        let height = if i % 2 == 0 { 1.82 } else { 1. };
        t.piece(s, p, 0., vec3(n as f32, height, 1.));
        t.solid(p, n as f32, height, 1.);
    }
    for (i, (x, z, l, name, level)) in [
        (-3.5, -7.7, 0.6, "阿策", 52),
        (10., -2., 2.7, "岑晓", 58),
        (-18., 2., 3.8, "石壮", 62),
        (-28., -17., 1.9, "梁羽", 73),
        (-48., -25., 1.4, "沈远", 67),
        (8., 30., 1.1, "九娘", 56),
        (-7., 52., 1.5, "梅嫂", 54),
        (56., -3.5, 2.1, "祁安", 73),
        (53., 3.4, 2.7, "桑禾", 58),
        (17., -30., 1.3, "何川", 85),
        (46., -26., 3.3, "闻溪", 72),
        (55., 42., 1.5, "陆长风", 75),
    ]
    .into_iter()
    .enumerate()
    {
        t.resident(at(x, z), i, l, Townsperson { name, level });
    }
}

fn market(t: &mut Town, p: Vec3, i: usize) {
    let mut s = Stonework::default();
    let w = 4.65;
    s.block(y(0.49), vec3(w, 0.98, 2.18), TIMBER);
    s.block(y(1.), vec3(w + 0.16, 0.14, 2.36), OCHRE);
    let cloth = [BLUE, 0xac4a31, 0x347d71][i % 3];
    for side in [-1., 1.] {
        s.block(
            vec3(0., 0.6, side * 1.11),
            vec3(w - 0.47, 0.76, 0.05),
            cloth,
        );
        s.block(
            vec3(0., 0.26, side * 1.14),
            vec3(w - 0.45, 0.066, 0.032),
            BRASS,
        );
        for d in [-1., 1.] {
            s.block(
                vec3(side * 2.2, 1.55, d * 0.88),
                vec3(0.14, 3.1, 0.14),
                TIMBER,
            );
        }
    }
    canopy(&mut s, y(3.02), 5.21, mm(3140));
    // Glazed spice jars and a fan of leaves sit just outside the awning.
    let front = if p.z < 0. { 1. } else { -1. };
    for side in [-1., 1.] {
        let base = at(side * 2.18, front * 1.28);
        jar(&mut s, base, 0.92, if side < 0. { 0x438578 } else { RUST });
        for j in 0..8 {
            let blade = polar(j as f32 * 2.4 + p.z);
            let q = base + y(0.91);
            let tip = q + blade * (0.34 + 0.19 * (j % 2) as f32) + y(0.65 - 0.047 * j as f32);
            let w = at(-blade.z, blade.x) * 0.12;
            let knee = q.lerp(tip, 0.52) + y(0.12);
            s.up([q, knee - w, knee + w], 0x337042);
            s.up(
                [tip, knee - w, knee + w],
                if j % 2 == 0 { 0x7ea144 } else { 0x569446 },
            );
        }
        buildings::lamp(&mut s, vec3(side * 1.81, 2.32, front * 1.27), 0.69);
    }
    // Medicine bowls in the west bays, rugs and water jars at the rear.
    for j in 0..5 {
        let q = vec3((j as f32 - 2.) * 0.76, 1.08, 0.48);
        s.taper(q, q + y(0.28), 0.18, 0.31, 8, SAND);
        s.crown(
            q + y(0.29),
            0.3,
            if (i + j) % 3 == 1 {
                [0x336c42, 0x789943, 0xa6b157]
            } else {
                [RUST, 0xef9448, 0xf3c783]
            },
        );
        let back = q - at(0., 0.94);
        if (i + j).is_multiple_of(2) {
            jar(&mut s, back, 0.77, INDIGO);
        } else {
            s.block(back + y(0.16), vec3(0.64, 0.32, 0.67), LIME);
            s.block(back + y(0.33), vec3(0.54, 0.05, 0.56), cloth);
        }
    }
    t.piece(s, p, 0., vec3(5.3, 3.5, 3.18));
    t.solid(p, w, 3.07, 2.24);
}

fn jar(s: &mut Stonework, p: Vec3, h: f32, tint: u32) {
    for (a, b, r, q, c) in [
        (0., 0.46, 0.24, 0.38, tint),
        (0.46, 0.66, 0.38, 0.31, tint),
        (0.66, 0.76, 0.31, 0.17, BRASS),
        (0.76, 0.92, 0.17, 0.18, tint),
        (0.92, 1., 0.23, 0.23, LIME),
        (1., 1.01, 0.16, 0.16, NIGHT),
    ] {
        s.taper(p + y(h * a), p + y(h * b), r * h, q * h, 8, c);
    }
}

fn well(t: &mut Town, p: Vec3) {
    let mut s = Stonework::default();
    s.taper(Vec3::ZERO, y(0.87), 1.68, 1.68, 10, RUST);
    s.taper(y(0.87), y(1.), 1.79, 1.79, 10, SAND);
    s.taper(y(1.), y(1.01), 1.29, 1.29, 10, NIGHT);
    for sign in [-1., 1.] {
        s.block(vec3(sign * 1.57, 1.63, 0.), vec3(0.23, 3.34, 0.29), TIMBER);
    }
    s.block(y(2.53), vec3(3.98, 0.24, 0.24), OCHRE);
    s.block(y(3.26), vec3(3.53, 0.16, 0.32), TIMBER);
    s.taper(y(0.9), y(2.63), 0.049, 0.04, 5, LIME);
    canopy(&mut s, y(3.21), 3.94, 2.83);
    t.piece(s, p, 0., vec3(4., 3.6, 3.6));
    t.solid(p, 3.3, 1.02, 3.3);
}

fn gauge(t: &mut Town) {
    let mut s = Stonework::default();
    s.block(y(0.3), vec3(2.1, 0.69, 3.25), RUST);
    s.block(y(0.72), vec3(2.3, 0.16, 3.46), SAND);
    s.block(y(2.55), vec3(0.54, 3.75, 0.4), TIMBER);
    s.block(vec3(0., 2.52, 0.233), vec3(0.31, 3.65, 0.07), LIME);
    for i in 0..14 {
        let offset = if i % 4 == 0 { 0. } else { 0.064 };
        s.block(
            vec3(offset, 0.96 + i as f32 * 0.24, 0.277),
            vec3(0.31 - offset * 2., 0.064, 0.03),
            INDIGO,
        );
    }
    s.block(vec3(-2.8, 4.2, 0.), vec3(6.73, 0.24, 0.28), TIMBER);
    for x in [-2., -4., -5.8] {
        let a = at(x, 0.);
        s.taper(a - y(0.45), a + y(4.21), 0.027, 0.027, 4, BRASS);
        s.taper(a - y(0.42), a + y(0.09), 0.081, 0.069, 6, INDIGO);
    }
    let p = at(35.6, -40.);
    t.solid(p, 2., 4.34, 3.21);
    t.piece(s, p, 0., vec3(3.4, 4.4, 3.5));
}

fn forge(t: &mut Town) {
    let p = at(-51., -6.5);
    let mut s = Stonework::default();
    s.taper(Vec3::ZERO, y(2.1), 1.84, 1.16, 8, OCHRE);
    s.taper(y(2.1), y(4.62), 0.94, 0.61, 8, RUST);
    for h in [2.2, 3.97, 4.5] {
        s.taper(y(h), y(h + 0.17), 0.94, 0.94, 8, NIGHT);
    }
    s.block(vec3(0., 0.82, 1.56), vec3(1.74, 1.55, 0.31), NIGHT);
    s.block(vec3(0., 0.45, 1.88), vec3(2.02, 0.2, 0.76), RUST);
    t.piece(s, p, 0., vec3(3.8, 4.8, 4.6));
    t.solid(p, 3.36, 4.64, 3.53);
    for i in 0..4 {
        let mut spark = Stonework::default();
        spark.taper(
            Vec3::ZERO,
            vec3(0.11, 0.74, 0.),
            0.26,
            0.02,
            5,
            if i % 2 == 0 { 0xffc136 } else { 0xe6651a },
        );
        t.moving(
            spark,
            p + vec3(i as f32 * 0.32 - 0.48, 0.53, 1.85),
            Motion::Pulse(i as f32 * 1.58),
        );
        let mut smoke = Stonework::default();
        smoke.crown(Vec3::ZERO, 1., [0x938679, 0xc5ada1, 0xe4d7ca]);
        t.moving(smoke, p + y(4.76), Motion::Smoke(i as f32 * 0.25));
    }
    let q = at(-47.2, -7.);
    t.ground.block(q + y(0.47), vec3(1.92, 0.96, 1.1), TIMBER);
    t.ground.block(q + y(1.), vec3(2.22, 0.29, 1.27), NIGHT);
    t.solid(q, 2.2, 1.14, 1.28);
}

fn poplar(t: &mut Town, p: Vec3, i: usize) {
    let mut s = Stonework::default();
    let h = 3.9 + ((i * 13) % 7) as f32 * 0.31;
    s.taper(Vec3::ZERO, y(h * 0.8), 0.29, 0.14, 7, TIMBER);
    for j in 0..7 {
        let a = polar(j as f32 * 2.4 + p.z);
        let q = y(h * (0.61 + j as f32 * 0.055)) + a * (1.36 - 0.18 * j as f32);
        s.taper(y(h * 0.43), q, 0.125, 0.035, 6, RUST);
        s.crown(
            q,
            1.24 - j as f32 * 0.058,
            if i % 3 == 1 {
                [0x566734, 0x85924c, 0xaca746]
            } else {
                [0xa25d27, 0xcf9d32, 0xeeb43d]
            },
        );
    }
    t.piece(s, p, 0., vec3(4.7, h + 0.75, 4.7));
    t.solid(p, 0.58, h * 0.83, 0.58);
}

fn cart(t: &mut Town, p: Vec3) {
    let mut s = Stonework::default();
    s.block(y(0.96), vec3(4.12, 0.29, 1.98), TIMBER);
    s.block(y(1.35), vec3(3.94, 0.76, 1.85), OCHRE);
    for sign in [-1., 1.] {
        let wheel = vec3(0., 0.88, sign * 1.11);
        for i in 0..14 {
            let unit = |k| polar(k as f32 * TAU / 14.).xzy();
            let (a, b) = (unit(i), unit(i + 1));
            for (low, high, color) in [(0.71, 0.83, TIMBER), (0.83, 0.88, BRASS), (0., 0.21, BRASS)]
            {
                s.quad(
                    [
                        wheel + a * low,
                        wheel + a * high,
                        wheel + b * high,
                        wheel + b * low,
                    ],
                    sign,
                    color,
                );
            }
            let side = (b - a) * 0.12;
            s.quad(
                [
                    wheel + a * 0.12 - side,
                    wheel + a * 0.7 - side,
                    wheel + a * 0.7 + side,
                    wheel + a * 0.12 + side,
                ],
                sign,
                TIMBER,
            );
        }
        s.block(vec3(0., 1.62, sign * 0.96), vec3(4.17, 0.12, 0.15), NIGHT);
        for x in [-1.83, 1.83] {
            s.block(vec3(x, 1.94, sign * 0.83), vec3(0.14, 1.96, 0.14), TIMBER);
        }
    }
    for i in 0..4 {
        props::crate_box(&mut s, vec3(i as f32 * 0.84 - 1.26, 1.72, 0.), 0.79);
    }
    canopy(&mut s, y(2.85), 4.4, 2.34);
    t.piece(s, p, 0., vec3(4.5, 3.32, 2.5));
    t.solid(p, 4.22, 2.9, 2.29);
}
