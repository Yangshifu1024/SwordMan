use avian3d::prelude::*;
use bevy::{mesh::PrimitiveTopology, prelude::*};

const SIDES: f32 = 9.;
const NORTH: f32 = -6.2;
const SOUTH: f32 = 7.8;
const DECKS: [(f32, f32); 2] = [(-5.35, 1.), (5.35, 2.15)];
const WIDTH: f32 = 4.4;
const DEPTH: f32 = 4.;
const Z: f32 = NORTH + DEPTH * 0.5;

pub fn colliders(mut cmd: Commands) {
    let mut block = |x, y, z, w, h, d| {
        cmd.spawn((
            RigidBody::Static,
            Collider::cuboid(w, h, d),
            Transform::from_xyz(x, y, z),
        ));
    };
    block(0., -0.5, 0.8, 18., 1., 14.);
    for x in [-SIDES - 0.5, SIDES + 0.5] {
        block(x, 4., 0.8, 1., 10., 16.);
    }
    for z in [NORTH - 0.5, SOUTH + 0.5] {
        block(0., 4., z, 18., 10., 1.);
    }
    for (x, h) in DECKS {
        block(x, h * 0.5, Z, WIDTH, h, DEPTH);
    }
}

pub(crate) fn height(p: Vec2) -> f32 {
    DECKS
        .iter()
        .find(|(x, _)| (p.x - x).abs() <= WIDTH / 2. && (p.y - Z).abs() <= DEPTH / 2.)
        .map_or(0., |&(_, h)| h)
}

pub(crate) mod geometry;
use geometry::{Stonework, polar};
use std::f32::consts::{FRAC_PI_2, TAU};

const INK: u32 = 0x233348;
const BLUE: u32 = 0x37566b;
const BRASS: u32 = 0xe5aa56;
const WOOD: u32 = 0x6e332d;
const RED: u32 = 0xbb4830;
const JADE: u32 = 0x36777a;

pub fn build(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut s = Stonework::default();
    paving(&mut s);
    for (x, h) in DECKS {
        terrace(&mut s, x, h);
    }
    surroundings(&mut s);
    gate(&mut s);
    for d in [-1., 1.] {
        // Accents sit beyond the rail so they never occlude the jump path.
        for z in [-1.3, 2.95, 7.33] {
            let p = vec3(d * 9.24, 0., z);
            s.block(p + Vec3::Y * 1.26, vec3(0.2, 2.52, 0.2), RED);
            s.block(p + Vec3::Y * 2.55, vec3(0.34, 0.15, 1.83), INK);
            s.block(p + Vec3::Y * 2.42, vec3(0.27, 0.12, 1.82), BRASS);
            for side in [-1., 1.] {
                lantern(&mut s, p + vec3(0., 1.78, 0.61 * side), 0.89);
            }
        }
    }
    cmd.spawn((
        Mesh3d(meshes.add(s.finish())),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.94,
            reflectance: 0.18,
            ..default()
        })),
    ));
}

