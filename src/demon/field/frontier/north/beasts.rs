//! Winter silhouettes in +X. The wolf has a white fork above its head,
//! the otter a silver dorsal stripe and long paddle, the burrower a stack
//! of overlapping ore plates, the ibex two swept sabres above the beard.
use super::*;

const RIME: u32 = 0xd3eef9;
const SLATE: u32 = 0x3c5674;
const FUR: u32 = 0x713b32;
const COPPER: u32 = 0xb76737;
const ORE: u32 = 0x346973;
const HORN: u32 = 0x342841;
const EYE: u32 = 0xffb12f;

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part) {
    if !matches!(part, Part::Body) {
        leg(s, k, matches!(part, Part::Arm(_)));
        return;
    }
    match k {
        FrostWolf => wolf(s),
        Otter => otter(s),
        MineBeast => burrower(s),
        Ibex => ibex(s),
        _ => unreachable!(),
    }
}

fn wolf(s: &mut Stonework) {
    let hip = vec3(-0.46, 0.01, 0.);
    let chest = vec3(0.33, 0.11, 0.);
    let skull = vec3(0.58, 0.28, 0.);
    let nose = vec3(1., 0.19, 0.);
    shaft(s, hip, chest, 0.222, 0.331, SLATE);
    shaft(s, chest - Vec3::Y * 0.13, skull, 0.292, 0.263, RIME);
    shaft(
        s,
        skull - Vec3::X * 0.19,
        skull + Vec3::X * 0.176,
        0.317,
        0.222,
        INDIGO,
    );
    shaft(s, skull, nose, 0.212, 0.113, SLATE);
    shaft(s, nose, nose + Vec3::X * 0.073, 0.116, 0.078, INK);
    for side in BOTH {
        let ear = skull + vec3(-0.073, 0.171, side * 0.148);
        let tip = ear + vec3(-0.193, 0.359, side * 0.146);
        shaft(s, ear, tip, 0.142, 0.014, RIME);
        shaft(
            s,
            ear + Vec3::X * 0.072,
            tip.lerp(ear, 0.29) + Vec3::X * 0.047,
            0.086,
            0.015,
            SLATE,
        );
        let eye = skull + vec3(0.139, 0.052, side * 0.188);
        shaft(
            s,
            eye,
            eye + vec3(0.101, -0.043, -side * 0.051),
            0.049,
            0.035,
            EYE,
        );
        let fang = vec3(0.909, 0.156, side * 0.096);
        shaft(
            s,
            fang,
            fang + vec3(-0.018, -0.159, 0.),
            0.046,
            0.012,
            IVORY,
        );
        shaft(
            s,
            chest + vec3(0., 0.056, side * 0.182),
            vec3(-0.139, 0.293, side * 0.37),
            0.154,
            0.018,
            STEEL_BLUE,
        );
    }
    let plume = hip + vec3(-0.347, 0.188, 0.082);
    shaft(s, hip, plume, 0.128, 0.189, INDIGO);
    shaft(
        s,
        plume,
        plume + vec3(-0.341, 0.334, 0.063),
        0.193,
        0.019,
        RIME,
    );
}

