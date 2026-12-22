use super::*;

pub(super) fn draw(t: &mut Town) {
    t.solid(at(4., 3.) - y(1.), 166., 1., 122.);
    let s = &mut t.ground;
    slab(s, at(4., 3.) - y(0.73), 310., 240., OCHRE);
    for (x, w) in [(-27., 98.), (59., 50.)] {
        slab(s, at(x, 3.) - y(0.085), w, 118., 0xdba465);
        for i in 0..(w * 9.) as usize {
            let p = at(x + (s.random() - 0.5) * (w - 3.), -54. + 114. * s.random()) - y(0.077);
            let d = polar(s.random() * TAU) * (0.31 + s.random());
            let n = at(-d.z, d.x) * 0.42;
            s.up([p - d, p + d, p + n], [0xd4995e, 0xe0ab69, 0xc78c57][i % 3]);
        }
    }
    for (x, z, length, width) in [
        (0., 3., 118., 8.),
        (-24., 0., 106., 4.),
        (-65., 0., 98., 4.),
        (15., 3., 106., 4.),
        (39., 0., 104., 5.),
        (76., 0., 99., 4.),
    ] {
        road(s, at(x, z), length, width, Vec3::Z);
    }
    for (z, width) in BRIDGES {
        for (x, length) in [(-27., 98.), (59., 50.)] {
            road(s, at(x, z), length, width, Vec3::X);
        }
    }
    for (x, z, length) in [(-14., 49., 24.), (-44., 40., 38.), (58., 40., 40.)] {
        road(s, at(x, z), length, 4., Vec3::X);
    }
    // Sun compass in the paving, with a blue mosaic band and brass rays.
    let p = -y(0.017);
    for i in 0..32 {
        let a = polar(i as f32 * TAU / 32.);
        let b = polar((i + 1) as f32 * TAU / 32.);
        s.up(
            [p, p + a * 7.2, p + b * 7.2],
            [0xe3b66e, 0xeac07b, 0xe6b977][i % 3],
        );
        let q = p + y(0.006);
        s.up(
            [
                q + a * 2.2,
                q + b * 2.2,
                q + (a + b).normalize() * if i % 4 == 0 { 5.92 } else { 4.9 },
            ],
            if i % 2 == 0 { 0xb15d38 } else { 0xc78346 },
        );
    }
    for (r, w, c) in [
        (2.25, 0.19, RUST),
        (2.42, 0.09, LIME),
        (6.52, 0.45, INDIGO),
        (6.68, 0.09, LIME),
        (7.14, 0.2, RUST),
    ] {
        s.ring(p + y(0.011), r, w, 64, c);
    }

    canal(t);
    let s = &mut t.ground;
    // The skyline continues outside the walls; keep the roads visible
    // through the three passes and the north end of the aqueduct.
    for i in 0..88 {
        let dir = polar(i as f32 * TAU / 88.);
        let q = at(dir.x * 103., dir.z * 81.);
        if q.z.abs() < 9. || q.z < 0. && (q.x.abs() < 10. || (q.x - 28.).abs() < 9.) {
            continue;
        }
        let h = 6. + s.random() * 12.;
        let r = 6. + s.random() * 4.;
        let mut base = q - y(1.);
        let mut span = r;
        for (fraction, width, shade) in [
            (0.48, 0.89, 0x97412e),
            (0.53, 0.87, 0xda8750),
            (0.88, 0.62, 0xb55537),
            (0.95, 0.58, 0xd07443),
            (1., 0.53, 0xe5a060),
        ] {
            let top = q + y(h * fraction) + dir * fraction * 2.;
            s.taper(base, top, span, r * width, 7, shade);
            base = top;
            span = r * width;
        }
    }
}

fn road(s: &mut Stonework, p: Vec3, length: f32, width: f32, axis: Vec3) {
    let across = if axis == Vec3::X { Vec3::Z } else { Vec3::X };
    let start = p - axis * length * 0.5 - y(if axis == Vec3::X { 0.039 } else { 0.056 });
    for j in 0..width as i32 {
        let row = start + across * (j as f32 + 0.5 - width * 0.5);
        let mut u = 0.;
        while u < length - 0.05 {
            let n = if j % 2 == 0 && u == 0. { 1.06 } else { 2.12 };
            let d = (length - u).min(n);
            let dims = axis * (d - 0.029) + across * 0.97;
            let colors = if j == 0 || j + 1 == width as i32 {
                [0xb56f42, 0xa75f3b, 0xba704c]
            } else {
                [0xd2a374, 0xd9ac75, 0xdfb67e]
            };
            let color = colors[(s.random() * 3.) as usize];
            slab(s, row + axis * (u + d * 0.5), dims.x, dims.z, color);
            u += d;
        }
    }
    for sign in [-1., 1.] {
        let dims = axis * length + across * 0.114;
        slab(
            s,
            start + axis * (length * 0.5) + across * sign * (width * 0.5 - 0.49) + y(0.004),
            dims.x,
            dims.z,
            LIME,
        );
    }
}

fn canal(t: &mut Town) {
    let mut from = -56.;
    for (z, width) in BRIDGES.into_iter().chain([(62., 0.)]) {
        let stop = z - width * 0.5;
        t.solid(at(28., (from + stop) * 0.5), 12., 10., stop - from);
        from = z + width * 0.5;
        if width == 0. {
            continue;
        }
        let s = &mut t.ground;
        for i in 0..12 {
            for j in 0..width as i32 {
                let q = vec3(22.5 + i as f32, -0.138, z + (j as f32 + 0.5 - width * 0.5));
                s.block(
                    q,
                    vec3(0.984, 0.266, 0.985),
                    [0xd5ab76, 0xeacc94, 0xe9bc7a][(i + j) as usize % 3],
                );
            }
        }
        for sign in [-1., 1.] {
            let a = at(28., z + width * sign * 0.5);
            s.block(a - y(0.27), vec3(12.2, 0.54, 0.42), RUST);
            s.block(a + y(0.52), vec3(12.2, 0.16, 0.16), INDIGO);
            s.block(a + y(0.71), vec3(12.2, 0.13, 0.24), BRASS);
            for i in -4..=4 {
                let base = a + at(i as f32 * 1.47, 0.);
                s.block(base + y(0.4), vec3(0.33, 0.9, 0.33), OCHRE);
                s.taper(base + y(0.84), base + y(1.05), 0.32, 0.09, 4, LIME);
            }
        }
    }
    let s = &mut t.ground;
    let mut stream = Stonework::default();
    slab(s, at(28., 2.) - y(0.52), 12.3, 168., WATER);
    for i in 0..59 {
        let z = -55. + i as f32 * 2.;
        for x in [22., 34.] {
            s.block(vec3(x, -0.46, z), vec3(0.76, 0.8, 1.98), 0x916147);
            s.block(vec3(x, -0.126, z), vec3(0.91, 0.224, 1.98), SAND);
        }
        for j in 0..7 {
            let p = vec3(22.5 + 11. * s.random(), -0.50, z + s.random() * 2.);
            stream.up(
                [p, p + at(0.12, 0.21), p + at(0.06, 1.16)],
                if j % 3 == 0 { 0x7ec3ba } else { 0x5ba8a7 },
            );
        }
    }
    t.moving(stream, Vec3::ZERO, Motion::Stream);
}