fn paving(s: &mut Stonework) {
    s.block(vec3(0., -0.69, 0.8), vec3(18.6, 1.28, 14.6), 0x708695);
    for j in 0..14 {
        let mut left = -9.;
        for i in 0..=12 {
            let width = if j % 2 == 1 && (i == 0 || i == 12) {
                0.75
            } else {
                1.5
            };
            if left >= 9. {
                break;
            }
            let center = vec3(left + width * 0.5, -0.06, j as f32 - 5.7);
            let palette = if center.x.abs() > 7.4 || j == 0 || j == 13 {
                [0x547185, 0x567c8b, 0x526d80, 0x60828f, 0x60788b]
            } else {
                [0x899da7, 0x8aa4af, 0x90a3ad, 0x869ca7, 0x91a9b1]
            };
            let tint = palette[(s.random() * 5.) as usize % 5];
            s.block(center, vec3(width - 0.018, 0.12, 0.982), tint);
            left += width;
        }
    }
    for sign in [-1., 1.] {
        for (x, w, color) in [
            (7.29, 0.20, BLUE),
            (7.18, 0.028, BRASS),
            (7.45, 0.055, JADE),
        ] {
            s.block(vec3(sign * x, 0.004, 0.8), vec3(w, 0.01, 14.), color);
        }
        for z in [-1.24, 0.9, 3.04, 5.18] {
            let c = vec3(sign * 7.94, 0.014, z);
            s.ring(c, 0.46, 0.054, 4, BRASS);
            s.ring(c, 0.21, 0.205, 4, JADE);
        }
        for n in 0..17 {
            let p = vec3(sign * 7.31, 0.016, n as f32 * 0.49 - 1.36);
            s.quad(
                [
                    p - Vec3::X * 0.07,
                    p + Vec3::Z * 0.15,
                    p + Vec3::X * 0.07,
                    p - Vec3::Z * 0.15,
                ],
                1.,
                BRASS,
            );
        }
    }
    // Brass threads and a stylised sun rose inlaid into the sparring circle.
    let c = Vec3::Y * 0.008;
    for (r, w, color) in [
        (2.86, 0.035, JADE),
        (2.77, 0.12, BLUE),
        (2.68, 0.025, BRASS),
        (2.08, 0.044, JADE),
    ] {
        s.ring(c, r, w, 64, color);
    }
    for n in 0..16 {
        let a = n as f32 * TAU / 16.;
        let (axis, side) = (polar(a), polar(a + FRAC_PI_2));
        let end = c + axis * if n % 4 == 0 { 3.17 } else { 2.61 };
        let mid = c + axis * 2.32;
        let tip = c + axis * if n % 4 == 0 { 1.35 } else { 2.13 };
        for (v, tint) in [
            (0.14, 0x58828a),
            (-0.14, if n % 4 == 0 { BRASS } else { 0x779ba0 }),
        ] {
            s.up(
                [tip, mid + side * v, end].map(|p| p + Vec3::Y * 0.006),
                tint,
            );
        }
    }
    for i in [-1., 1.] {
        for x in [8.37, 8.5] {
            s.block(vec3(i * x, 0.005, 0.8), vec3(0.045, 0.015, 13.), JADE);
        }
        for z in [6.4, 6.55] {
            s.block(
                vec3(0., 0.005, 0.8 + i * z),
                vec3(16.75, 0.015, 0.046),
                JADE,
            );
        }
    }
    for _ in 0..205 {
        let x = s.random() * 18. - 9.;
        let z = s.random() * 14. - 6.2;
        if x * x + z * z < 9. || (x.abs() < 6.8 && z.abs() < 4. && s.random() < 0.82) {
            continue;
        }
        let c = vec3(x, 0.018, z);
        let a = s.random() * TAU;
        let v = polar(a) * (0.048 + s.random() * 0.085);
        let u = polar(a + FRAC_PI_2) * 0.042;
        let tint = if s.random() > 0.45 {
            0xdf5626
        } else {
            0xf7a139
        };
        s.up([c - v, c + v, c + u], tint);
        s.up([c - v, c + v, c - u], 0xba512d);
    }
}

fn terrace(s: &mut Stonework, x: f32, h: f32) {
    let pos = |y| vec3(x, y, Z);
    s.block(pos(h / 2.), vec3(WIDTH - 0.1, h - 0.04, DEPTH - 0.1), BLUE);
    for (y, height, tint) in [
        (0.12, 0.24, INK),
        (0.24, 0.046, BRASS),
        (h - 0.3, 0.2, INK),
        (h - 0.17, 0.052, BRASS),
    ] {
        s.block(pos(y), vec3(WIDTH, height, DEPTH), tint);
    }
    for i in 0..4 {
        for j in 0..4 {
            let p = pos(h - 0.08) + vec3((i as f32 - 1.5) * WIDTH / 4., 0., j as f32 - 1.5);
            s.block(
                p,
                vec3(WIDTH / 4. - 0.014, 0.16, 0.987),
                if (i + j) % 2 == 0 { 0x668987 } else { 0x709590 },
            );
        }
    }
    for dx in [-1., 1.] {
        for dz in [-1., 1.] {
            let corner = pos(h / 2.) + vec3(dx * 2., 0., dz * 1.8);
            s.block(corner, vec3(0.39, h - 0.12, 0.39), 0x577082);
            s.block(corner.with_y(h - 0.11), vec3(0.4, 0.23, 0.4), BRASS);
        }
    }
    for d in [-1., 1.] {
        for dx in [1.27, 1.46] {
            let p = pos(h * 0.47) + vec3(d * dx, 0., 1.973);
            s.block(p, vec3(0.086, h - 0.59, 0.065), JADE);
        }
        let p = pos(h * 0.47) + vec3(d * 1.365, 0., 2.013);
        s.quad(
            [
                p - Vec3::X * 0.2,
                p - Vec3::Y * 0.125,
                p + Vec3::X * 0.2,
                p + Vec3::Y * 0.125,
            ],
            1.,
            BRASS,
        );
    }
    let n = if h > 1.5 { 2 } else { 1 };
    // Read from either side of the jump. The tall terrace bears two gold chevrons.
    s.ring(pos(h + 0.009), 1.19, 0.1, 8, BLUE);
    s.ring(pos(h + 0.009), 1.27, 0.03, 8, BRASS);
    for i in 0..n {
        let off = (i as f32 - (n - 1) as f32 * 0.5) * 0.5;
        for (p, up, right) in [
            (pos(h + 0.013) + Vec3::Z * off, Vec3::NEG_Z, Vec3::X),
            (
                pos(if n == 1 { 0.425 } else { h * 0.53 - off }) + Vec3::Z * 2.01,
                Vec3::Y,
                Vec3::X,
            ),
        ] {
            for dir in [-1., 1.] {
                let up = if n == 1 && up == Vec3::Y {
                    up * 0.58
                } else {
                    up
                };
                let end = p + dir * right * 0.57 - up * 0.24;
                let top = p + up * 0.12;
                s.quad([end, top, top + up * 0.18, end + up * 0.12], -dir, 0xffcf67);
            }
        }
    }
}

