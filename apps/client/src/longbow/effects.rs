//! Flight arrow trails and geometry helpers for longbow::flights.
use super::*;

const ICE: u32 = 0x60f8ed;

fn arc(
    s: &mut Stonework,
    center: Vec3,
    a: Vec3,
    b: Vec3,
    range: [f32; 2],
    width: f32,
    colors: [u32; 2],
) {
    let mut prev = None;
    for i in 0..=8 {
        let angle = range[0] + (range[1] - range[0]) * i as f32 / 8.;
        let p = center + a * angle.cos() + b * angle.sin();
        if let Some(q) = prev {
            limb(s, q, p, width, width * 0.85, colors[i % 2]);
        }
        prev = Some(p);
    }
}

fn vane(s: &mut Stonework, base: Vec3, tip: Vec3, side: Vec3, inner: u32, outer: u32) {
    let mid = base.lerp(tip, 0.45);
    s.quad([base, mid + side, tip, mid - side], 1., inner);
    let edge = mid + side * 0.5;
    s.quad([mid, edge, tip, base.lerp(mid, 0.6)], 1., outer);
}

pub(super) fn flight(
    s: &mut Stonework,
    tip: Vec3,
    d: Vec3,
    full: bool,
    gear: Option<&Progress>,
    fine: bool,
) {
    let g = gear.map_or(0, Progress::glow);
    let peak = gear.is_some_and(|p| p.level == 200);
    let color = if full { ICE } else { WHITE };
    shaft(s, tip, d, color);
    let side = d.cross(Vec3::Y).normalize_or(Vec3::Z);
    let up = side.cross(d).normalize_or(Vec3::Y);
    let tail = tip - d * 0.84;
    let light = match g {
        17.. => GOLD,
        13.. => 0xbb91ff,
        _ => WHITE,
    };
    if g >= 12 || peak {
        limb(
            s,
            tail,
            tail - d * (if full { 1.04 } else { 0.54 }),
            0.023,
            0.003,
            light,
        );
    }
    if !fine {
        return;
    }
    for sign in [-1., 1.] {
        let wing = side * sign;
        if g >= 15 {
            let end = tail - d * 0.55 + wing * if g >= 19 { 0.014 } else { 0.117 };
            limb(s, tail + wing * 0.092, end, 0.015, 0.003, light);
        }
        if peak && full {
            vane(
                s,
                tip - d * 0.10,
                tip - d * 0.56 + wing * 0.29,
                up * 0.076,
                GOLD,
                WHITE,
            );
            arc(
                s,
                tip - d * 0.30,
                wing * 0.278,
                up * 0.29,
                [-1.1, 1.1],
                0.031,
                [ICE, WHITE],
            );
        }
    }
}
