//! Faceted terraces and mechanic cues use the same local coordinates as the simulation.
use super::{arena::*, *};
use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    scene::{Arenas, Scene},
    town::Visit,
};
use avian3d::prelude::{Collider, RigidBody};
use std::f32::consts::{FRAC_PI_4, TAU};

pub fn colliders(mut cmd: Commands) {
    for t in Trial::ALL {
        let r = t.radius();
        let mut block = |p: Vec3, s: Vec3| {
            cmd.spawn((
                RigidBody::Static,
                Collider::cuboid(s.x, s.y, s.z),
                Transform::from_translation(p + t.origin()),
            ));
        };
        block(vec3(0., -0.5, 0.), vec3(2. * r, 1., 2. * r));
        for sign in [-1., 1.] {
            block(vec3(sign * (r + 0.5), 4., 0.), vec3(1., 12., 2. * r + 2.));
            block(vec3(0., 4., sign * (r + 0.5)), vec3(2. * r, 12., 1.));
        }
    }
}
pub struct Scenery;
impl Plugin for Scenery {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, draw);
    }
}
const GOLD: u32 = 0xffc269;
const JADE: u32 = 0x55f4d4;
const INK: u32 = 0x182b39;
const RED: u32 = 0xff512c;
const BRASS: u32 = 0xad7841;
const WOOD: u32 = 0x793c30;
const WHITE: u32 = 0xfff3cc;
const RIM: u32 = 0x375660;

fn point(p: Vec2) -> Vec3 {
    vec3(p.x, 0., p.y)
}
fn pole(m: &mut Stonework, p: Vec3, h: f32, c: u32) {
    m.taper(p, p + Vec3::Y * 0.32, 0.43, 0.32, 6, INK);
    m.taper(p, p + Vec3::Y * h, 0.18, 0.13, 8, c);
    for y in [0.32, h - 0.16, h] {
        m.taper(
            p + Vec3::Y * y,
            p + Vec3::Y * (y + 0.08),
            0.24,
            0.22,
            8,
            BRASS,
        );
    }
}
fn marker(m: &mut Stonework, p: Vec2, c: u32) {
    let o = point(p);
    m.ring(o + Vec3::Y * 0.05, 1.32, 0.09, 24, c);
    m.ring(o + Vec3::Y * 0.05, 1.47, 0.025, 24, c);
    m.taper(o + Vec3::Y * 2.06, o + Vec3::Y * 2.34, 0., 0.18, 4, c);
    m.taper(o + Vec3::Y * 2.34, o + Vec3::Y * 2.6, 0.18, 0., 4, c);
}
// Keep the silhouette of a walled terrace with a landscape beyond the railing.
fn surround(m: &mut Stonework, t: Trial, r: f32, trim: u32) {
    use crate::court::{lantern, maple, rail};
    let water = match t {
        Snow => 0x263951,
        Flood => 0x365668,
        Sword => 0x413960,
        Wind => 0x364d44,
        _ => 0x236368,
    };
    m.block(vec3(0., -1.04, 0.), vec3(94., 0.3, 94.), water);
    for _ in 0..710 {
        let p = vec3((m.random() - 0.5) * 62., -0.88, (m.random() - 0.5) * 62.);
        if p.xz().abs().max_element() < r {
            continue;
        }
        let w = m.random() * 1.8 + 0.2;
        m.up(
            [p, p + Vec3::X * w, p + vec3(0.04, 0., 0.06)],
            if t == Snow { 0x859db2 } else { 0x5f979b },
        );
    }
    for dir in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let axis = dir.cross(Vec3::Y).abs();
        let origin = dir * (r + 0.12);
        if t != Wind {
            rail(m, origin, axis, 10, 2.);
            // Inlaid border with a continuous gold edge and a broken key pattern.
            for (offset, width, c) in [(0.62, 0.18, INK), (0.81, 0.05, BRASS), (1.5, 0.06, BRASS)] {
                m.block(
                    dir * (r - offset),
                    axis * 2. * (r - offset) + dir.abs() * width + Vec3::Y * 0.032,
                    c,
                );
            }
            for j in -8..=8 {
                let o = dir * (r - 1.13) + axis * j as f32 + Vec3::Y * 0.016;
                m.block(o, axis * 0.71 + dir.abs() * 0.12 + Vec3::Y * 0.02, INK);
                m.block(o, axis * 0.19 + dir.abs() * 0.36 + Vec3::Y * 0.028, BRASS);
            }
        }
        if dir.z > 0. {
            continue;
        }
        for sign in [-1., 1.] {
            let tree = origin + dir * 3.6 + axis * sign * 5.7;
            if t == Snow || t == Sword {
                for k in 0..4 {
                    let p = tree + dir * (k as f32 * 1.3 - 0.7) + axis * (k as f32 - 2.) * 1.7;
                    let h = 3. + m.random() * 3.;
                    m.taper(p - Vec3::Y, p + Vec3::Y * h, 0.38, 0.15, 7, INK);
                    for j in 0..4 {
                        let o = p + Vec3::Y * (0.85 + j as f32 * h * 0.19);
                        let w = 1.46 - 0.22 * j as f32;
                        m.taper(o, o + Vec3::Y * 1.74, w, 0., 7, 0x1a4d5a);
                        m.taper(
                            o + Vec3::Y * 0.25,
                            o + Vec3::Y * 1.85,
                            w * 0.92,
                            0.,
                            7,
                            if t == Snow { 0xa8ccdb } else { 0x7994ad },
                        );
                    }
                }
            } else {
                maple(m, tree, 4.8);
            }
            let o = origin + axis * sign * 2.1;
            m.block(o + Vec3::Y * 2.7, axis * 2.2 + vec3(0.18, 0.16, 0.18), trim);
            for d in [-1., 1.] {
                lantern(m, o + axis * d * 0.83 + Vec3::Y * 2.09, 0.84);
            }
        }
    }
    if t == Wind {
        // A two-tier waystation roof sits behind the arrival circle.
        for x in [-1.9, 1.9] {
            pole(m, vec3(x, 0., 3.6), 2.5, WOOD);
            lantern(m, vec3(x * 0.72, 2., 3.55), 0.93);
            crate::town::props::crate_box(m, vec3(x * 1.46, 0., 3.55), 0.86);
        }
        for i in 0..6 {
            let p = vec3(0., 2.52 + i as f32 * 0.15, 3.6);
            m.block(
                p,
                vec3(5.6 - i as f32 * 0.33, 0.15, 2. - i as f32 * 0.32),
                if i == 0 { BRASS } else { INK },
            );
            for sign in [-1., 1.] {
                m.block(
                    p + Vec3::X * sign * (2.7 - i as f32 * 0.16),
                    vec3(0.22, 0.38, 2. - i as f32 * 0.32),
                    RIM,
                );
            }
        }
    }
}

