//! The ink king wears a broken bell as armour and a pair of swept gilt horns.
//! The crest, bronze fish and pale eye of the pearl survive every phase.
use super::{
    regional::{band, shaft},
    *,
};

const BLACK: u32 = 0x16132e;
const SLATE: u32 = 0x454266;
const JADE: u32 = 0x80f0d4;
const CLOTH: u32 = 0x562958;
const LACQUER: u32 = 0x913455;
const BRONZE: u32 = 0xaf663b;
const IVORY: u32 = 0xffdda3;

pub(super) fn draw(s: &mut Stonework, part: Part) {
    match part {
        Part::Body => {
            mantle(s);
            mask(s);
        }
        Part::Arm(side) => {
            let elbow = vec3(0.132, -0.283, 0.);
            let fist = vec3(0.404, -0.214, 0.);
            shaft(s, Vec3::ZERO, elbow, 0.175, 0.142, CLOTH);
            shaft(s, elbow, fist, 0.169, 0.114, BLACK);
            for t in [0.05, 0.45] {
                shaft(
                    s,
                    elbow.lerp(fist, t),
                    elbow.lerp(fist, t + 0.301),
                    0.18,
                    0.152,
                    SLATE,
                );
            }
            shaft(s, elbow.lerp(fist, 0.75), fist, 0.172, 0.145, BRONZE);
            s.block(fist, vec3(0.197, 0.199, 0.217), BLACK);
            if side > 0. {
                blade(s, fist);
            } else {
                pearl(s, fist);
            }
        }
        Part::Boot(side) => {
            band(s, -0.249, 0.34, 0.127, 0.161, CLOTH);
            band(s, -0.407, 0.223, 0.131, 0.163, BLACK);
            band(s, -0.233, 0.064, 0.16, 0.177, BRONZE);
            s.block(vec3(0.056, -0.39, 0.), vec3(0.412, 0.172, 0.262), SLATE);
            let toe = vec3(0.196, -0.384, side * 0.021);
            shaft(
                s,
                toe,
                toe + vec3(0.118, 0.102, side * 0.016),
                0.103,
                0.016,
                IVORY,
            );
        }
    }
}

fn mantle(s: &mut Stonework) {
    // Flared bell mouth, two raised bands and a dark articulated waist.
    band(s, -0.161, 0.326, 0.479, 0.325, LACQUER);
    band(s, -0.18, 0.054, 0.49, 0.479, BRONZE);
    band(s, 0.083, 0.146, 0.38, 0.369, BLACK);
    band(s, 0.113, 0.038, 0.393, 0.39, GOLD);
    band(s, 0.223, 0.456, 0.347, 0.502, SLATE);
    band(s, 0.217, 0.072, 0.396, 0.389, BRONZE);
    band(s, 0.628, 0.145, 0.513, 0.347, CLOTH);
    band(s, 0.731, 0.062, 0.434, 0.402, LACQUER);

    // The bronze fish clasp points into the same direction as the mask.
    let clasp = vec3(0.466, 0.479, 0.);
    shaft(
        s,
        clasp - Vec3::X * 0.079,
        clasp + Vec3::X * 0.013,
        0.197,
        0.167,
        BLACK,
    );
    shaft(
        s,
        clasp + Vec3::X * 0.01,
        clasp + Vec3::X * 0.053,
        0.149,
        0.122,
        BRONZE,
    );
    let fish = clasp + Vec3::X * 0.066;
    shaft(
        s,
        fish - Vec3::Z * 0.091,
        fish + Vec3::Z * 0.09,
        0.017,
        0.065,
        IVORY,
    );
    for sign in [-1., 1.] {
        let tail = fish - Vec3::Z * 0.08;
        shaft(
            s,
            tail,
            tail + vec3(0., sign * 0.056, -0.051),
            0.013,
            0.021,
            GOLD,
        );
        let shoulder = vec3(0., 0.608, sign * 0.452);
        for (i, tint) in [BLACK, BRONZE, SLATE].into_iter().enumerate() {
            let base = shoulder + vec3(-0.045, 0.071, sign * 0.044) * i as f32;
            shaft(
                s,
                base,
                base + vec3(-0.048, 0.099, sign * 0.065),
                0.278,
                0.248,
                tint,
            );
        }
        // Split swallow-tail cloak. The player can still see ground beneath it.
        let clasp = vec3(-0.397, 0.685, sign * 0.192);
        let fold = vec3(-0.628, 0.419, sign * 0.344);
        let hem = vec3(-0.869, -0.066, sign * 0.577);
        shaft(s, clasp, fold, 0.239, 0.215, CLOTH);
        shaft(s, fold, hem, 0.226, 0.038, LACQUER);
        let edge = fold + Vec3::Z * (0.18 * sign);
        shaft(s, edge, hem, 0.047, 0.028, BRONZE);
    }
}

