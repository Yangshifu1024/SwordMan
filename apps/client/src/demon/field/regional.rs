//! Regional fighters use the same five rigid attachment points as the guards.
//! Local +X faces the player. Equipment is built in its owner's moving part.
use super::*;

mod gorge;
mod pine;
mod reed;

const BONE: u32 = 0xffdfa4;
const IRON: u32 = 0x343044;
const EDGE: u32 = 0xd7e6df;
const WOOD: u32 = 0x713f2d;
const GRIP: Vec3 = vec3(0.4, -0.21, 0.);

pub(super) fn draw(s: &mut Stonework, kind: Kind, part: Part) -> bool {
    match kind {
        Tusk => pine::boar(s, part),
        InkHound => gorge::hound(s, part),
        InkSpirit => gorge::spirit(s, part),
        Charcoal | AxeChief | Hook | ReedBow | Claw | Stele | Warden => fighter(s, kind, part),
        _ => return false,
    }
    true
}

// Six-sided section perpendicular to the limb or weapon, including horizontal
// shafts. Split each cap into two quads to avoid duplicated tip vertices.
pub(super) fn shaft(s: &mut Stonework, from: Vec3, to: Vec3, base: f32, tip: f32, tint: u32) {
    let axis = (to - from).normalize();
    let a = axis.any_orthonormal_vector();
    let b = axis.cross(a);
    let rim = std::array::from_fn::<_, 6, _>(|i| {
        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        a * cos + b * sin
    });
    let start = rim.map(|v| from + v * base);
    let end = rim.map(|v| to + v * tip);
    for i in 0..6 {
        let j = (i + 1) % 6;
        s.quad([start[i], start[j], end[j], end[i]], 1., tint);
    }
    for [a, b, c, d] in [[0, 1, 2, 3], [3, 4, 5, 0]] {
        s.quad([start[a], start[b], start[c], start[d]], -1., tint);
        s.quad([end[a], end[b], end[c], end[d]], 1., tint);
    }
}

pub(super) fn band(s: &mut Stonework, y: f32, height: f32, lower: f32, upper: f32, tint: u32) {
    s.taper(Vec3::Y * y, Vec3::Y * (y + height), lower, upper, 8, tint);
}

fn paw(s: &mut Stonework, part: Part, fur: u32, trim: u32, heavy: bool) {
    let front = matches!(part, Part::Arm(_));
    let knee = vec3(if front { -0.06 } else { 0.12 }, -0.23, 0.);
    let ankle = vec3(if front { 0.03 } else { -0.045 }, -0.46, 0.);
    shaft(
        s,
        Vec3::Y * 0.025,
        knee,
        if heavy { 0.18 } else { 0.146 },
        0.1,
        fur,
    );
    shaft(s, knee, ankle, 0.105, 0.065, INK);
    shaft(s, knee, knee.lerp(ankle, 0.32), 0.112, 0.094, trim);
    shaft(
        s,
        ankle - Vec3::X * 0.055,
        ankle + Vec3::X * 0.145,
        0.085,
        0.072,
        IRON,
    );
    for side in [-1., 1.] {
        let toe = ankle + vec3(0.085, -0.01, side * 0.046);
        shaft(s, toe, toe + vec3(0.115, -0.04, 0.), 0.037, 0.012, trim);
    }
}

