//! The relay's opponents use three attack silhouettes: diving animals,
//! long arms and throwing weapons. Pivots use the shared five-piece rig.
use super::*;

pub(super) fn belongs(k: Kind) -> bool {
    matches!(
        k,
        CragApe
            | CliffSaber
            | StoneSlinger
            | RopeDart
            | CloudEagle
            | WingLizard
            | RopeGuard
            | StarSand
            | TwinKites
            | AstralDrake
            | BladeDoll
            | CryptGuard
            | SwordBox
            | TabletSlave
            | SwordGhost
            | RedMask
            | Ruler
            | Lamplighter
            | Judge
            | Censor
            | GlassLion
            | CloudLance
            | Reflection
            | MirrorBearer
            | SunCrane
            | Arbiter
    )
}

pub(in crate::demon) fn frame(phase: u8) -> Mesh {
    let mut s = Stonework::default();
    draw(&mut s, Arbiter, Part::Body, phase);
    s.finish()
}

fn wing(s: &mut Stonework, side: f32, span: f32, base: Vec3, tint: u32) {
    for i in 0..4 {
        let t = i as f32 / 4.;
        let tip = base + vec3(-0.28 - t, 0.33 + t * 0.33, side * (1. - t * 0.39) * span);
        shaft(
            s,
            base,
            tip,
            0.16,
            0.023,
            if i % 2 == 0 { tint } else { IVORY },
        );
    }
}

