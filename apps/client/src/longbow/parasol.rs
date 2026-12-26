//! High-detail lit 3D spinning flying parasol and additive glow overlay for Raincaller.
//! Translucent ink-wash rings, vortex spirals, and curved trails live in feedback/rain.rs.
use super::*;
use std::f32::consts::TAU;

const PAPER_A: u32 = 0xeae8df;
const PAPER_B: u32 = 0xb8dcd2;
const JADE: u32 = 0x157a7e;
const DARK: u32 = 0x1a2234;
const BRASS: u32 = 0xe8a838;
const MINT: u32 = 0x63e3bc;

fn glow_color(p: &Progress) -> u32 {
    [JADE, 0x63e3bc, 0x63caff, 0xc6fff9, 0xb9a1ff, 0xffe298]
        [usize::from(p.glow().div_ceil(4)).min(5)]
}

#[allow(clippy::too_many_arguments)]
pub(super) fn flight(
    body: &mut Stonework,
    glow: &mut Stonework,
    h: &Hero,
    feet: Vec3,
    p: &Progress,
    tassel: bool,
    detail: bool,
) -> bool {
    let Some(f) = h.display_rain().and_then(|r| r.flight) else {
        return false;
    };
    let hand = feet + Vec3::Y * 0.90;
    let center = f.pos;
    // Lift canopy above enemy shoulder height while the shaft points to the hitbox center.
    let grip = center
        + Vec3::Y
            * (0.46
                * ((f.age - 8.).max(0.) / 14.)
                    .min(1.)
                    .min((center - hand).length() / 1.2)
                - 0.20);
    let spin = f.age * 0.34;
    let n = match p.look() {
        0..=10 => 12,
        _ => 16,
    };
    let accent = glow_color(p);
    let tail = grip - Vec3::Y * 0.18;
    let crown = grip + Vec3::Y * 0.84;
    let mid_r = 0.31;
    let rim_r = 0.59; // Exact 1.18 m open diameter per umbrella/design.md §4.3
    let mid_y = crown.y - 0.055;
    let rim_y = crown.y - 0.19;

    // Shaft, mechanical runner, guards, and stepped pagoda finial
    limb(body, tail, crown + Vec3::Y * 0.02, 0.024, 0.017, DARK);
    limb(body, tail, tail + Vec3::Y * 0.065, 0.036, 0.030, BRASS);
    limb(
        body,
        grip - Vec3::Y * 0.06,
        grip + Vec3::Y * 0.06,
        0.028,
        0.028,
        JADE,
    );
    limb(
        body,
        grip + Vec3::Y * 0.52,
        grip + Vec3::Y * 0.58,
        0.038,
        0.028,
        BRASS,
    );
    limb(
        body,
        crown - Vec3::Y * 0.03,
        crown + Vec3::Y * 0.04,
        0.072,
        0.052,
        DARK,
    );
    limb(
        body,
        crown + Vec3::Y * 0.04,
        crown + Vec3::Y * 0.085,
        0.048,
        0.030,
        BRASS,
    );
    limb(
        body,
        crown + Vec3::Y * 0.085,
        crown + Vec3::Y * 0.13,
        0.028,
        0.008,
        accent,
    );

    let ring_pt = |i: i32, r: f32, y: f32| {
        let (s, c) = (TAU * i as f32 / n as f32 + spin).sin_cos();
        vec3(crown.x + c * r, y, crown.z + s * r)
    };

    // Arched dome canopy: inner crown ring -> mid arc -> outer rim border
    for i in 0..n {
        let c0 = ring_pt(i, 0.045, crown.y);
        let c1 = ring_pt(i + 1, 0.045, crown.y);
        let m0 = ring_pt(i, mid_r, mid_y);
        let m1 = ring_pt(i + 1, mid_r, mid_y);
        let r0 = ring_pt(i, rim_r, rim_y);
        let r1 = ring_pt(i + 1, rim_r, rim_y);
        let b0 = m0.lerp(r0, 0.72);
        let b1 = m1.lerp(r1, 0.72);

        let shade = if (i + i32::from(p.look() / 4)) % 2 == 0 {
            PAPER_A
        } else {
            PAPER_B
        };
        body.quad([c0, m0, m1, c1], 1., shade);
        body.quad([m0, b0, b1, m1], 1., shade);
        body.quad([b0, r0, r1, b1], 1., if i % 2 == 0 { JADE } else { DARK });

        // Ink mountain wash motifs across middle band
        if p.look() >= 4 && i % 2 == 0 {
            let peak = m0.lerp(m1, 0.5).lerp(c0, 0.22) + Vec3::Y * 0.012;
            body.quad(
                [
                    b0 + Vec3::Y * 0.008,
                    peak,
                    b1 + Vec3::Y * 0.008,
                    b0.lerp(b1, 0.5) + Vec3::Y * 0.010,
                ],
                1.,
                if p.look() >= 20 { accent } else { JADE },
            );
        }

        // Exposed underside bamboo/brass ribs & rim tips
        limb(
            body,
            crown - Vec3::Y * 0.025,
            r0 - Vec3::Y * 0.010,
            0.010,
            0.011,
            if i % 2 == 0 { BRASS } else { DARK },
        );
        limb(body, r0, r1, 0.010, 0.010, DARK);
        if detail {
            // Subtle inner strut joining runner to rib midpoint
            limb(
                body,
                grip + Vec3::Y * 0.55,
                m0 - Vec3::Y * 0.02,
                0.006,
                0.006,
                BRASS,
            );
        }
    }

    // Flowing jade tassel trailing underneath the flying parasol
    if tassel {
        let sway = Vec2::from_angle(spin * 0.5).extend(0.).xzy() * 0.05;
        let knot = tail - Vec3::Y * 0.16 + sway * 0.5;
        limb(body, tail, knot, 0.012, 0.010, BRASS);
        limb(body, knot, knot - Vec3::Y * 0.12 + sway, 0.042, 0.018, MINT);
    }

    // Additive reinforcement glow overlay (AlphaMode::Add, NotShadowCaster)
    if p.glow() > 0 {
        let bands = usize::from(p.glow().div_ceil(4));
        for i in 0..n {
            let r0 = ring_pt(i, rim_r + 0.012, rim_y + 0.005);
            let r1 = ring_pt(i + 1, rim_r + 0.012, rim_y + 0.005);
            limb(
                glow,
                r0,
                r1,
                0.011 + f32::from(p.glow()) * 0.0005,
                0.011,
                accent,
            );
            if i % 2 == 0 && (detail || p.glow() >= 8) {
                let c0 = ring_pt(i, 0.06, crown.y + 0.014);
                limb(glow, c0, r0 + Vec3::Y * 0.01, 0.007, 0.009, accent);
            }
        }
        // Crown halo spire & ascending tier rings
        for b in 0..bands {
            let y = crown.y + 0.04 + b as f32 * 0.036;
            let rad = 0.088 + b as f32 * 0.018;
            glow.ring(vec3(crown.x, y, crown.z), rad, 0.012, 16, accent);
        }
        if p.glow() >= 9 {
            // Orbiting additive diamonds around the spinning canopy
            let sparks = 4 + usize::from(p.glow() / 4);
            for k in 0..sparks {
                let a = -spin * 0.8 + k as f32 * TAU / sparks as f32;
                let sp = vec3(
                    crown.x + a.cos() * (rim_r + 0.14),
                    rim_y + 0.04 + (a * 2. + spin).sin() * 0.05,
                    crown.z + a.sin() * (rim_r + 0.14),
                );
                glow.block(sp, vec3(0.048, 0.048, 0.014), accent);
            }
        }
    }
    true
}