fn ground(t: Trial) -> Mesh {
    let mut m = Stonework::default();
    let r = t.radius();
    let n = r as i32;
    let (floor, trim) = [
        (0x436675, 0x368683),
        (0x704537, 0xa84829),
        (0x425775, 0x34568a),
        (0x434972, 0x8872bb),
        (0x3b555e, 0xa03229),
        (0x476458, 0x7c3a28),
    ][t as usize];
    m.block(vec3(0., -1.1, 0.), vec3(2. * r, 2., 2. * r), INK);
    for x in -n..n {
        for z in -n..n {
            let p = vec3(x as f32 + 0.5, -0.055, z as f32 + 0.5);
            let tint = floor + 0x030303 * ((m.random() * 5.) as u32);
            if t == Wind {
                let a = p + Vec3::Y * 0.05;
                let u = Vec3::X * 0.5;
                let v = Vec3::Z * 0.5;
                m.up([a - u - v, a + u - v, a + u + v], tint);
                m.up([a - u - v, a + u + v, a - u + v], tint + 0x030301);
            } else if t == Ink && p.z.abs() < 3. {
                m.block(p, vec3(1., 0.1, 1.), 0x174961);
                if p.x.abs() < 2. {
                    m.block(p + Vec3::Y * 0.02, vec3(0.993, 0.1, 0.95), 0x98633a);
                }
            } else {
                m.block(p, vec3(0.975, 0.1, 0.975), tint);
                if t == Snow && m.random() < 0.27 {
                    let q = p + Vec3::Y * 0.057;
                    m.up(
                        [q - Vec3::X * 0.5, q + Vec3::X * 0.5, q + Vec3::Z * 0.15],
                        0x7898b0,
                    );
                }
            }
        }
    }
    surround(&mut m, t, r, trim);
    for direction in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
        let sideways = direction.cross(Vec3::Y);
        let o = direction * (r + 0.12);
        m.block(o, sideways.abs() * r * 2. + vec3(0.34, 0.54, 0.34), INK);
        m.block(
            o + Vec3::Y * 0.26,
            sideways.abs() * r * 2. + vec3(0.38, 0.05, 0.38),
            BRASS,
        );
        for i in (-n..n).step_by(4) {
            let p = o + sideways * i as f32;
            let h = if direction.z > 0. { 0.7 } else { 2.4 };
            pole(&mut m, p, h, trim);
            let tip = p + Vec3::Y * (h + 0.08);
            m.taper(tip, tip + Vec3::Y * 0.36, 0.2, 0.19, 6, GOLD);
            m.taper(
                tip + Vec3::Y * 0.36,
                tip + Vec3::Y * 0.64,
                0.46,
                0.06,
                6,
                INK,
            );
        }
        // A receding row of mountain spires frames the open skyline.
        for i in 0..23 {
            let p = o + direction * (5. + m.random() * 8.) + sideways * (i as f32 - 11.) * 3.
                - Vec3::Y * 9.;
            let h = if direction.z > 0. {
                6.
            } else {
                9. + m.random() * 9.
            };
            let top = p + Vec3::Y * h;
            m.taper(p, top, 4.5, 1., 6, RIM);
            m.taper(
                top,
                top + Vec3::Y * 1.7,
                1.14,
                0.,
                6,
                if t == Snow { 0xc8e5ed } else { 0x467172 },
            );
        }
    }
    match t {
        Wind => {
            for c in CAMPS {
                let p = point(c);
                let side = Vec3::Y.cross(p.normalize()) * 1.4;
                let d = Vec3::Y * 0.009;
                m.up([d + side, d - side, d + p + side], 0x987951);
                m.up([d - side, d + p - side, d + p + side], 0x987951);
                for j in [-1., 1.] {
                    for n in 1..10 {
                        let p = p * (n as f32 * 0.094)
                            + side * j * (0.72 + m.random() * 0.31)
                            + Vec3::Y * 0.025;
                        m.up(
                            [p - side * 0.22, p + side * 0.22, p + point(c) * 0.024],
                            0xb69361,
                        );
                    }
                    let q = p + side * j * 2.;
                    pole(&mut m, q, 2.5, WOOD);
                    m.block(
                        q + vec3(0.6, 1.82, 0.),
                        vec3(1., 0.9, 0.06),
                        if c.x == 0. { 0xb43121 } else { 0x2c6277 },
                    );
                }
                m.ring(p + Vec3::Y * 0.03, 6.95, 0.12, 32, BRASS);
            }
            m.ring(Vec3::Y * 0.02, 2., 0.21, 24, GOLD);
            for _ in 0..150 {
                let p = polar(m.random() * TAU) * (5. + m.random() * 23.);
                if CAMPS.iter().any(|&c| {
                    p.xz().distance(c) < 7. || p.xz().normalize().dot(c.normalize()) > 0.9
                }) {
                    continue;
                }
                let w = 0.22 + m.random() * 0.54;
                m.taper(p, p + Vec3::Y * w, w, 0.4 * w, 5, 0x394950);
                for j in 0..7 {
                    let d = polar(m.random() * TAU);
                    let o = p + d * (w + m.random() * 0.42);
                    let h = 0.24 + m.random() * 0.42;
                    m.taper(
                        o,
                        o + Vec3::Y * h + d * 0.18,
                        0.078,
                        0.,
                        4,
                        if j % 2 == 0 { 0x99ad58 } else { 0x96be91 },
                    );
                }
            }
        }
        Ink => {
            for sign in [-1., 1.] {
                m.block(vec3(1.94 * sign, 0.12, 0.), vec3(0.14, 0.28, 6.), BRASS);
                for z in [-3., 0., 3.] {
                    pole(&mut m, vec3(2. * sign, 0., z), 0.68, WOOD);
                }
            }
        }
        Flood => {
            for x in [-5., 0., 5.] {
                for sign in [-1., 1.] {
                    pole(&mut m, vec3(x + sign * 1.55, 0., -9.6), 3.2, WOOD);
                }
                m.block(vec3(x, 3.2, -9.6), vec3(4., 0.42, 0.96), INK);
                for i in -3..=3 {
                    m.block(
                        vec3(x + i as f32 * 0.4, 1.42, -9.66),
                        vec3(0.18, 2.84, 0.15),
                        BRASS,
                    );
                }
            }
        }
        Snow => {
            for f in FIRES {
                let p = point(f);
                pole(&mut m, p, 0.87, RIM);
                m.taper(p + Vec3::Y * 0.92, p + Vec3::Y * 1.3, 0.23, 0.63, 8, INK);
            }
        }
        Sword | Tower => {
            for a in [1., 3.75, 4., 6.4, 7., 8.8] {
                m.ring(Vec3::Y * 0.01, a, 0.07, 64, BRASS);
            }
            for i in 0..32 {
                let p = polar(TAU * i as f32 / 32.) * 6.72;
                m.block(
                    p,
                    vec3(0.15, 0.04, 0.15),
                    if i % 4 == 0 { GOLD } else { INK },
                );
            }
        }
    }
    m.finish()
}