fn beast(s: &mut Stonework, k: Kind, part: Part, dye: u32, rim: u32, phase: u8) {
    let bird = matches!(k, CloudEagle | SunCrane);
    let winged = bird || matches!(k, WingLizard | AstralDrake);
    let neck = match k {
        SunCrane => 0.78,
        CloudEagle => 0.51,
        AstralDrake => 0.41,
        CragApe => 0.56,
        Censor => 0.32,
        _ => 0.23,
    };
    match part {
        Part::Body => {
            shaft(
                s,
                vec3(-0.52, 0., 0.),
                vec3(0.32, 0.09, 0.),
                0.27,
                0.37,
                dye,
            );
            let head = vec3(0.47, neck, 0.);
            shaft(
                s,
                vec3(0.14, 0.07, 0.),
                head,
                0.24,
                if bird { 0.12 } else { 0.29 },
                rim,
            );
            s.block(head, vec3(0.44, 0.36, 0.45), dye);
            shaft(
                s,
                head + Vec3::X * 0.18,
                head + vec3(if bird { 0.69 } else { 0.4 }, -0.08, 0.),
                0.136,
                0.046,
                if bird { GOLD } else { INK },
            );
            for d in BOTH {
                s.block(
                    head + vec3(0.204, 0.062, d * 0.157),
                    vec3(0.09, 0.055, 0.097),
                    GOLD,
                );
                if matches!(k, GlassLion | Censor) {
                    for j in 0..4 {
                        let a = 0.36 + j as f32 * 0.68;
                        shaft(
                            s,
                            head - Vec3::X * 0.13,
                            head + vec3(-0.31, a.cos() * 0.54, d * a.sin() * 0.55),
                            0.18,
                            0.08,
                            rim,
                        );
                    }
                }
                if matches!(k, Censor | AstralDrake | CragApe) {
                    shaft(
                        s,
                        head + vec3(0., 0.1, d * 0.13),
                        head + vec3(-0.21, 0.51, d * 0.32),
                        0.114,
                        0.016,
                        GOLD,
                    );
                }
                if phase > 1 {
                    wing(s, d, 1.22, vec3(-0.28, 0.27, d * 0.2), GOLD);
                }
            }
            if k == SunCrane {
                hoop(
                    s,
                    vec3(-0.13, 0.56, 0.),
                    Vec3::Y,
                    Vec3::Z,
                    0.57,
                    0.095,
                    GOLD,
                );
            }
            let tail = vec3(-0.93, 0.28, 0.);
            shaft(s, vec3(-0.35, 0., 0.), tail, 0.14, 0.076, dye);
            shaft(s, tail, tail + vec3(-0.36, 0.17, 0.), 0.12, 0.023, rim);
        }
        Part::Arm(d) if winged => wing(s, d, if bird { 1.13 } else { 0.84 }, Vec3::ZERO, dye),
        Part::Boot(_) | Part::Arm(_) => {
            let foot = if k == CragApe && matches!(part, Part::Arm(_)) {
                vec3(0.26, -0.51, 0.)
            } else {
                vec3(0., -0.45, 0.)
            };
            shaft(s, Vec3::ZERO, foot, 0.167, 0.103, dye);
            s.block(foot + vec3(0.047, -0.023, 0.), vec3(0.31, 0.19, 0.21), rim);
        }
    }
}
fn four_legged(k: Kind) -> bool {
    matches!(
        k,
        CragApe | WingLizard | GlassLion | CloudEagle | AstralDrake | Censor | SunCrane
    )
}
fn dial(s: &mut Stonework, phase: u8) {
    let at = |angle: f32, r: f32| vec3(-0.37, 0.71 + r * angle.cos(), r * angle.sin());
    for i in -6..6 {
        let a = i as f32 * TAU / 24.;
        shaft(s, at(a, 1.), at(a + TAU / 24., 1.), 0.071, 0.071, GOLD);
        if i % 2 == 0 {
            shaft(s, at(a, 0.79), at(a, 1.13), 0.073, 0.04, IVORY);
        }
    }
    if phase >= 2 {
        hoop(s, at(0., 0.), Vec3::Y, Vec3::Z, 0.73, 0.087, PORCELAIN);
    }
    if phase >= 3 {
        for d in BOTH {
            wing(s, d, 1.19, at(d * TAU / 4., 0.58), GOLD);
        }
    }
}
pub(in crate::demon) fn draw(s: &mut Stonework, k: Kind, part: Part, phase: u8) -> bool {
    let (dye, rim) = match k {
        CragApe | CliffSaber | StoneSlinger | RopeDart | CloudEagle => (0x693b30, 0xffb44d),
        WingLizard | RopeGuard | StarSand | TwinKites | AstralDrake => (0x473078, 0x99cbf1),
        BladeDoll | CryptGuard | SwordBox | TabletSlave | SwordGhost => (0x2a3749, 0x75cac6),
        RedMask | Ruler | Lamplighter | Judge | Censor => (0x961f34, 0xffc371),
        GlassLion | CloudLance | Reflection | MirrorBearer | SunCrane => (0x235676, 0x63dfc2),
        Arbiter => (0x391f52, 0xffcc63),
        _ => return false,
    };
    if four_legged(k) {
        beast(s, k, part, dye, rim, phase);
        return true;
    }
    human(
        s,
        part,
        dye,
        rim,
        matches!(
            k,
            BladeDoll | RedMask | TabletSlave | Judge | Arbiter | SwordGhost
        ),
    );
    let point = vec3(-0.31, 0.46, 0.);
    match part {
        Part::Body => match k {
            Arbiter => dial(s, phase),
            TabletSlave => {
                s.block(point, vec3(0.25, 1.86, 0.93), STEEL_BLUE);
                for h in [0., 0.2, 0.4] {
                    s.block(point + vec3(-0.13, h, 0.), vec3(0.03, 0.08, 0.48), GOLD);
                }
            }
            SwordBox | SwordGhost | BladeDoll => {
                for i in -2..=2 {
                    let off = i as f32;
                    let tip = point
                        + vec3(
                            -0.32,
                            if k == SwordGhost { 1.26 } else { 0.82 },
                            off * if phase == 2 { 0.65 } else { 0.28 },
                        );
                    shaft(
                        s,
                        point,
                        tip,
                        0.068,
                        0.027,
                        if i % 2 == 0 { BLADE } else { rim },
                    );
                }
            }
            RopeDart | MirrorBearer | Reflection | StarSand => {
                hoop(
                    s,
                    point,
                    Vec3::Y,
                    Vec3::Z,
                    if k == MirrorBearer { 0.78 } else { 0.52 },
                    0.093,
                    rim,
                );
            }
            TwinKites => {
                for d in BOTH {
                    wing(s, d, 1.09, point, rim);
                }
            }
            Judge | Ruler => s.block(
                vec3(0., 1.18, 0.),
                vec3(0.37, 0.17, if k == Judge { 1.44 } else { 0.75 }),
                INK,
            ),
            Lamplighter => {
                for d in BOTH {
                    s.block(
                        point + vec3(0., 0.53, d * 0.4),
                        vec3(0.24, 0.39, 0.24),
                        GOLD,
                    );
                }
            }
            RedMask => s.block(vec3(0.26, 0.84, 0.), vec3(0.086, 0.21, 0.32), CARMINE),
            _ => band(s, 1.11, 0.18, 0.34, 0.135, rim),
        },
        Part::Arm(d) if d > 0. || matches!(k, TwinKites | MirrorBearer) => match k {
            RopeGuard | CloudLance | CryptGuard | Ruler | Judge => {
                shaft(
                    s,
                    GRIP - Vec3::X * 0.58,
                    GRIP + Vec3::X * 1.27,
                    0.056,
                    0.05,
                    DARK_BRASS,
                );
                shaft(
                    s,
                    GRIP + Vec3::X * 1.22,
                    GRIP + Vec3::X * 1.73,
                    0.145,
                    0.014,
                    BLADE,
                );
            }
            Reflection | StarSand | MirrorBearer | RopeDart | TwinKites => {
                hoop(s, GRIP + Vec3::Y * 0.26, Vec3::X, Vec3::Y, 0.31, 0.081, rim);
            }
            StoneSlinger | Lamplighter | SwordBox => {
                s.block(GRIP + Vec3::Y * 0.16, vec3(0.26, 0.26, 0.26), rim);
            }
            _ => {
                s.block(GRIP + Vec3::X * 0.14, vec3(0.09, 0.46, 0.11), GOLD);
                let reach = if k == Arbiter { 1.72 } else { 1.12 };
                shaft(
                    s,
                    GRIP + Vec3::X * 0.15,
                    GRIP + vec3(reach, 0.25, 0.),
                    0.145,
                    0.026,
                    BLADE,
                );
            }
        },
        Part::Arm(_) if k == Arbiter => shaft(s, GRIP, vec3(-0.63, -0.62, -0.11), 0.18, 0.24, rim),
        _ => {}
    }
    true
}
pub(super) fn pose(m: &Demon, part: Part, f: Motion, fall: f32) -> Transform {
    let Motion {
        bob,
        step,
        lift,
        hit,
        flash,
    } = f;
    let rock = lift * 0.21 - hit * 0.36 + flash * 0.17 - fall * 1.36;
    if four_legged(m.kind) {
        let h = 0.6 + bob - 0.36 * fall;
        return match part {
            Part::Body => pivot(vec3(0., h, 0.), rock, 0.),
            Part::Arm(d) => pivot(
                vec3(0.32, h, d * 0.224),
                rock + step * d * 0.39 + 0.42 * lift,
                0.,
            ),
            Part::Boot(d) => pivot(vec3(-0.32, h, d * 0.19), rock - step * d * 0.46, 0.),
        };
    }
    match part {
        Part::Body => pivot(
            vec3(0., 0.465 + bob - 0.27 * fall, 0.),
            rock,
            0.14 * lift - 0.25 * hit,
        ),
        Part::Arm(d) => shoulder(
            d,
            f,
            0.24 + lift * 1.1 - hit * 0.88 + rock,
            d * (lift * 0.38 - hit * 0.71),
        ),
        Part::Boot(d) => pivot(
            vec3(0., 0.482 + 0.09 * (d * step).max(0.), d * 0.18),
            0.43 * d * step - fall,
            0.,
        ),
    }
}
