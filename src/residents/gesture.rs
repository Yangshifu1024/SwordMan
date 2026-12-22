//! Rigid work gestures. Hands and tools share vertices in a single child
//! anchored at the shoulder, so the grip survives every turn and gesture.
use super::*;

pub(super) struct Rig {
    pub body: Stonework,
    pub working: Stonework,
    pub pivot: Vec3,
    pub freight: Option<Stonework>,
}

impl Npc {
    pub(super) fn moves_arm(self, sign: f32) -> bool {
        use Npc::*;
        match self {
            Granny => true,
            Clerk | Ink | Driver => sign < 0.,
            Trader => false,
            Inn | Keeper | Coach | Smith | Herbalist | Boatman => sign > 0.,
        }
    }

    pub(super) fn pivot(self, bulk: f32) -> Vec3 {
        match self {
            Self::Trader => vec3(0., 1.316, -0.136),
            Self::Granny => y(1.205),
            _ => vec3(
                if self.moves_arm(1.) { 0.26 } else { -0.26 } * bulk,
                1.205,
                0.,
            ),
        }
    }

    // In conversation tools settle. In the street, actions use different
    // timings: the hammer drops quickly, the bamboo pole sweeps slowly.
    pub(super) fn motion(self, phase: f32, talking: bool) -> Quat {
        use Npc::*;
        let slow = (phase * 0.62).sin();
        let beat = phase.sin();
        let lift = (0.5 + 0.5 * beat).powi(2);
        let (pitch, yaw, roll) = match self {
            Inn => (-0.16 - 0.19 * beat, 0.11 * slow, 0.04 * beat),
            Clerk => (-0.17 - 0.23 * slow, 0.12 * beat, 0.),
            Keeper => (-0.085 - 0.08 * slow, 0., 0.05 * slow),
            Coach => (-0.31 * lift, 0.18 * slow, -0.13 * lift),
            Smith => {
                let t = (phase * 0.28).rem_euclid(1.);
                let stroke = if t < 0.58 {
                    t / 0.58
                } else {
                    ((0.76 - t) / 0.18).max(0.)
                };
                let eased = stroke * stroke * (3. - 2. * stroke);
                (0.85 - 1.18 * eased, 0., -0.12)
            }
            Granny => (-0.09 - 0.095 * (phase * 1.55).sin(), 0., 0.),
            Ink => (-0.16 * lift, -0.13 * beat, -0.04),
            Herbalist => (-0.24 - 0.12 * slow, 0.06 * beat, 0.089 * beat),
            Trader => (0.075 * slow, 0., 0.067 * beat),
            Boatman => (-0.14 - 0.135 * slow, -0.125 * beat, 0.035 * beat),
            Driver => (-0.12 - 0.18 * (phase * 1.6).sin(), 0., 0.08 * slow),
        };
        let weight = if talking { 0.25 } else { 1. };
        Quat::from_euler(EulerRot::YXZ, yaw * weight, pitch * weight, roll * weight)
    }
}

pub(super) fn swing(tr: &mut Transform, pivot: Vec3, rotation: Quat, dt: f32) {
    tr.rotation = tr.rotation.slerp(rotation, 1. - (-14. * dt).exp());
    tr.translation = pivot - tr.rotation * pivot;
}

// These travel with the working hand or yoke, without adding a collider or a
// source of interaction. They are visible only after the final delivery.
pub(super) fn freight(npc: Npc, left: Vec3, right: Vec3) -> Option<Stonework> {
    let mut s = Stonework::default();
    match npc {
        Npc::Trader => {
            for side in [-1., 1.] {
                let p = vec3(side * 0.826, 0.871, -0.136);
                s.block(p, vec3(0.45, 0.20, 0.47), 0x26756d);
                for x in [-0.12, 0.12] {
                    s.block(p + Vec3::X * x, vec3(0.036, 0.21, 0.485), GOLD);
                }
                s.block(p + y(0.107), vec3(0.15, 0.018, 0.25), PAPER);
                s.block(p + y(0.119), vec3(0.089, 0.012, 0.089), 0xab482d);
            }
        }
        Npc::Boatman => {
            // Three red mooring knots on the working pole.
            for i in 0..3 {
                let p = right + vec3(0.23, 0.73 + 0.086 * i as f32, -0.09);
                s.taper(p, p + y(0.063), 0.087, 0.089, 7, 0xb64b32);
                s.block(p + Vec3::X * 0.18, vec3(0.37, 0.062, 0.052), 0xe78041);
            }
        }
        Npc::Driver => {
            for sign in [-1., 1.] {
                let p = left + vec3(0., 0.035, 0.055 * sign);
                s.taper(
                    p,
                    p + vec3(-0.26, -0.32, 0.1 * sign),
                    0.041,
                    0.029,
                    5,
                    0xc54e34,
                );
            }
        }
        _ => return None,
    }
    Some(s)
}

#[test]
fn working_limbs_keep_their_pivot_and_grip_in_all_eight_views() {
    for npc in Npc::ALL.into_iter().chain([Npc::Driver]) {
        let rig = model(npc);
        assert!(rig.body.finish().count_vertices() > 0);
        assert!(rig.working.finish().count_vertices() > 0);
        assert_eq!(
            rig.freight.is_some(),
            matches!(npc, Npc::Boatman | Npc::Driver | Npc::Trader)
        );
        let mut t = Transform::default();
        let mut moved = false;
        for step in 0..240 {
            let phase = step as f32 / 60. * 1.9;
            swing(&mut t, rig.pivot, npc.motion(phase, step >= 200), 1. / 60.);
            moved |= t.rotation.angle_between(Quat::IDENTITY) > 0.045;
            assert!(t.rotation.is_finite() && t.rotation.is_normalized());
            for i in 0..8 {
                let view = Quat::from_rotation_y(i as f32 * TAU / 8.);
                let after = view * t.transform_point(rig.pivot);
                assert!(after.distance(view * rig.pivot) < 0.0001, "{npc:?}");
            }
        }
        assert!(moved, "{npc:?} gesture stayed at rest");
    }
}
