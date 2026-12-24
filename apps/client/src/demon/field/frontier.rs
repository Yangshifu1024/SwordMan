//! Chixia caravan ambushers. The same five rigid parts are used in every
//! field, with +X forward and +Z on the weapon side of the rig.
use super::{
    regional::{band, shaft},
    *,
};
use crate::enemy::Demon;
use std::f32::consts::TAU;

mod canyon;
mod dunes;
pub(in crate::demon) mod leader;
pub(in crate::demon) mod north;
pub(in crate::demon) mod sky;
mod sun;
mod sun_lord;

const INDIGO: u32 = 0x1e2d49;
const PORCELAIN: u32 = 0x4ed6cf;
const BRASS: u32 = 0xc58039;
const DARK_BRASS: u32 = 0x6e402d;
const SAND: u32 = 0xffda95;
const IVORY: u32 = 0xffefc5;
const STEEL_BLUE: u32 = 0x527991;
const BLADE: u32 = 0xd8f7fb;
const CARMINE: u32 = 0xb93a30;
const GRIP: Vec3 = vec3(0.39, -0.215, 0.);
const BOTH: [f32; 2] = [-1., 1.];

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part) -> bool {
    match k {
        CliffBlade | CliffDart | CliffChief => canyon::draw(s, k, part),
        SandRam | Blowgun | DuneChief => dunes::draw(s, k, part),
        BronzeGuard | SunMirror | SealKeeper => sun::draw(s, k, part),
        SunLord => sun_lord::draw(s, part),
        _ if sky::draw(s, k, part, 1) => {}
        _ => return north::draw(s, k, part) || leader::draw(s, k, part, false),
    }
    true
}

// The animation reads the committed attack, never changes a collision shape
// and cannot turn an attack's warning once the wind-up starts.
#[derive(Clone, Copy)]
struct Motion {
    bob: f32,
    step: f32,
    lift: f32,
    hit: f32,
    flash: f32,
}

pub(in crate::demon) fn pose(
    m: &Demon,
    part: Part,
    step: f32,
    bob: f32,
    lift: f32,
    hit: f32,
    flash: f32,
) -> Option<Transform> {
    let motion = Motion {
        bob,
        step,
        lift,
        hit,
        flash,
    };
    match m.kind.base() {
        CliffBlade | CliffDart | CliffChief => canyon::pose(m, part, motion),
        SandRam | Blowgun | DuneChief => dunes::pose(m, part, motion),
        BronzeGuard | SunMirror | SealKeeper => sun::pose(m, part, motion),
        SunLord => sun_lord::pose(m, part, motion),
        _ if sky::belongs(m.kind) => Some(sky::pose(m, part, motion, 0.)),
        _ => north::pose(m, part, motion),
    }
}

fn pivot(at: Vec3, roll: f32, yaw: f32) -> Transform {
    Transform::from_translation(at)
        .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(roll))
}

fn shoulder(side: f32, motion: Motion, roll: f32, yaw: f32) -> Transform {
    pivot(
        vec3(0., 0.99 + motion.bob, 0.425 * side),
        roll - 0.16 * side * motion.step,
        yaw,
    )
}

fn human(s: &mut Stonework, part: Part, cloth: u32, wrap: u32, heavy: bool) {
    let shoulder = if heavy { 0.417 } else { 0.334 };
    match part {
        Part::Body => {
            band(s, -0.154, 0.315, shoulder + 0.012, 0.254, cloth);
            band(s, -0.179, 0.048, shoulder + 0.03, shoulder + 0.011, wrap);
            band(s, 0.117, 0.493, 0.26, shoulder, cloth);
            band(s, 0.073, 0.124, 0.307, 0.31, INK);
            band(s, 0.123, 0.027, 0.314, 0.317, BRASS);
            s.block(vec3(0.32, 0.125, 0.), vec3(0.059, 0.132, 0.152), GOLD);
            shaft(
                s,
                vec3(0.221, 0.61, -0.204),
                vec3(0.304, 0.201, 0.143),
                0.058,
                0.042,
                DARK_BRASS,
            );
            band(s, 0.589, 0.139, shoulder + 0.021, 0.224, wrap);
            band(s, 0.693, 0.415, 0.206, 0.271, INK);
            band(s, 0.74, 0.13, 0.224, 0.258, cloth);
            for side in BOTH {
                s.block(
                    vec3(0.242, 0.91, side * 0.103),
                    vec3(0.056, 0.043, 0.105),
                    IVORY,
                );
                if heavy {
                    let a = vec3(0., 0.511, side * 0.407);
                    shaft(
                        s,
                        a,
                        a + vec3(-0.06, 0.203, side * 0.073),
                        0.242,
                        0.18,
                        wrap,
                    );
                    shaft(s, a, a + Vec3::Y * 0.051, 0.248, 0.247, BRASS);
                }
            }
        }
        Part::Arm(_) => {
            let bend = vec3(0.137, -0.261, 0.);
            shaft(
                s,
                Vec3::ZERO,
                bend,
                if heavy { 0.171 } else { 0.147 },
                0.112,
                cloth,
            );
            shaft(s, bend, GRIP, 0.138, 0.094, INDIGO);
            shaft(
                s,
                bend.lerp(GRIP, 0.38),
                bend.lerp(GRIP, 0.69),
                0.13,
                0.111,
                wrap,
            );
            s.block(GRIP, vec3(0.164, 0.183, 0.16), INK);
        }
        Part::Boot(_) => {
            band(s, -0.235, 0.334, 0.117, 0.157, INDIGO);
            band(s, -0.385, 0.19, 0.091, 0.131, DARK_BRASS);
            band(s, -0.235, 0.069, 0.133, 0.135, wrap);
            s.block(vec3(0.054, -0.405, 0.), vec3(0.339, 0.145, 0.197), INK);
        }
    }
}