fn gate(s: &mut Stonework) {
    let z = NORTH - 0.82;
    for dir in [-1., 1.] {
        let column = |y| vec3(dir * 1.9, y, z);
        s.block(column(1.72), vec3(0.39, 3.44, 0.39), RED);
        for (y, w, h, tint) in [
            (0.28, 0.8, 0.56, INK),
            (0.61, 0.54, 0.12, BRASS),
            (2.72, 0.5, 0.14, BRASS),
            (3.39, 0.58, 0.27, WOOD),
        ] {
            s.block(column(y), vec3(w, h, w), tint);
        }
        lantern(s, vec3(dir * 2.52, 2.21, z + 0.57), 1.25);
    }
    s.block(vec3(0., 3.1, z), vec3(5.65, 0.39, 0.47), RED);
    s.block(vec3(0., 3.43, z), vec3(6.03, 0.18, 0.63), WOOD);
    s.block(vec3(0., 2.94, z), vec3(5.74, 0.06, 0.48), BRASS);
    s.block(vec3(0., 3.09, z + 0.27), vec3(1.48, 0.77, 0.12), BRASS);
    s.block(vec3(0., 3.09, z + 0.35), vec3(1.37, 0.68, 0.12), INK);
    for x in [-0.32, 0., 0.32] {
        let p = vec3(x, 3.09, z + 0.415);
        s.quad(
            [
                p - Vec3::X * 0.12,
                p - Vec3::Y * 0.21,
                p + Vec3::X * 0.12,
                p + Vec3::Y * 0.21,
            ],
            1.,
            BRASS,
        );
    }
    // Segmented tile courses with lifted outer eaves.
    let roof = |u: f32, v: f32| {
        vec3(
            u * (2.84 + 0.44 * v.abs()),
            3.62 + 0.44 * u.powi(6) + 0.86 * (1. - v.abs()).powi(2),
            z + v * 1.03,
        )
    };
    for i in 0..26 {
        let a = i as f32 / 13. - 1.;
        let b = a + 1. / 13.;
        for j in 0..8 {
            let u = j as f32 / 4. - 1.;
            let v = u + 0.25;
            let color = [INK, BLUE, 0x293f55, 0x2b4d62][(i + j % 2) % 4];
            s.quad([roof(a, u), roof(a, v), roof(b, v), roof(b, u)], 1., color);
        }
        for v in [-1., 1.] {
            let (p, q) = (roof(a, v), roof(b, v));
            s.quad([p, q, q - Vec3::Y * 0.12, p - Vec3::Y * 0.12], -v, BRASS);
        }
        let (p, q) = (roof(a, 0.), roof(b, 0.));
        s.quad([p, q, q + Vec3::Y * 0.16, p + Vec3::Y * 0.16], 1., BRASS);
    }
}

pub(crate) fn lantern(s: &mut Stonework, p: Vec3, scale: f32) {
    let point = |y| p + Vec3::Y * y * scale;
    for (y, h, r, tint) in [
        (0.35, 0.41, 0.022, WOOD),
        (0.27, 0.12, 0.18, BRASS),
        (-0.31, 0.63, 0.255, 0xf44f27),
        (-0.04, 0.13, 0.261, 0xffb442),
        (-0.4, 0.09, 0.18, BRASS),
        (-0.73, 0.33, 0.05, RED),
    ] {
        s.taper(point(y), point(y + h), r * scale, r * scale, 8, tint);
    }
}