fn signals(t: Trial, r: &Run) -> Mesh {
    let mut m = Stonework::default();
    let y = Vec3::Y;
    if r.lanes(t) && r.tick % 160 <= 132 {
        let x = r.lane();
        let impact = r.tick % 160 >= 120;
        let c = if impact { 0x95eaff } else { RED };
        for sign in [-1., 1.] {
            m.block(vec3(x + 1.35 * sign, 0.04, 0.), vec3(0.07, 0.02, 20.), c);
        }
        for i in -9..=9 {
            m.block(
                vec3(x, 0.05, i as f32),
                vec3(
                    2.7,
                    if impact { 0.35 } else { 0.02 },
                    if impact { 0.87 } else { 0.09 },
                ),
                c,
            );
        }
    }
    match t {
        Ink if r.exploring() => {
            for (i, p) in LAMPS.into_iter().enumerate() {
                if r.stage & (1 << i) != 0 {
                    continue;
                }
                marker(&mut m, p, GOLD);
                let q = point(p);
                pole(&mut m, q, 0.68, INK);
                m.taper(q + y * 0.74, q + y * 1.56, 0.42, 0.48, 8, GOLD);
                m.taper(q + y * 1.56, q + y * 1.92, 0.73, 0.1, 8, INK);
                for j in 0..8 {
                    let a = polar(j as f32 * FRAC_PI_4) * 0.45;
                    m.block(q + a + y * 1.2, vec3(0.06, 0.89, 0.06), INK);
                }
            }
            for j in -3..=3 {
                m.block(
                    vec3(0., 0.06, j as f32 * 0.92),
                    vec3(3.78, 0.045, 0.1),
                    if r.tide() || r.stage != 3 { RED } else { JADE },
                );
            }
            if r.tide() {
                for j in -4..=4 {
                    m.block(
                        vec3(0., 0.2, j as f32 * 0.68),
                        vec3(19.9, 0.18, 0.38),
                        0x479ac7,
                    );
                }
            }
        }
        Flood if r.exploring() => {
            for (i, g) in GATES.into_iter().enumerate() {
                let q = point(g);
                let c = if i == r.stage as usize {
                    marker(&mut m, g, GOLD);
                    GOLD
                } else if i < r.stage as usize {
                    JADE
                } else {
                    RIM
                };
                pole(&mut m, q, 0.76, WOOD);
                m.taper(q + y * 0.78, q + y, 0.78, 0.78, 8, c);
                m.taper(q + y, q + y * 1.25, 0.25, 0.22, 8, INK);
            }
        }
        Snow => {
            let p = point(FIRES[r.stage as usize]);
            m.ring(p + y * 0.02, 4., 0.12, 40, GOLD);
            for i in 0..5 {
                let q = p + polar(i as f32 * 1.25) * 0.27 + y * 1.27;
                m.taper(
                    q,
                    q + y * (1.32 - i as f32 * 0.13),
                    0.24,
                    0.,
                    5,
                    if i % 2 == 0 { GOLD } else { RED },
                );
            }
            for sign in [-1., 1.] {
                let q = p + Vec3::X * 2.3 * sign;
                let lit = q.xz() == r.flag();
                if lit && r.exploring() {
                    marker(&mut m, q.xz(), GOLD);
                }
                pole(&mut m, q, 1.94, INK);
                m.block(
                    q + vec3(0.54 * sign, 1.46, 0.),
                    vec3(0.86, 0.91, 0.06),
                    if lit { GOLD } else { 0x3c546d },
                );
            }
        }
        Sword if r.exploring() => {
            marker(&mut m, r.seal(), JADE);
            let a = r.seal().to_angle();
            for i in 0..48 {
                let p = polar(a + (i as f32 - 6.) * TAU / 48.) * 8.6;
                let q = polar(a + (i as f32 - 5.) * TAU / 48.) * 8.6;
                let c = if i < 12 { JADE } else { RED };
                let d = y * 0.03;
                m.up([d + p, d + q, d + p * 0.94], c);
                m.up([d + q, d + q * 0.94, d + p * 0.94], c);
                if i % 3 == 0 {
                    m.up([d, d + p, d + p * 0.98 + q * 0.04], c);
                }
                if i % 12 == 0 {
                    m.up([d, d + p, d + p * 0.98 + q * 0.12], GOLD);
                }
            }
        }
        Wind => {
            for (i, c) in CAMPS.into_iter().enumerate() {
                marker(
                    &mut m,
                    c,
                    if r.cooldown[i] > 0 {
                        RIM
                    } else if i == 2 {
                        RED
                    } else {
                        GOLD
                    },
                );
            }
        }
        _ => {}
    }
    // Permanent north threshold keeps even an idle signals mesh nonempty.
    m.block(
        vec3(0., 0.04, -t.radius() + 0.4),
        vec3(2., 0.02, 0.12),
        WHITE,
    );
    m.finish()
}