fn mask(s: &mut Stonework) {
    band(s, 0.776, 0.37, 0.249, 0.352, BLACK);
    band(s, 1.139, 0.182, 0.348, 0.229, SLATE);
    band(s, 1.167, 0.064, 0.381, 0.377, BRONZE);
    band(s, 1.305, 0.088, 0.221, 0.169, GOLD);
    shaft(
        s,
        vec3(0., 1.374, 0.),
        vec3(-0.201, 1.612, 0.),
        0.15,
        0.054,
        LACQUER,
    );
    for d in [-1., 1.] {
        let eye = vec3(0.324, 1.063, d * 0.061);
        shaft(
            s,
            eye,
            eye + vec3(-0.025, 0.043, d * 0.141),
            0.032,
            0.045,
            JADE,
        );
        let cheek = vec3(0.269, 0.98, d * 0.124);
        shaft(
            s,
            cheek,
            cheek + vec3(0.055, -0.149, d * 0.026),
            0.079,
            0.012,
            IVORY,
        );
        let brow = vec3(0.333, 1.123, d * 0.04);
        shaft(
            s,
            brow,
            brow + vec3(-0.074, 0.128, d * 0.246),
            0.067,
            0.027,
            BRONZE,
        );
        let root = vec3(-0.065, 1.211, d * 0.222);
        let bend = vec3(-0.338, 1.459, d * 0.56);
        let crown = vec3(-0.21, 1.734, d * 0.726);
        shaft(s, root, bend, 0.177, 0.132, BLACK);
        shaft(s, bend, crown, 0.151, 0.083, BRONZE);
        shaft(s, crown, vec3(0.096, 1.876, d * 0.68), 0.087, 0.007, IVORY);
        shaft(
            s,
            root.lerp(bend, 0.32),
            root.lerp(bend, 0.51),
            0.176,
            0.169,
            GOLD,
        );
    }
    s.block(vec3(0.336, 1.019, 0.), vec3(0.088, 0.173, 0.077), BRONZE);
}

fn pearl(s: &mut Stonework, fist: Vec3) {
    let core = vec3(0.46, 0.093, 0.);
    shaft(s, fist, core, 0.124, 0.072, BRONZE);
    s.taper(core - Vec3::Y * 0.208, core, 0.047, 0.204, 8, 0x226777);
    s.taper(core, core + Vec3::Y * 0.206, 0.205, 0.058, 8, JADE);
    for side in [-1., 1.] {
        let prong = core + vec3(0., -0.062, side * 0.222);
        shaft(s, fist, prong, 0.077, 0.041, GOLD);
        shaft(
            s,
            prong,
            prong + vec3(-0.027, 0.141, -side * 0.021),
            0.045,
            0.01,
            IVORY,
        );
    }
}

fn blade(s: &mut Stonework, fist: Vec3) {
    let pommel = fist - Vec3::Y * 0.359;
    let guard = fist + Vec3::Y * 0.254;
    shaft(s, pommel, guard, 0.056, 0.052, BLACK);
    shaft(s, pommel, pommel + Vec3::Y * 0.073, 0.086, 0.096, BRONZE);
    for side in [-1., 1.] {
        let tip = guard + vec3(0.228 * side, 0.087, 0.);
        shaft(s, guard, tip, 0.089, 0.029, GOLD);
    }
    // A thick dark spine and two sharpened bevels follow the curve. The
    // widest section sits just short of the tip, like a heavy river cleaver.
    let rows = [
        (0.041, 0.324, 0.424, 0.534),
        (0.422, 0.331, 0.477, 0.61),
        (0.861, 0.341, 0.566, 0.763),
        (1.042, 0.416, 0.599, 0.706),
        (1.18, 0.529, 0.55, 0.566),
    ]
    .map(|(h, a, b, c)| {
        [
            vec3(a, h, 0.),
            vec3(b, h, 0.077),
            vec3(c, h, 0.),
            vec3(b, h, -0.077),
        ]
    });
    for pair in rows.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        for (i, col) in [SLATE, JADE, JADE, SLATE].into_iter().enumerate() {
            let j = (i + 1) % 4;
            s.quad([a[i], a[j], b[j], b[i]], 1., col);
        }
    }
    s.quad(rows[0], -1., BRONZE);
    s.quad(rows[4], 1., IVORY);
    for side in [-1., 1.] {
        let rivet = vec3(0.457, 0.22, side * 0.067);
        shaft(
            s,
            rivet,
            rivet + Vec3::Z * (side * 0.028),
            0.053,
            0.042,
            GOLD,
        );
    }
}

#[test]
fn king_keeps_horns_cleaver_and_pearl_on_their_animated_parts() {
    for part in [
        Part::Body,
        Part::Boot(-1.),
        Part::Boot(1.),
        Part::Arm(-1.),
        Part::Arm(1.),
    ] {
        let mesh = make(Boss, part);
        let vertices = |attribute| mesh.attribute(attribute).unwrap().as_float3().unwrap();
        let points = vertices(Mesh::ATTRIBUTE_POSITION);
        let near = |at: Vec3, radius: f32| {
            points
                .iter()
                .any(|&p| Vec3::from_array(p).distance(at) < radius)
        };
        assert!(!points.is_empty());
        assert!(points.iter().all(|&p| Vec3::from_array(p).is_finite()));
        assert!(
            vertices(Mesh::ATTRIBUTE_NORMAL)
                .iter()
                .all(|&n| Vec3::from_array(n).is_normalized())
        );
        match part {
            Part::Body => {
                for side in [-1., 1.] {
                    assert!(near(vec3(0.096, 1.876, side * 0.68), 0.01));
                }
            }
            Part::Arm(side) => {
                assert_eq!(near(vec3(0.55, 1.18, 0.), 0.021), side > 0.);
                assert_eq!(near(vec3(0.46, 0.299, 0.), 0.06), side < 0.);
            }
            Part::Boot(_) => assert!(near(vec3(0.312, -0.282, 0.), 0.06)),
        }
    }
}
