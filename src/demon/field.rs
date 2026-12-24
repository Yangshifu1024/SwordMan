//! Five rigid parts per creature. Backs and muzzle point along local X.
//! Silhouettes carry species and attack role even with nameplates hidden.
pub(super) mod frontier;
mod king;
mod regional;

use super::*;
use crate::wild::Kind::{self, *};

pub fn beast(k: Kind) -> bool {
    matches!(
        k,
        Wolf | Fox
            | FrostFang
            | PackFang
            | WolfKing
            | Beast
            | Tusk
            | InkHound
            | SandRam
            | FrostWolf
            | Otter
            | MineBeast
            | Ibex
    )
}

pub fn make(k: Kind, part: Part) -> Mesh {
    let mut s = Stonework::default();
    if k.base() != k && matches!(part, Part::Body) {
        // The non-quest officer's single indigo pennant points out to the
        // unarmed side, clear of the eyes and weapon in the overhead view.
        let foot = vec3(-0.26, 0.28, -0.22);
        let tip = vec3(-0.52, 1.38, -0.84);
        regional::shaft(&mut s, foot, tip, 0.047, 0.032, GOLD);
        let fold = tip + vec3(-0.35, -0.19, -0.05);
        regional::shaft(&mut s, tip, fold, 0.132, 0.152, 0x355489);
        for d in [-1., 1.] {
            regional::shaft(
                &mut s,
                fold,
                fold + vec3(-0.32, d * 0.17, -0.03),
                0.093,
                0.014,
                0x8de9df,
            );
        }
    }
    let k = k.base();
    if k == Boss {
        king::draw(&mut s, part);
        return s.finish();
    }
    if regional::draw(&mut s, k, part) || frontier::draw(&mut s, k, part) {
        return s.finish();
    }
    if beast(k) {
        quadruped(&mut s, k, part)
    } else {
        raider(&mut s, k, part)
    }
    s.finish()
}