// A profiled blade, or a folded banner. Each row is a horizontal section
// from dark spine to sharpened edge. The spine may curve away from the grip.
fn edge(
    s: &mut Stonework,
    origin: Vec3,
    sections: &[(f32, f32, f32)],
    depth: f32,
    back: u32,
    front: u32,
) {
    let row = |(y, x, width): (f32, f32, f32)| {
        [
            origin + vec3(x - width, y, 0.),
            origin + vec3(x, y, depth),
            origin + vec3(x + width, y, 0.),
            origin + vec3(x, y, -depth),
        ]
    };
    let mut last = row(sections[0]);
    s.quad(last, -1., back);
    for &shape in &sections[1..] {
        let next = row(shape);
        for (i, color) in [back, front, front, back].into_iter().enumerate() {
            let j = (i + 1) % 4;
            s.quad([last[i], last[j], next[j], next[i]], 1., color);
        }
        last = next;
    }
    s.quad(last, 1., front);
}

// Closed annulus in a caller-selected plane. Negative space between spokes
// survives at combat distance and leaves the scenery visible behind it.
fn hoop(s: &mut Stonework, p: Vec3, u: Vec3, v: Vec3, radius: f32, width: f32, color: u32) {
    let normal = u.cross(v) * width * 0.47;
    let dir = |i: usize| {
        let (sin, cos) = (i as f32 * TAU / 12.).sin_cos();
        u * cos + v * sin
    };
    for i in 0..12 {
        let outline = |d: Vec3| {
            [
                p + d * radius + normal,
                p + d * (radius - width) + normal,
                p + d * (radius - width) - normal,
                p + d * radius - normal,
            ]
        };
        let a = outline(dir(i));
        let b = outline(dir((i + 1) % 12));
        for j in 0..4 {
            let k = (j + 1) % 4;
            s.quad(
                [a[j], b[j], b[k], a[k]],
                1.,
                if j == 1 { DARK_BRASS } else { color },
            );
        }
    }
}

#[cfg(test)]
fn check(kinds: &[Kind]) {
    let mut bodies = Vec::new();
    for &k in kinds {
        let mut m = Demon::new(0., 0., 100, 0);
        m.kind = k;
        let mut movement = false;
        for part in [
            Part::Body,
            Part::Arm(-1.),
            Part::Arm(1.),
            Part::Boot(-1.),
            Part::Boot(1.),
        ] {
            let mesh = make(k, part);
            let vertices = |attr| mesh.attribute(attr).unwrap().as_float3().unwrap();
            let points = vertices(Mesh::ATTRIBUTE_POSITION);
            assert!(!points.is_empty());
            assert!(points.iter().all(|&p| Vec3::from_array(p).is_finite()));
            assert!(
                vertices(Mesh::ATTRIBUTE_NORMAL)
                    .iter()
                    .all(|&p| Vec3::from_array(p).is_normalized()),
                "{k:?} degenerate face"
            );
            if matches!(part, Part::Body) {
                assert!(
                    bodies
                        .iter()
                        .all(|v: &Vec<[f32; 3]>| v.as_slice() != points)
                );
                bodies.push(points.to_vec());
            }
            let raised = pose(&m, part, 0., 0., 1., 0., 0.);
            let impact = pose(&m, part, 0., 0., 0., 1., 0.);
            movement |= raised != impact;
        }
        assert!(movement, "{k:?} has no attack pose");
    }
}
