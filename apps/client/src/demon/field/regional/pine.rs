//! The kiln crews carry split firewood, blackened steel and brass bindings.
use super::*;

pub(super) fn boar(s: &mut Stonework, part: Part) {
    const FUR: u32 = 0x7c4532;
    const MANE: u32 = 0x402833;
    if !matches!(part, Part::Body) {
        return paw(s, part, FUR, 0xb48051, true);
    }
    let haunch = vec3(-0.51, 0.025, 0.);
    let shoulder = vec3(0.32, 0.114, 0.);
    let brow = vec3(0.61, 0.146, 0.);
    let nose = vec3(1., 0., 0.);
    shaft(s, haunch, shoulder, 0.342, 0.437, FUR);
    shaft(s, shoulder, brow, 0.42, 0.324, MANE);
    shaft(s, brow, nose, 0.304, 0.146, FUR);
    shaft(
        s,
        nose - Vec3::X * 0.04,
        nose + Vec3::X * 0.08,
        0.145,
        0.157,
        0xac634a,
    );
    // A high, continuous mane and short curled tail distinguish the stocky
    // boar from a horned wolf even when seen from directly behind.
    shaft(
        s,
        haunch + Vec3::Y * 0.25,
        shoulder + Vec3::Y * 0.37,
        0.103,
        0.222,
        MANE,
    );
    shaft(
        s,
        shoulder + Vec3::Y * 0.41,
        vec3(-0.09, 0.766, 0.),
        0.19,
        0.018,
        0xbb693a,
    );
    let tail = vec3(-0.715, 0.26, 0.);
    shaft(s, haunch, tail, 0.065, 0.04, MANE);
    shaft(s, tail, tail + vec3(0.108, 0.049, 0.), 0.056, 0.025, MANE);
    for side in [-1., 1.] {
        let ear = brow + vec3(-0.16, 0.17, side * 0.17);
        shaft(
            s,
            ear,
            ear + vec3(-0.084, 0.12, side * 0.255),
            0.153,
            0.023,
            FUR,
        );
        shaft(
            s,
            nose + vec3(0.072, 0.01, side * 0.054),
            nose + vec3(0.095, 0.012, side * 0.054),
            0.039,
            0.033,
            MANE,
        );
        let eye = brow + vec3(0.126, 0.094, 0.212 * side);
        s.block(eye, vec3(0.116, 0.053, 0.069), GOLD);
        let base = nose + vec3(-0.24, -0.087, side * 0.162);
        let curve = nose + vec3(-0.022, 0.008, side * 0.414);
        let point = curve + vec3(0.12, 0.309, side * 0.086);
        shaft(s, base, curve, 0.123, 0.083, 0xe7b370);
        shaft(s, curve, point, 0.091, 0.008, 0xffefc1);
    }
}

pub(super) fn dress(s: &mut Stonework, kind: Kind) {
    band(s, 0.988, 0.184, 0.305, 0.228, IRON);
    band(s, 0.977, 0.069, 0.339, 0.326, 0xc65d30);
    if kind == Charcoal {
        band(s, 1.13, 0.163, 0.111, 0.079, INK);
        shaft(
            s,
            vec3(-0.10, 1., 0.),
            vec3(-0.53, 1.145, -0.17),
            0.104,
            0.034,
            0xcf622e,
        );
        // A single rolled bedmat slung diagonally under the shoulder.
        let a = vec3(-0.353, 0.172, -0.327);
        let b = vec3(-0.353, 0.701, 0.328);
        shaft(s, a, b, 0.162, 0.15, 0xc79154);
        for t in [0.156, 0.736] {
            shaft(s, a.lerp(b, t), a.lerp(b, t + 0.087), 0.17, 0.164, WOOD);
        }
        return;
    }
    band(s, 1.139, 0.113, 0.248, 0.098, 0x804134);
    for side in [-1., 1.] {
        let base = vec3(0.038, 1.102, side * 0.21);
        shaft(
            s,
            base,
            base + vec3(-0.104, 0.27, side * 0.13),
            0.073,
            0.019,
            GOLD,
        );
    }
    // Loaded back basket with flared hoops and uneven, split charcoal logs.
    let pack = vec3(-0.59, 0.015, 0.);
    s.taper(pack, pack + Vec3::Y * 0.816, 0.246, 0.402, 8, WOOD);
    for h in [0.07, 0.454, 0.764] {
        let r = 0.263 + h * 0.193;
        s.taper(
            pack + Vec3::Y * h,
            pack + Vec3::Y * (h + 0.062),
            r,
            r + 0.011,
            8,
            0xd99649,
        );
    }
    for (z, h) in [(-0.216, 1.042), (0., 1.27), (0.213, 1.15)] {
        let top = pack + vec3(-0.163, h, z * 1.42);
        shaft(
            s,
            pack + vec3(-0.035, 0.692, z),
            top,
            0.132,
            0.117,
            0x282132,
        );
        shaft(s, top, top + Vec3::Y * 0.044, 0.108, 0.083, 0xb34f31);
    }
}

pub(super) fn sabre(s: &mut Stonework) {
    let hilt = GRIP + vec3(0.071, 0.193, 0.);
    let belly = GRIP + vec3(0.325, 0.674, 0.);
    let tip = GRIP + vec3(0.296, 1.019, 0.);
    shaft(s, GRIP - vec3(0.054, 0.16, 0.), hilt, 0.048, 0.052, WOOD);
    shaft(
        s,
        hilt - Vec3::X * 0.169,
        hilt + Vec3::X * 0.156,
        0.039,
        0.042,
        GOLD,
    );
    shaft(s, hilt, belly, 0.055, 0.107, 0x788592);
    shaft(s, belly, tip, 0.11, 0.006, EDGE);
    shaft(
        s,
        hilt + Vec3::X * 0.056,
        belly + Vec3::X * 0.103,
        0.023,
        0.035,
        EDGE,
    );
}

pub(super) fn axe(s: &mut Stonework) {
    let butt = GRIP - vec3(0.137, 0.433, 0.);
    let head = GRIP + vec3(0.341, 1.066, 0.);
    shaft(s, butt, head, 0.071, 0.064, WOOD);
    shaft(s, butt, butt + vec3(0.026, 0.083, 0.), 0.091, 0.089, GOLD);
    // Broad crescent axe head. The sharpened edge follows the leading side.
    let cheek = head - Vec3::Y * 0.16;
    shaft(
        s,
        cheek - Vec3::X * 0.224,
        cheek + Vec3::X * 0.316,
        0.096,
        0.24,
        IRON,
    );
    shaft(
        s,
        cheek + Vec3::X * 0.29,
        cheek + Vec3::X * 0.41,
        0.242,
        0.274,
        0x8493a1,
    );
    for sign in [-1., 1.] {
        let edge = cheek + vec3(0.32, 0.326 * sign, 0.);
        shaft(s, cheek + Vec3::X * 0.442, edge, 0.077, 0.016, EDGE);
    }
    shaft(s, cheek - Vec3::Y * 0.165, head, 0.103, 0.096, GOLD);
}
