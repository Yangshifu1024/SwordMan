use super::*;

const QUAYS: [(f32, f32, usize, f32); 3] = [
    (9., 7., 35, 3.85),
    (27., 56., 16, 1.96),
    (65., 156., 16, 2.4),
];

fn on_quay(region: Region, p: Vec2) -> bool {
    region == Region::Reed
        && QUAYS.iter().any(|&(bank, z, n, width)| {
            (bank - width - 0.52..=bank + 0.5).contains(&p.x)
                && (z - 0.84..=z + n as f32 * 0.53 + 0.56).contains(&p.y)
        })
}

fn patch(s: &mut Stonework, [a, b, c, d]: [Vec3; 4], color: u32) {
    s.up([a, b, c], color);
    s.up([a, c, d], color);
}

fn grass(s: &mut Stonework, p: Vec3, colors: [u32; 2]) {
    static GRASS_DIRS: std::sync::LazyLock<[Vec3; 5]> =
        std::sync::LazyLock::new(|| std::array::from_fn(|i| polar(i as f32 * 2.4)));
    let dirs = &*GRASS_DIRS;
    s.reserve(15);
    for (i, &d) in dirs.iter().enumerate() {
        let w = vec3(-d.z, 0., d.x) * 0.052;
        let top = p + d * (0.12 + s.random() * 0.18) + y(0.19 + s.random() * 0.23);
        s.up([p - w, p + w, top], colors[i % 2]);
    }
}

fn roadway(s: &mut Stonework, region: Region, (path, width): Route, height: f32) {
    let (dirt, curb, rut) = match region {
        Region::Frost => ([0x95aeb0, 0x93abb2, 0x9db7b8], 0xcadce0, 0x70858d),
        Region::Lake => ([0x77a7bc, 0x7eb2c2, 0x85b7c3], 0xbad9df, 0x5f92a4),
        Region::Mine => ([0x8a7973, 0x8c7b78, 0x827474], 0x485567, 0x433d47),
        Region::Ridge => ([0x8e9ab3, 0x8394a9, 0x8399b0], 0xb5c9d7, 0x6a7492),
        Region::Palace => ([0x486379, 0x496779, 0x426275], 0x978c76, 0x37424d),
        Region::Skyway | Region::Stars | Region::Tombs | Region::Citadel | Region::Empyrean => {
            ([0xddd5b4, 0xe3d9c8, 0xd1caa6], 0x9a774f, 0xb99365)
        }
        Region::Chama => ([0xd6ad73, 0xe1b97f, 0xdab37a], 0xb9a264, 0xb68854),
        Region::Pine => ([0x948458, 0xa08e65, 0xa4916c], 0x7e8652, 0x736142),
        Region::Reed => ([0xa7b290, 0xb4ba9c, 0xb8b899], 0x869e78, 0x7f906b),
        Region::Canyon => ([0xd78651, 0xe2975e, 0xdd8e5a], 0xb85f38, 0xad5833),
        Region::Dunes => ([0xe8bf77, 0xe6bc75, 0xeac17c], 0xc89452, 0xc89351),
        Region::Sun => ([0xbeab84, 0xc0ae8b, 0xb09f7c], 0x98734d, 0x906f53),
        Region::Gorge => ([0x637489, 0x607486, 0x637088], 0x43546c, 0x374858),
    };
    let rim = width / 2.;
    let normal = |i: usize| {
        let prev = path[i] - path[i.saturating_sub(1)];
        let next = path[(i + 1).min(path.len() - 1)] - path[i];
        (prev.normalize_or_zero() + next.normalize_or_zero())
            .normalize()
            .perp()
    };
    for (i, pair) in path.windows(2).enumerate() {
        let (n0, n1) = (normal(i), normal(i + 1));
        let steps = (pair[0].distance(pair[1]) / 1.85).ceil() as usize;
        let mut last = [Vec3::ZERO; 8];
        for j in 0..=steps {
            let t = j as f32 / steps as f32;
            let center = pair[0].lerp(pair[1], t);
            let n = n0.lerp(n1, t).normalize();
            let point = |d| at(center.x + n.x * d, center.y + n.y * d) + y(height);
            let rough = if j == 0 || j == steps {
                0.
            } else {
                s.random() - 0.5
            };
            let section = [
                -rim - 0.52 + rough,
                -rim + 0.5 * rough,
                -1.08,
                -0.94,
                0.94,
                1.08,
                rim + rough * 0.5,
                rim + 0.52 + rough,
            ]
            .map(point);
            if j > 0 {
                for k in 0..7 {
                    let color = match k {
                        0 | 6 => curb,
                        2 | 4 if s.random() > 0.1 => rut,
                        _ => dirt[(3. * s.random()) as usize],
                    };
                    patch(s, [last[k], last[k + 1], section[k + 1], section[k]], color);
                }
                for side in [-1., 1.] {
                    let p = point(side * (rim + 0.5 + s.random()));
                    if on_quay(region, p.xz())
                        || clearing(region, p.xz())
                        || (region.city() == crate::scene::Scene::Tianque
                            && channel(region)
                                .is_some_and(|g| (g.north - 1. ..=g.south + 1.).contains(&p.z)))
                    {
                        continue;
                    }
                    if j % 2 == 0 {
                        let r = s.random() * 0.32 + 0.15;
                        s.crown(p, r, [0x5d6258, 0x838877, 0xaab09c]);
                    } else {
                        grass(
                            s,
                            p,
                            match region {
                                Region::Gorge => [0x4c91a1, 0x70bcb1],
                                Region::Canyon | Region::Dunes => [0xb28a42, 0xe9bf68],
                                Region::Sun => [0x6c7550, 0x998e55],
                                Region::Frost | Region::Lake | Region::Ridge => {
                                    [0x69717c, 0xd8ba7e]
                                }
                                Region::Mine | Region::Palace => [0x416474, 0x66a6b5],
                                _ => [0x8d9e3c, 0xb9c353],
                            },
                        );
                    }
                }
                for _ in 0..4 {
                    let p = point((s.random() - 0.5) * width) + y(0.003);
                    let v = polar(s.random() * TAU) * (0.06 + s.random() * 0.16);
                    s.up([p - v, p + v, p + at(-v.z, v.x) * 0.54], curb);
                }
            }
            last = section;
        }
    }
}