fn quadruped(s: &mut Stonework, k: Kind, part: Part) {
    let (fur, back, bib) = match k {
        Fox => (0xc94024, 0x8e261f, 0xffd89d),
        WolfKing => (0x384158, 0x151934, 0xe9c786),
        Beast => (0x843c37, 0x362332, 0xf2b25b),
        _ => (0x626176, 0x26304b, 0xd1c9b9),
    };
    if let Part::Arm(_) | Part::Boot(_) = part {
        let front = matches!(part, Part::Arm(_));
        let knee = vec3(if front { -0.05 } else { 0.10 }, -0.25, 0.);
        s.taper(Vec3::Y * 0.07, knee, 0.14, 0.09, 6, fur);
        let foot = vec3(if front { 0.04 } else { -0.06 }, -0.49, 0.);
        s.taper(knee, foot, 0.09, 0.062, 6, back);
        s.taper(
            foot - Vec3::X * 0.03,
            foot + Vec3::X * 0.16,
            0.084,
            0.06,
            5,
            if k == Fox { bib } else { back },
        );
        return;
    }
    let rump = vec3(-0.48, 0., 0.);
    let chest = vec3(0.35, 0.08, 0.);
    let skull = vec3(0.57, 0.32, 0.);
    s.taper(rump, chest, 0.24, 0.325, 8, fur);
    s.taper(
        rump + Vec3::Y * 0.18,
        chest + Vec3::Y * 0.19,
        0.09,
        0.21,
        6,
        back,
    );
    s.taper(chest - Vec3::Y * 0.18, skull, 0.21, 0.265, 7, bib);
    s.taper(
        skull - Vec3::X * 0.2,
        skull + Vec3::X * 0.17,
        0.295,
        0.2,
        7,
        fur,
    );
    s.taper(skull, skull + vec3(0.36, -0.06, 0.), 0.2, 0.084, 6, bib);
    s.block(skull + vec3(0.35, -0.03, 0.), vec3(0.09, 0.1, 0.13), INK);
    let tip = vec3(-1.08, if k == Fox { 0.64 } else { 0.12 }, 0.);
    let tail = rump.lerp(tip, 0.53) + vec3(-0.07, -0.12, 0.);
    let r = if k == Fox { 0.22 } else { 0.105 };
    s.taper(rump, tail, 0.08, r, 6, fur);
    s.taper(tail, tip, r, 0.01, 6, if k == Fox { bib } else { back });
    for d in [-1., 1.] {
        let ear = skull + vec3(-0.06, 0.09, d * 0.15);
        s.taper(
            ear,
            ear + vec3(-0.13, 0.29, d * 0.10),
            0.125,
            0.012,
            4,
            back,
        );
        s.block(
            skull + vec3(0.16, 0.048, d * 0.18),
            vec3(0.116, 0.05, 0.051),
            0xffda66,
        );
        s.taper(
            skull + vec3(0.03, -0.04, d * 0.15),
            skull + vec3(-0.19, -0.11, d * 0.31),
            0.127,
            0.008,
            4,
            bib,
        );
        if matches!(k, WolfKing | Beast) {
            for j in 0..3 {
                let root = chest + vec3(-0.2 * j as f32, 0.23, d * 0.16);
                s.taper(
                    root,
                    root + vec3(-0.21, 0.33 - 0.055 * j as f32, d * 0.17),
                    0.16,
                    0.003,
                    4,
                    if j == 0 { GOLD } else { back },
                );
            }
        }
    }
}
fn raider(s: &mut Stonework, k: Kind, part: Part) {
    let (cloth, rim) = match k {
        Archer => (0x475641, 0xe79c3b),
        Raider => (0x275273, 0x4db4b4),
        Beast | Wraith => (0x332145, 0x9567bc),
        Boss => (0x231e3a, 0xda4166),
        Iron => (0x762e33, 0xf7ae37),
        Chief => (0x652a4f, 0xf89742),
        Armored => (0x514354, 0xb57248),
        _ => (0x842934, 0xd65636),
    };
    let heavy = matches!(k, Iron | Chief | Armored | Boss);
    match part {
        Part::Boot(_) => {
            s.taper(Vec3::Y * 0.12, Vec3::NEG_Y * 0.24, 0.154, 0.11, 6, cloth);
            s.taper(-Vec3::Y * 0.22, -Vec3::Y * 0.43, 0.112, 0.095, 6, INK);
            s.block(vec3(0.052, -0.414, 0.), vec3(0.31, 0.122, 0.185), INK);
        }
        Part::Body => {
            let r = if heavy { 0.45 } else { 0.35 };
            s.taper(-Vec3::Y * 0.17, Vec3::Y * 0.19, r, 0.27, 8, cloth);
            s.taper(Vec3::Y * 0.1, Vec3::Y * 0.21, 0.32, 0.31, 8, INK);
            s.taper(Vec3::Y * 0.22, Vec3::Y * 0.67, 0.29, r, 7, cloth);
            for i in 0..if heavy { 3 } else { 1 } {
                let p = Vec3::Y * (0.37 + 0.11 * i as f32);
                s.taper(p, p + Vec3::Y * 0.09, r, r * 0.93, 8, STEEL);
            }
            s.taper(Vec3::Y * 0.61, Vec3::Y * 0.74, r + 0.038, 0.235, 8, rim);
            s.taper(Vec3::Y * 0.66, Vec3::Y * 1.09, 0.214, 0.28, 8, 0x8e5342);
            s.taper(Vec3::Y * 0.65, Vec3::Y * 0.867, 0.224, 0.269, 7, INK);
            s.taper(Vec3::Y * 0.952, Vec3::Y * 1.16, 0.32, 0.22, 8, INK);
            s.taper(Vec3::Y * 0.958, Vec3::Y * 1.029, 0.34, 0.31, 8, rim);
            if k == Archer || k == Raider {
                s.taper(
                    Vec3::Y * 1.06,
                    Vec3::Y * 1.27,
                    0.47,
                    0.11,
                    8,
                    if k == Archer { 0x9a673b } else { 0x36597c },
                );
            } else {
                s.taper(Vec3::Y * 1.13, Vec3::Y * 1.31, 0.12, 0.075, 6, INK);
            }
            for d in [-1., 1.] {
                s.block(
                    vec3(0.251, 0.909, d * 0.1),
                    vec3(0.055, 0.038, 0.076),
                    0xffdd77,
                );
                if heavy {
                    let shoulder = vec3(0., 0.55, 0.38 * d);
                    s.taper(
                        shoulder,
                        shoulder + vec3(-0.04, 0.25, 0.10 * d),
                        0.248,
                        0.19,
                        6,
                        STEEL,
                    );
                    s.taper(
                        shoulder + Vec3::Y * 0.06,
                        shoulder + Vec3::Y * 0.12,
                        0.253,
                        0.26,
                        6,
                        rim,
                    );
                }
                if k == Boss || k == Wraith || k == Iron {
                    let horn = vec3(-0.1, 1.06, 0.2 * d);
                    s.taper(
                        horn,
                        horn + vec3(-0.22, if k == Boss { 0.8 } else { 0.45 }, 0.27 * d),
                        0.14,
                        0.004,
                        5,
                        rim,
                    );
                }
                if matches!(k, Chief | Boss) {
                    let flag = vec3(-0.28, 0.38, 0.26 * d);
                    s.taper(
                        flag,
                        flag + vec3(-0.34, 1.13, d * 0.32),
                        0.085,
                        0.007,
                        5,
                        GOLD,
                    );
                    s.taper(
                        flag + Vec3::Y * 0.4,
                        flag + vec3(-0.33, 1., d * 0.28),
                        0.215,
                        0.03,
                        4,
                        cloth,
                    );
                }
            }
        }
        Part::Arm(d) => {
            let hand = vec3(0.44, -0.22, 0.);
            s.taper(Vec3::ZERO, hand, 0.155, 0.09, 6, cloth);
            s.taper(hand - Vec3::X * 0.13, hand, 0.125, 0.112, 6, INK);
            if d < 0. {
                return;
            }
            if k == Archer {
                for sign in [-1., 1.] {
                    let end = hand + vec3(-0.21, 0.68 * sign, 0.);
                    s.taper(hand, end, 0.065, 0.023, 5, GOLD);
                    s.taper(end, hand - Vec3::X * 0.21, 0.012, 0.012, 4, 0xe7d798);
                }
                s.taper(
                    hand - Vec3::X * 0.37,
                    hand + Vec3::X * 0.44,
                    0.018,
                    0.02,
                    5,
                    0xf6d5a0,
                );
            } else {
                let tip = hand + vec3(if heavy { 1.02 } else { 0.85 }, 0.54, 0.);
                s.taper(hand - Vec3::X * 0.22, tip, 0.059, 0.045, 5, 0x6d4127);
                s.taper(
                    hand + vec3(0.17, 0.06, 0.),
                    tip,
                    0.074,
                    if heavy { 0.162 } else { 0.093 },
                    5,
                    0xb5c3c3,
                );
                s.taper(
                    tip,
                    tip + vec3(0.15, 0.18, 0.),
                    if heavy { 0.162 } else { 0.093 },
                    0.,
                    5,
                    0xe1ece9,
                );
                if matches!(k, Iron | Boss) {
                    s.block(tip, vec3(0.41, 0.59, 0.27), STEEL);
                    s.block(tip + Vec3::X * 0.17, vec3(0.07, 0.62, 0.28), GOLD);
                }
            }
        }
    }
}