pub(crate) fn maple(s: &mut Stonework, base: Vec3, height: f32) {
    let p = base + Vec3::Y * height;
    let fork = base + Vec3::Y * height * 0.56 + Vec3::X * 0.24;
    s.taper(base, fork, 0.48, 0.23, 8, 0x503331);
    for n in 0..8 {
        let a = n as f32 * 2.4 + base.z;
        let v = p + polar(a) * (0.32 * height) - Vec3::Y * (n as f32 * 0.18);
        s.taper(fork, v, 0.19, 0.046, 6, WOOD);
        let colors = if n % 2 == 0 {
            [0x933331, 0xdf4622, 0xed6432]
        } else {
            [0x892737, 0xb9312c, 0xe54c29]
        };
        let size = 0.21 + s.random() * 0.11;
        s.crown(v, height * size, colors);
    }
    s.crown(
        p + Vec3::Y * 0.34,
        height * 0.29,
        [0xb93828, 0xff7225, 0xf79233],
    );
}

fn surroundings(s: &mut Stonework) {
    // A quiet jade lake frames the yard even at the limits of camera travel.
    s.block(vec3(0., -1.52, 0.), vec3(120., 0.4, 120.), 0x3e9297);
    for _ in 0..660 {
        let p = vec3(46. * s.random() - 23., -1.30, 40. * s.random() - 20.);
        if p.z > -6.6 && p.z < 8. && p.x.abs() < 9.3 {
            continue;
        }
        let len = 0.22 + s.random() * 1.61;
        s.up(
            [p, p + vec3(len, 0., 0.), p + vec3(len * 0.35, 0., 0.063)],
            0x86d0c3,
        );
    }
    for k in 0..24 {
        let p = vec3(k as f32 * 2. - 23., -1.34, -11. - s.random() * 2.);
        let size = 1.5 + s.random() * 2.1;
        s.crown(p, size, [INK, 0x46767c, 0x6e9d8c]);
        s.crown(
            p + Vec3::Y * size * 0.4,
            size * 0.72,
            [0x105053, 0x227269, 0x6ba26b],
        );
    }
    for dir in [-1., 1.] {
        for (z, h) in [(-7.4, 3.3), (-1.7, 2.55), (3.4, 3.2), (8.2, 3.25)] {
            let p = vec3(dir * 11.45, -1.36, z);
            s.crown(p, 2.4, [INK, BLUE, 0x769e89]);
            maple(s, p + Vec3::Y * 0.65, h + 1.1);
        }
        maple(s, vec3(dir * 6.55, -1.24, -8.45), 5.72);
        for k in 0..11 {
            let p = vec3(
                dir * (9.67 + s.random() * 0.43),
                -0.71,
                k as f32 * 1.41 - 6.1,
            );
            s.crown(p, 1.15, [INK, BLUE, 0x5e827e]);
            s.crown(p + Vec3::Y * 0.49, 0.82, [0x154949, 0x307259, 0x7ba355]);
        }
        for (center, z) in [(4.54, NORTH - 0.24), (4.54, SOUTH + 0.24)] {
            rail(s, vec3(dir * center, 0., z), Vec3::X, 6, 1.51);
        }
        rail(s, vec3(dir * 9.17, 0., 0.8), Vec3::Z, 9, 1.61);
    }
}

pub(crate) fn rail(s: &mut Stonework, mid: Vec3, axis: Vec3, count: usize, spacing: f32) {
    let length = count as f32 * spacing;
    for (y, h, tint) in [
        (0.11, 0.21, INK),
        (0.4, 0.09, WOOD),
        (0.69, 0.12, RED),
        (0.766, 0.035, BRASS),
    ] {
        s.block(mid + Vec3::Y * y, axis * length + vec3(0.12, h, 0.12), tint);
    }
    for i in 0..=count {
        let p = mid + axis * (i as f32 * spacing - length * 0.5);
        s.block(p + Vec3::Y * 0.48, vec3(0.17, 0.96, 0.17), WOOD);
        s.block(p + Vec3::Y * 0.91, vec3(0.24, 0.1, 0.24), BRASS);
        s.taper(p + Vec3::Y * 0.96, p + Vec3::Y * 1.09, 0.19, 0.04, 4, INK);
    }
}