fn crossings(s: &mut Stonework) {
    // Flagstones are flush with the collision plane, including the ford.
    for i in 0..12 {
        for j in -2..=2 {
            let p = at(-25. + j as f32 * 1.8, 144.5 + i as f32);
            s.block(
                p - y(0.26),
                vec3(1.776, 0.512, 0.98),
                [0xa0a69d, 0xb1baba, 0xbfbca5][(i + j + 3) as usize % 3],
            );
        }
    }
    for side in [-1., 1.] {
        let p = at(-25. + 4.5 * side, 150.);
        for h in [0.28, 0.75] {
            s.block(p + y(h), vec3(0.17, 0.15, 10.4), 0x687b7f);
        }
        for i in -3..=3 {
            let q = p + at(0., i as f32 * 1.73);
            s.block(q + y(0.3), vec3(0.29, 1.33, 0.29), 0x829797);
            s.block(q + y(1.), vec3(0.39, 0.12, 0.39), 0xd7c99d);
            s.taper(q + y(1.06), q + y(1.35), 0.24, 0.09, 4, 0x375569);
        }
    }
    for i in 0..11 {
        for j in -1..=1 {
            let q = at(65. + j as f32 * 2., 145. + i as f32);
            let r = s.random() * 0.14 + 0.82;
            s.taper(
                q - y(0.36),
                q - y(0.015),
                r + 0.1,
                r,
                7,
                [0x919d9a, 0xa7b69c, 0xa29c82][i % 3],
            );
        }
    }
    for i in 0..195 {
        let x = s.random() * 208. - 104.;
        if (x + 25.).abs() < 5. || (x - 65.).abs() < 3.9 {
            continue;
        }
        let p = at(x, if i % 2 == 0 { 145.08 } else { 154.92 });
        let r = s.random() * 0.5 + 0.3;
        s.crown(p - y(0.17), r, [0x364f59, 0x53717b, 0x84948e]);
        if x > 35. && i % 3 == 0 {
            scenery::reeds(s, p);
        }
    }
}

