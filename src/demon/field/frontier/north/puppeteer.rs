//! A ceremonial bronze flag in the right hand, folded wooden left arm,
//! paired signal bells and a toothed wooden wheel. The wheel uses the
//! free left-arm pivot, so there are still five animated parts per actor.
use super::*;
use crate::enemy::boss::Pattern;

const ROBE: u32 = 0x342645;
const ENAMEL: u32 = 0x147777;
const AXLE: Vec3 = vec3(-0.541, 0.687, 0.);

pub(super) fn draw(s: &mut Stonework, part: Part) {
    match part {
        Part::Body => torso(s, 1),
        Part::Arm(d) if d < 0. => wheel(s),
        Part::Arm(_) => {
            human(s, part, ROBE, COPPER, true);
            weapons::pennant(s, true);
        }
        Part::Boot(d) => {
            human(s, part, ROBE, ENAMEL, true);
            s.block(
                vec3(0.124, -0.246, d * 0.02),
                vec3(0.056, 0.269, 0.184),
                COPPER,
            );
            s.block(vec3(0.195, -0.413, 0.), vec3(0.075, 0.111, 0.214), GOLD);
        }
    }
}

pub(super) fn torso(s: &mut Stonework, stage: u8) {
    human(s, Part::Body, ROBE, ENAMEL, true);
    // Helmet with a horizontal magistrate's tablet and a porcelain beak.
    band(s, 1.014, 0.278, 0.305, 0.199, DARK_BRASS);
    s.block(vec3(0., 1.281, 0.), vec3(0.47, 0.088, 0.851), COPPER);
    s.block(vec3(0.01, 1.342, 0.), vec3(0.492, 0.039, 0.875), GOLD);
    let nose = vec3(0.275, 0.939, 0.);
    shaft(s, nose, nose + vec3(0.179, -0.195, 0.), 0.094, 0.019, IVORY);
    let chest = vec3(0.288, 0.416, 0.);
    shaft(s, chest, chest + Vec3::X * 0.108, 0.192, 0.165, COPPER);
    shaft(
        s,
        chest + Vec3::X * 0.104,
        chest + Vec3::X * 0.157,
        0.127,
        0.045,
        JADE,
    );
    let elbow = vec3(0.174, 0.18, -0.504);
    shaft(s, vec3(0., 0.546, -0.452), elbow, 0.178, 0.129, CEDAR);
    shaft(s, elbow, vec3(0.375, 0.308, -0.214), 0.146, 0.093, COPPER);
    shaft(
        s,
        vec3(0.329, 0.267, -0.27),
        vec3(0.396, 0.349, -0.163),
        0.107,
        0.102,
        INK,
    );
    shaft(s, AXLE, vec3(-0.193, 0.741, 0.), 0.146, 0.201, DARK_BRASS);
    for d in BOTH {
        let brow = vec3(0.269, 0.984, d * 0.057);
        shaft(
            s,
            brow,
            brow + vec3(-0.153, 0.052, d * 0.245),
            0.032,
            0.056,
            GOLD,
        );
        let hem = vec3(-0.392, -0.164, d * 0.272);
        shaft(s, vec3(-0.239, 0.197, d * 0.14), hem, 0.086, 0.157, ENAMEL);
        shaft(
            s,
            hem,
            hem + vec3(-0.036, -0.096, d * 0.041),
            0.166,
            0.127,
            GOLD,
        );
        let socket = vec3(-0.057, 0.679, d * 0.383);
        let spread = match stage {
            1 => vec3(-0.14, 0.18, d * 0.268),
            2 => vec3(-0.134, 0.421, d * 0.654),
            _ => vec3(-0.224, 0.786, d * 0.49),
        };
        let top = socket + spread;
        shaft(s, socket, top, 0.108, 0.063, DARK_BRASS);
        shaft(
            s,
            top - spread * 0.176,
            top + spread * 0.091,
            0.092,
            0.081,
            GOLD,
        );
        weapons::bell(s, top, 0.299, stage >= 2);
        if stage == 3 {
            for i in 0..2 {
                let p = socket + spread * (0.304 + 0.31 * i as f32);
                shaft(
                    s,
                    p,
                    p + vec3(-0.134, 0.191, d * 0.499),
                    0.129,
                    0.017,
                    if i == 0 { COPPER } else { JADE },
                );
            }
        }
    }
}