fn otter(s: &mut Stonework) {
    let hip = vec3(-0.497, 0.013, 0.);
    let chest = vec3(0.363, 0.043, 0.);
    let skull = vec3(0.651, 0.143, 0.);
    let nose = skull + vec3(0.308, -0.016, 0.);
    shaft(s, hip, chest, 0.223, 0.258, FUR);
    shaft(s, chest, skull, 0.242, 0.216, COPPER);
    shaft(
        s,
        hip + Vec3::Y * 0.154,
        chest + Vec3::Y * 0.151,
        0.116,
        0.176,
        RIME,
    );
    shaft(
        s,
        skull - Vec3::X * 0.162,
        skull + Vec3::X * 0.106,
        0.21,
        0.272,
        FUR,
    );
    shaft(s, skull + Vec3::X * 0.092, nose, 0.268, 0.093, COPPER);
    for side in BOTH {
        let ear = skull + vec3(-0.053, 0.139, side * 0.149);
        shaft(
            s,
            ear,
            ear + vec3(-0.009, 0.077, side * 0.09),
            0.105,
            0.074,
            FUR,
        );
        let eye = skull + vec3(0.156, 0.076, side * 0.165);
        shaft(
            s,
            eye,
            eye + vec3(0.031, 0.012, side * 0.037),
            0.068,
            0.036,
            INK,
        );
        shaft(
            s,
            eye + vec3(0.03, 0.027, side * 0.036),
            eye + vec3(0.052, 0.04, side * 0.052),
            0.025,
            0.019,
            IVORY,
        );
        let cheek = nose + vec3(-0.115, -0.042, side * 0.081);
        shaft(s, cheek, cheek + Vec3::X * 0.149, 0.117, 0.081, IVORY);
        for n in [-1., 1.] {
            let a = cheek + vec3(0.087, 0.033 * n, side * 0.068);
            shaft(
                s,
                a,
                a + vec3(-0.122, 0.072 * n, side * 0.244),
                0.021,
                0.007,
                SAND,
            );
        }
    }
    shaft(s, nose, nose + Vec3::X * 0.063, 0.084, 0.057, INK);
    let bend = hip + vec3(-0.38, -0.098, -0.14);
    shaft(s, hip, bend, 0.174, 0.124, FUR);
    let paddle = bend + vec3(-0.289, -0.02, 0.114);
    shaft(s, bend, paddle, 0.123, 0.146, DARK_BRASS);
    shaft(
        s,
        paddle,
        paddle + vec3(-0.173, 0.14, 0.198),
        0.143,
        0.023,
        FUR,
    );
}

fn burrower(s: &mut Stonework) {
    let hip = vec3(-0.508, 0., 0.);
    let head = vec3(0.553, 0.046, 0.);
    shaft(s, hip, head, 0.28, 0.316, INK);
    for i in 0..3 {
        let p = hip + vec3(0.322 * i as f32, 0.13, 0.);
        let r = 0.334 + i as f32 * 0.045;
        let rim = p + vec3(-0.153, 0.083, 0.);
        shaft(s, rim, p + vec3(0.251, -0.044, 0.), r, r * 0.8, ORE);
        shaft(
            s,
            rim - Vec3::X * 0.014,
            rim + Vec3::X * 0.059,
            r * 1.01,
            r * 0.997,
            BRASS,
        );
        shaft(
            s,
            p + Vec3::Y * r * 0.64,
            rim + vec3(-0.119, r + 0.124, 0.),
            0.146,
            0.015,
            PORCELAIN,
        );
    }
    shaft(
        s,
        head - Vec3::X * 0.182,
        head + Vec3::X * 0.348,
        0.369,
        0.198,
        STEEL_BLUE,
    );
    shaft(
        s,
        head + Vec3::X * 0.33,
        head + Vec3::X * 0.436,
        0.206,
        0.161,
        INK,
    );
    let horn = head + vec3(0.276, 0.109, 0.);
    shaft(s, horn, horn + vec3(0.36, 0.241, 0.), 0.146, 0.013, SAND);
    for side in BOTH {
        let eye = head + vec3(0.125, 0.094, side * 0.247);
        shaft(
            s,
            eye,
            eye + vec3(0.128, -0.04, -side * 0.056),
            0.068,
            0.048,
            EYE,
        );
        let jaw = head + vec3(0.072, -0.064, side * 0.228);
        shaft(
            s,
            jaw,
            jaw + vec3(0.349, -0.037, side * 0.161),
            0.129,
            0.024,
            BRASS,
        );
    }
    shaft(s, hip, hip + vec3(-0.508, -0.114, 0.), 0.175, 0.041, ORE);
}