pub(super) fn draw(s: &mut Stonework, region: Region) {
    let (earth, leaf) = match region {
        Region::Frost => ([0xb4cbd1, 0xbdcfd9, 0xc1d7dc], [0x466271, 0x679998]),
        Region::Lake => ([0xb2d4e2, 0xaccfdc, 0xb1cfe0], [0x9e7c56, 0xd1b995]),
        Region::Mine => ([0x454252, 0x494655, 0x4c495a], [0x437c87, 0x589b9d]),
        Region::Ridge => ([0xabb9d3, 0xafc3d0, 0xb0c4d1], [0x596388, 0x777795]),
        Region::Palace => ([0x263951, 0x2c4459, 0x283e58], [0x617d93, 0x6acbce]),
        Region::Skyway => ([0x62847a, 0x738f74, 0x709483], [0x4f8786, 0xf0d682]),
        Region::Stars => ([0x52778e, 0x648899, 0x5b8095], [0x50b9be, 0xf4be61]),
        Region::Tombs => ([0x4a5263, 0x494d59, 0x555767], [0x9a9ba4, 0xb08962]),
        Region::Citadel => ([0x995650, 0x995c56, 0x874b49], [0xc9913a, 0xeeb886]),
        Region::Empyrean => ([0x3b6773, 0x3a7877, 0x416778], [0x63bca9, 0xe9d0b4]),
        Region::Chama => ([0x8da459, 0x99ae61, 0x8ca05e], [0x83a046, 0xc6cb5c]),
        Region::Pine => ([0x496d4e, 0x527954, 0x547250], [0x609146, 0x93ac48]),
        Region::Reed => ([0x789978, 0x80a181, 0x8baf87], [0x8ab766, 0xc1cb80]),
        Region::Canyon => ([0xae5233, 0xb85c3b, 0xb45439], [0xac8434, 0xdb9f4c]),
        Region::Dunes => ([0xe6b766, 0xe5b369, 0xe3b366], [0xbe963d, 0xedce83]),
        Region::Sun => ([0x947352, 0x94774f, 0x9e7956], [0x667853, 0xbbae5e]),
        Region::Gorge => ([0x394361, 0x34415d, 0x3c4f6b], [0x485778, 0x536c9e]),
    };
    for i in -20..20 {
        for j in -2..42 {
            let p = at(i as f32 * 6., j as f32 * 6.) - y(0.083);
            let point = p + at(1. + s.random() * 4., 1. + s.random() * 4.);
            let corners = [p, p + at(6., 0.), p + at(6., 6.), p + at(0., 6.)];
            for k in 0..4 {
                let shade = earth[(3. * s.random()) as usize];
                s.up([point, corners[k], corners[(k + 1) % 4]], shade);
            }
        }
    }
    let arid = matches!(region, Region::Canyon | Region::Dunes | Region::Sun);
    let north = matches!(
        region,
        Region::Frost | Region::Lake | Region::Mine | Region::Ridge | Region::Palace
    );
    let waters = &region.geometry().waters;
    for _ in 0..if arid || north { 1300 } else { 4200 } {
        let p = vec2(s.random() * 210. - 105., s.random() * 240.);
        if waters.iter().any(|lot| lot.contains(p, 0.35)) {
            continue;
        }
        if on_quay(region, p) || clearing(region, p) || near_road(region, p, 0.3) {
            continue;
        }
        let q = at(p.x, p.y) - y(0.071);
        grass(s, q, leaf);
        if s.random() < 0.17 {
            let r = s.random() * 0.6 + 0.16;
            let shades = if north {
                [0x556272, 0x7798a3, 0xabc0c6]
            } else if arid {
                [0x89532c, 0xb17c45, leaf[0]]
            } else {
                [0x366447, 0x528049, leaf[0]]
            };
            s.crown(q, r, shades);
        }
    }
    for (i, &route) in routes(region).iter().enumerate() {
        roadway(s, region, route, -0.049 + i as f32 * 0.005);
    }
    // The paved threshold visually connects to the town. Beyond the ridge the
    // gateway and horizon continue outside the traversable rectangle.
    for z in 0..6 {
        for x in -2_i32..=2 {
            s.block(
                at(x as f32 * 1.88, z as f32 + 0.5) - y(0.092),
                vec3(1.86, 0.16, 0.98),
                [0x8d9c96, 0xb9b7a7, 0xa5b6a5][(z + x + 3) as usize % 3],
            );
        }
    }
    s.ring(at(0., 4.5) - y(0.004), 1.85, 0.09, 24, 0xf4ce78);
    s.ring(at(0., 4.5) - y(0.004), 1.69, 0.035, 24, 0xc39e60);
    for side in [-1., 1.] {
        for i in 0..50 {
            let z = i as f32 * 5. - 3.;
            for p in [at(108. * side, z), at(z - 120., 120. + 123. * side)] {
                if p.x.abs() < 6. && p.z < 0. {
                    continue;
                }
                if north {
                    let h = if region == Region::Ridge { 9. } else { 4. } + s.random() * 4.;
                    structures::cliff(s, p, 7.2, 6.6, h, region);
                    continue;
                }
                if arid {
                    let h = match region {
                        Region::Canyon => 10. + s.random() * 6.,
                        Region::Dunes => 3. + s.random() * 3.,
                        _ => 4. + s.random() * 6.,
                    };
                    if region == Region::Dunes {
                        dunes::ridge(s, p, 10., 8., h);
                    } else {
                        structures::cliff(s, p, 7.5, 6.9, h, region);
                    }
                    continue;
                }
                let h = if region == Region::Gorge { 10. } else { 5. };
                let top = p + y(h * (0.5 + s.random() * 0.75));
                s.taper(p - y(0.5), top, 5., 2.3, 6, 0x53616b);
                s.crown(top, 2.7, [0x3d5e58, 0x537858, 0x71916a]);
            }
        }
    }
    match region {
        Region::Chama => crossings(s),
        Region::Pine => {
            for i in 0..28 {
                s.block(
                    at(-0.1 * i as f32, 15. + i as f32 * 0.49) - y(0.089),
                    vec3(5., 0.16, 0.47),
                    [0x84502b, 0x99623a, 0xa8683a][i % 3],
                );
            }
        }
        Region::Gorge => gorge::pavement(s),
        Region::Canyon => canyon::ground(s),
        Region::Dunes => dunes::ground(s),
        Region::Sun => sun::ground(s),
        Region::Skyway | Region::Stars | Region::Tombs | Region::Citadel | Region::Empyrean => {
            plateau::draw(s, region)
        }
        Region::Frost | Region::Lake | Region::Mine | Region::Ridge | Region::Palace => {
            north::ground(s, region)
        }
        Region::Reed => {
            reed::shore(s);
            for (bank, z, planks, width) in QUAYS {
                for i in 0..planks {
                    let pos = at(bank - width * 0.5 + 0.12, z + i as f32 * 0.53);
                    s.block(
                        pos - y(0.1),
                        vec3(width, 0.18, 0.506),
                        [0xc0824c, 0xa4683a, 0xab7541][i % 3],
                    );
                    if i % 7 == 0 {
                        let q = at(bank + 0.05, pos.z);
                        s.taper(q - y(0.34), q + y(0.49), 0.132, 0.126, 7, 0x703930);
                        s.taper(q + y(0.267), q + y(0.394), 0.141, 0.141, 7, 0xdfc182);
                    }
                }
            }
        }
    }
}