fn fighter(s: &mut Stonework, kind: Kind, part: Part) {
    let (cloth, trim) = match kind {
        Charcoal => (0x863928, 0xf3a454),
        AxeChief => (0x6c2943, 0xeeb359),
        Hook => (0x236076, 0x99ccb8),
        ReedBow => (0x3c5844, 0xd5b66c),
        Claw => (0x8d2943, 0xff9457),
        Warden => (0x213340, 0xe4b361),
        Stele => (0x393050, 0xa994d5),
        _ => unreachable!(),
    };
    let heavy = matches!(kind, AxeChief | Claw | Stele | Warden);
    match part {
        Part::Body => {
            let width = if heavy { 0.432 } else { 0.34 };
            band(s, -0.17, 0.27, width, 0.27, cloth);
            band(s, -0.18, 0.045, width + 0.01, width - 0.006, trim);
            band(s, 0.09, 0.115, 0.31, 0.307, INK);
            s.block(vec3(0.307, 0.15, 0.), vec3(0.054, 0.091, 0.15), trim);
            band(s, 0.19, 0.435, 0.28, width, cloth);
            band(s, 0.58, 0.145, width + 0.015, 0.225, trim);
            // Crossover lapels leave an unbroken dark edge beneath the chin.
            for side in [-1., 1.] {
                shaft(
                    s,
                    vec3(0.24, 0.61, side * 0.22),
                    vec3(0.30, 0.31, 0.),
                    0.055,
                    0.042,
                    INK,
                );
                if heavy {
                    let pad = vec3(0., 0.52, side * 0.41);
                    shaft(
                        s,
                        pad,
                        pad + vec3(-0.045, 0.21, side * 0.073),
                        0.24,
                        0.19,
                        IRON,
                    );
                    shaft(
                        s,
                        pad,
                        pad + vec3(-0.012, 0.051, side * 0.018),
                        0.253,
                        0.248,
                        trim,
                    );
                }
            }
            band(s, 0.67, 0.407, 0.212, 0.274, INK);
            band(s, 0.755, 0.095, 0.238, 0.256, IRON);
            for side in [-1., 1.] {
                s.block(
                    vec3(0.238, 0.91, 0.088 * side),
                    vec3(0.077, 0.048, 0.095),
                    BONE,
                );
            }
            match kind {
                Charcoal | AxeChief => pine::dress(s, kind),
                Hook | ReedBow | Claw => reed::dress(s, kind),
                Warden => {
                    // Three split jade warding tablets in a fan above the shoulders.
                    for side in [-1., 0., 1.] {
                        let base = vec3(-0.28, 0.33, side * 0.23);
                        let tip = vec3(-0.54, 1.54 - side.abs() * 0.25, side * 0.65);
                        shaft(s, base, tip, 0.17, 0.119, 0x243046);
                        shaft(s, base.lerp(tip, 0.73), tip, 0.162, 0.134, trim);
                        shaft(
                            s,
                            tip,
                            tip + vec3(-0.03, 0.14, side * 0.059),
                            0.135,
                            0.06,
                            0x72d4cc,
                        );
                    }
                    s.block(vec3(0.246, 0.92, 0.), vec3(0.112, 0.242, 0.24), trim);
                    s.block(vec3(0.299, 0.981, 0.), vec3(0.034, 0.041, 0.218), INK);
                }
                _ => gorge::armour(s),
            }
        }
        Part::Boot(_) => {
            band(s, -0.225, 0.35, 0.108, 0.154, cloth);
            band(s, -0.42, 0.207, 0.103, 0.126, INK);
            band(s, -0.262, 0.06, 0.129, 0.134, trim);
            s.block(vec3(0.061, -0.411, 0.), vec3(0.334, 0.131, 0.201), IRON);
        }
        Part::Arm(side) => {
            let elbow = vec3(0.15, -0.275, 0.);
            shaft(s, Vec3::ZERO, elbow, 0.148, 0.108, cloth);
            shaft(s, elbow, GRIP, 0.131, 0.091, IRON);
            shaft(
                s,
                elbow.lerp(GRIP, 0.45),
                elbow.lerp(GRIP, 0.67),
                0.127,
                0.117,
                trim,
            );
            s.block(GRIP, vec3(0.16, 0.18, 0.166), INK);
            match kind {
                Charcoal if side > 0. => pine::sabre(s),
                AxeChief if side > 0. => pine::axe(s),
                Hook if side > 0. => reed::hook(s),
                ReedBow if side > 0. => reed::crossbow(s),
                Claw => reed::pincer(s, side),
                Warden if side > 0. => {
                    shaft(
                        s,
                        GRIP - Vec3::Y * 0.52,
                        GRIP + Vec3::Y * 0.86,
                        0.05,
                        0.064,
                        WOOD,
                    );
                    let top = GRIP + Vec3::Y * 0.79;
                    s.block(top, vec3(0.64, 0.38, 0.33), 0x526477);
                    s.block(top, vec3(0.18, 0.43, 0.385), trim);
                    s.block(top + Vec3::X * 0.32, vec3(0.048, 0.32, 0.285), 0x72d4cc);
                }
                Warden | Stele => gorge::equipment(s, side),
                _ => {}
            }
        }
    }
}

#[test]
fn regional_models_have_five_finite_parts_and_distinct_body_geometry() {
    let mut bodies = Vec::new();
    for kind in [
        Tusk, Charcoal, AxeChief, Hook, ReedBow, Claw, InkHound, Stele, InkSpirit, Warden,
    ] {
        assert_eq!(beast(kind), matches!(kind, Tusk | InkHound));
        for part in [
            Part::Body,
            Part::Arm(1.),
            Part::Arm(-1.),
            Part::Boot(1.),
            Part::Boot(-1.),
        ] {
            let mesh = make(kind, part);
            let positions = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let normals = mesh
                .attribute(Mesh::ATTRIBUTE_NORMAL)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(!positions.is_empty() && positions.len().is_multiple_of(3));
            assert_eq!(positions.len(), normals.len());
            assert!(
                positions.iter().all(|&v| Vec3::from_array(v).is_finite()),
                "{kind:?} vertex"
            );
            assert!(
                normals.iter().all(|&v| Vec3::from_array(v).is_normalized()),
                "{kind:?} degenerate face"
            );
            if matches!(part, Part::Body) {
                assert!(
                    bodies
                        .iter()
                        .all(|previous: &Vec<[f32; 3]>| previous.as_slice() != positions),
                    "duplicate body for {kind:?}"
                );
                bodies.push(positions.to_vec());
            }
        }
    }
}
