use super::*;

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part, awake: bool) {
    if k == SandScorpion {
        scorpion(s, part, awake);
        return;
    }
    // Lamellar coat and a single broken horse-cutter. The guard and full
    // blade share the right hand, the heavy counterweight the left shoulder.
    human(s, part, OXBLOOD, CARMINE, true);
    match part {
        Part::Body => {
            band(s, 0.98, 0.209, 0.328, 0.202, STEEL);
            band(s, 1.131, 0.064, 0.257, 0.271, GOLD);
            let crown = Vec3::Y * 1.206;
            barb(
                s,
                crown,
                vec3(-0.33, 1.503, 0.),
                vec3(-0.849, 1.22, 0.),
                0.141,
                CARMINE,
            );
            for i in 0..3 {
                let a = vec3(-0.114 * i as f32, 0.542, -0.528);
                let b = a + vec3(-0.184, 0.377 + 0.037 * i as f32, -0.212);
                shaft(s, a, b, 0.21, 0.131, OXBLOOD);
                shaft(s, a.lerp(b, 0.771), b, 0.168, 0.145, GOLD);
                if awake {
                    shaft(s, b, b + vec3(-0.396, 0.535, -0.091), 0.127, 0.016, SAND);
                }
            }
            for d in BOTH {
                let sash = vec3(-0.216, 0.171, d * 0.146);
                shaft(
                    s,
                    sash,
                    sash + vec3(-0.653, -0.381, d * 0.42),
                    0.167,
                    0.039,
                    CARMINE,
                );
            }
        }
        Part::Arm(d) if d > 0. => {
            shaft(
                s,
                GRIP - Vec3::Y * 0.446,
                GRIP + Vec3::Y * 0.236,
                0.061,
                0.071,
                INK,
            );
            let guard = GRIP + Vec3::Y * 0.195;
            s.block(guard, vec3(0.526, 0.105, 0.17), GOLD);
            edge(
                s,
                guard,
                &[
                    (0., 0., 0.121),
                    (0.762, -0.026, 0.195),
                    (1.064, -0.112, 0.246),
                    (1.147, -0.236, 0.118),
                    (1.338, -0.145, 0.163),
                    (1.481, -0.297, 0.017),
                ],
                0.079,
                STEEL,
                BLADE,
            );
            shaft(
                s,
                guard + vec3(-0.102, 0., 0.),
                guard + vec3(-0.359, 1.047, 0.),
                0.076,
                0.066,
                CARMINE,
            );
        }
        Part::Arm(_) => s.block(GRIP, vec3(0.161, 0.291, 0.303), BRASS),
        _ => {}
    }
}

fn scorpion(s: &mut Stonework, part: Part, awake: bool) {
    match part {
        Part::Body => {
            shaft(
                s,
                vec3(-0.66, 0., 0.),
                vec3(0.485, 0., 0.),
                0.334,
                0.416,
                DARK_BRASS,
            );
            for i in 0..4 {
                let p = vec3(0.51 - 0.278 * i as f32, 0.027, 0.);
                shaft(s, p, p - Vec3::X * 0.212, 0.383, 0.454, BRASS);
                shaft(s, p, p - Vec3::X * 0.036, 0.403, 0.414, SAND);
            }
            let head = vec3(0.538, -0.025, 0.);
            shaft(s, head, head + Vec3::X * 0.236, 0.314, 0.212, OXBLOOD);
            eyes(s, head + vec3(0.108, 0.091, 0.233), SAND);
            let tail = [
                vec3(-0.551, 0.044, 0.),
                vec3(-0.971, 0.29, 0.),
                vec3(-1.018, 0.837, 0.),
                vec3(-0.783, 1.223, 0.),
                vec3(-0.286, 1.36, 0.),
                vec3(0.045, 1.254, 0.),
            ];
            for pair in tail.windows(2) {
                shaft(s, pair[0], pair[1], 0.123, 0.132, INK);
                shaft(
                    s,
                    pair[0],
                    pair[0].lerp(pair[1], 0.752),
                    0.192,
                    0.141,
                    if awake { HONEY } else { BRASS },
                );
            }
            barb(
                s,
                tail[5],
                vec3(0.305, 1.027, 0.),
                vec3(0.233, 0.722, 0.),
                0.157,
                CARMINE,
            );
            if awake {
                for d in BOTH {
                    shaft(
                        s,
                        tail[4],
                        tail[5] + vec3(0.216, 0.224, d * 0.382),
                        0.13,
                        0.01,
                        SAND,
                    );
                    shaft(
                        s,
                        tail[2],
                        tail[2] + vec3(-0.375, 0.187, d * 0.309),
                        0.117,
                        0.019,
                        CARMINE,
                    );
                }
            }
        }
        Part::Arm(d) => {
            let claw = vec3(0.341, 0.083, d * 0.23);
            shaft(s, Vec3::ZERO, claw, 0.121, 0.221, BRASS);
            for split in BOTH {
                let bend = claw + vec3(0.289, 0.037, split * 0.172);
                shaft(s, claw, bend, 0.239, 0.145, HONEY);
                shaft(
                    s,
                    bend,
                    claw + vec3(0.643, 0., split * 0.079),
                    0.156,
                    0.016,
                    OXBLOOD,
                );
            }
        }
        Part::Boot(d) => {
            for i in -1..=1 {
                let a = Vec3::X * 0.239 * i as f32;
                let knee = a + vec3(0.228 * i as f32, 0.187, 0.413 * d);
                shaft(s, a, knee, 0.111, 0.123, BRASS);
                shaft(
                    s,
                    knee,
                    knee + vec3(-0.119, -0.689, d * 0.285),
                    0.094,
                    0.016,
                    INK,
                );
            }
        }
    }
}