fn wheel(s: &mut Stonework) {
    hoop(s, Vec3::ZERO, Vec3::Y, Vec3::Z, 0.875, 0.145, CEDAR);
    hoop(s, Vec3::ZERO, Vec3::Y, Vec3::Z, 0.898, 0.041, COPPER);
    shaft(s, -Vec3::X * 0.131, Vec3::X * 0.124, 0.208, 0.161, BRASS);
    for i in 0..8 {
        let (sin, cos) = (i as f32 * TAU / 8.).sin_cos();
        let dir = vec3(0., cos, sin);
        let tangent = Vec3::X.cross(dir);
        let rim = dir * 0.829;
        shaft(
            s,
            Vec3::ZERO,
            rim,
            0.082,
            0.056,
            if i % 2 == 0 { BRASS } else { CEDAR },
        );
        shaft(
            s,
            rim - Vec3::X * 0.093,
            rim + Vec3::X * 0.102,
            0.071,
            0.071,
            IVORY,
        );
        shaft(
            s,
            rim + dir * 0.037,
            rim + dir * 0.202 + tangent * 0.173,
            0.097,
            0.039,
            if i % 2 == 0 { COPPER } else { ENAMEL },
        );
    }
}

pub(super) fn pose(m: &Demon, part: Part, f: Motion) -> Transform {
    use Pattern::*;
    let (lift, hit) = (f.lift, f.hit);
    // These cues follow the committed command even across HP thresholds.
    let (twist, roll, yaw) = match m.sequence.pattern {
        BellLeft => (
            -0.21 * lift + 0.322 * hit,
            0.246 + 0.398 * lift - 0.776 * hit,
            -0.519 * lift,
        ),
        BellRight => (
            0.21 * lift - 0.322 * hit,
            0.246 + 0.398 * lift - 0.776 * hit,
            0.418 * lift,
        ),
        Wheel => (
            -0.616 * lift + 0.669 * hit,
            -0.914 * (lift + hit),
            -0.873 * lift + 0.747 * hit,
        ),
        Outside => (0., 0.175 + 0.491 * lift - 0.566 * hit, -0.976 * lift),
        _ => (0., 0.101 + 0.803 * lift - 1.287 * hit, 0.149 * lift),
    };
    let body = pivot(
        vec3(0., 0.465 + f.bob, 0.),
        0.103 * f.flash + 0.119 * lift - 0.167 * hit,
        twist,
    );
    match part {
        Part::Body => body,
        Part::Arm(d) if d < 0. => {
            let angle = if m.sequence.pattern == Wheel {
                if m.windup > 0 {
                    let progress = 1. - f32::from(m.windup) / f32::from(m.charge());
                    progress.powi(2) * TAU
                } else {
                    (1. - hit) * TAU
                }
            } else {
                0.191 * (lift - hit)
            };
            Transform::from_translation(body.transform_point(AXLE)).with_rotation(
                body.rotation * Quat::from_rotation_z(0.286) * Quat::from_rotation_x(angle),
            )
        }
        Part::Arm(_) => pivot(
            body.transform_point(vec3(0., 0.571, 0.53)),
            roll - 0.141 * f.step,
            yaw,
        ),
        Part::Boot(d) => pivot(
            vec3(0.133 * d, 0.482 + 0.081 * (d * f.step).max(0.), d * 0.209),
            0.391 * d * f.step,
            0.,
        ),
    }
}

#[test]
fn bell_wings_open_then_rise_and_all_commands_are_distinct() {
    let mut prev = Vec::new();
    for stage in 1..=3 {
        let mesh = frame(stage);
        let attr = |key| mesh.attribute(key).unwrap().as_float3().unwrap();
        assert!(
            attr(Mesh::ATTRIBUTE_NORMAL)
                .iter()
                .all(|&v| Vec3::from_array(v).is_normalized())
        );
        let points = attr(Mesh::ATTRIBUTE_POSITION);
        assert_ne!(points, prev.as_slice());
        prev = points.to_vec();
    }
    let mut m = Demon::new(0., 0., 100, 0);
    m.kind = Puppeteer;
    let mut raised = Vec::new();
    let f = Motion {
        bob: 0.,
        step: 0.,
        lift: 1.,
        hit: 0.,
        flash: 0.,
    };
    use Pattern::*;
    for command in [FlagLine, BellLeft, BellRight, Wheel, Outside] {
        m.sequence.pattern = command;
        let arm = pose(&m, Part::Arm(1.), f);
        assert!(!raised.contains(&arm));
        raised.push(arm);
        m.hp = 20;
        assert_eq!(pose(&m, Part::Arm(1.), f), arm);
        m.hp = 100;
    }
}