fn ibex(s: &mut Stonework) {
    let hip = vec3(-0.419, 0., 0.);
    let chest = vec3(0.324, 0.109, 0.);
    let skull = vec3(0.584, 0.489, 0.);
    let nose = skull + vec3(0.314, -0.244, 0.);
    shaft(s, hip, chest, 0.222, 0.338, FUR);
    shaft(s, chest - Vec3::Y * 0.103, skull, 0.272, 0.188, IVORY);
    shaft(s, skull, nose, 0.255, 0.115, COPPER);
    shaft(s, nose, nose + Vec3::X * 0.074, 0.115, 0.089, HORN);
    shaft(
        s,
        nose - Vec3::X * 0.149,
        nose + vec3(-0.24, -0.252, 0.),
        0.107,
        0.021,
        IVORY,
    );
    shaft(s, hip, hip + vec3(-0.202, 0.276, 0.), 0.113, 0.034, IVORY);
    for side in BOTH {
        let eye = skull + vec3(0.101, -0.067, side * 0.194);
        shaft(s, eye, eye + Vec3::X * 0.069, 0.049, 0.031, INK);
        shaft(
            s,
            skull,
            skull + vec3(-0.172, 0.015, side * 0.437),
            0.124,
            0.018,
            SAND,
        );
        let root = skull + vec3(-0.044, 0.031, side * 0.162);
        let elbow = root + vec3(0.03, 0.253, side * 0.196);
        let crest = elbow + vec3(-0.351, 0.118, side * 0.138);
        shaft(s, root, elbow, 0.156, 0.123, HORN);
        shaft(s, elbow, crest, 0.128, 0.077, HORN);
        shaft(s, elbow, elbow.lerp(crest, 0.23), 0.132, 0.123, BRASS);
        shaft(
            s,
            crest,
            crest + vec3(-0.362, -0.166, side * 0.081),
            0.079,
            0.014,
            SAND,
        );
    }
}

fn stance(k: Kind) -> (f32, f32) {
    match k {
        FrostWolf => (0.568, 0.178),
        Otter => (0.345, 0.171),
        MineBeast => (0.481, 0.252),
        Ibex => (0.631, 0.16),
        _ => unreachable!(),
    }
}

fn leg(s: &mut Stonework, k: Kind, front: bool) {
    let (height, _) = stance(k);
    let (upper, lower, r) = match k {
        FrostWolf => (SLATE, INDIGO, 0.129),
        Otter => (FUR, DARK_BRASS, 0.112),
        MineBeast => (ORE, INK, 0.173),
        Ibex => (COPPER, HORN, 0.118),
        _ => unreachable!(),
    };
    let knee = vec3(if front { -0.062 } else { 0.096 }, -height * 0.423, 0.);
    let foot = vec3(if front { 0.035 } else { -0.055 }, r * 0.52 - height, 0.);
    shaft(s, Vec3::Y * 0.026, knee, r, r * 0.719, upper);
    shaft(s, knee, foot, r * 0.758, r * 0.484, lower);
    shaft(
        s,
        foot - Vec3::X * 0.032,
        foot + Vec3::X * 0.142,
        r * 0.574,
        r * 0.478,
        lower,
    );
    if k == MineBeast && front {
        for d in BOTH {
            let claw = foot + Vec3::Z * (0.063 * d);
            shaft(
                s,
                claw,
                claw + vec3(0.285, -0.032, 0.023 * d),
                0.072,
                0.014,
                IVORY,
            );
        }
    }
}

// Pose the shoulders and haunches with the spine. Torso lean and travel
// come from the simulated wind-up and hit clock, independent of rendering.
pub(super) fn pose(m: &Demon, part: Part, f: Motion) -> Option<Transform> {
    let (h, w) = stance(m.kind);
    let (wind, impact, reach, spring) = match m.kind {
        FrostWolf => (0.207, -0.232, 0.218, 0.163),
        Otter => (-0.125, 0.132, 0.291, 0.112),
        MineBeast => (-0.224, 0.102, 0.143, 0.088),
        Ibex => (-0.343, -0.432, 0.234, 0.117),
        _ => return None,
    };
    let spine = pivot(
        vec3(
            -0.092 * f.lift + reach * f.hit,
            h + f.bob + spring * f.hit,
            0.,
        ),
        0.171 * f.flash + wind * f.lift + impact * f.hit,
        if m.kind == Otter { 0.179 * f.step } else { 0. },
    );
    let (side, sign) = match part {
        Part::Body => return Some(spine),
        Part::Arm(side) => (side, 1.),
        Part::Boot(side) => (side, -1.),
    };
    let at = spine.transform_point(vec3(0.36 * sign, 0., w * side));
    let angle = sign * (side * 0.539 * f.step + 0.231 * f.lift + 0.473 * f.hit);
    let mut limb = pivot(at, angle, 0.);
    // Compress the load-bearing leg only while the shoulder is low.
    limb.scale.y = (at.y / (h * angle.cos())).clamp(0.73, 1.);
    Some(limb)
}