#[derive(Default, PartialEq)]
struct SignalState {
    stage: u8,
    exploring: bool,
    right: bool,
    high_water: bool,
    safe_sector: u32,
    lane: Option<(u32, bool, bool)>,
    camps: [bool; 3],
}
#[derive(Default)]
struct DisplayState {
    scene: Option<Scene>,
    entities: Vec<Entity>,
    signal: Option<Handle<Mesh>>,
    key: SignalState,
}
fn draw(
    mut cmd: Commands,
    v: Single<&Visit, With<LocalPlayer>>,
    arenas: Res<Arenas>,
    mut state: Local<DisplayState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if state.scene != Some(v.scene) {
        for e in state.entities.drain(..) {
            cmd.entity(e).despawn();
        }
        state.scene = Some(v.scene);
        state.signal = None;
    }
    let Scene::Trial(_, t) = v.scene else { return };
    let Some(r) = &arenas.get(v.scene).trial else {
        return;
    };
    let key = SignalState {
        stage: r.stage,
        exploring: r.exploring(),
        right: r.right,
        high_water: t == Ink && r.tide(),
        safe_sector: if t == Sword { r.tick / 240 % 4 } else { 0 },
        lane: if r.lanes(t) {
            Some((r.tick / 160 % 4, r.tick % 160 >= 120, r.tick % 160 > 132))
        } else {
            None
        },
        camps: r.cooldown.map(|c| c > 0),
    };
    if let Some(mesh) = &state.signal {
        if key != state.key {
            *meshes.get_mut(mesh).unwrap() = signals(t, r);
            state.key = key;
        }
        return;
    }
    state.key = key;
    for unlit in [false, true] {
        let mesh = meshes.add(if unlit { signals(t, r) } else { ground(t) });
        if unlit {
            state.signal = Some(mesh.clone());
        }
        let mat = materials.add(StandardMaterial {
            unlit,
            perceptual_roughness: 0.95,
            ..default()
        });
        state.entities.push(
            cmd.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                Transform::from_translation(t.origin()),
            ))
            .id(),
        );
    }
}
