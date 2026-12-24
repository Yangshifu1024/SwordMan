//! The snowy pass reuses the existing shoulder pivots. New tools attach to
//! the same moving hand as the corresponding service in Qingmo.
use super::*;
const FUR: u32 = 0xeee0c1;
const STEEL: u32 = 0x445670;
const ICE: u32 = 0xbde6ed;
const SEAL: u32 = 0xc73c2f;

fn dye(npc: Npc) -> u32 {
    use Npc::*;
    match npc {
        Inn => 0xa84949,
        Clerk => 0x2e476b,
        Keeper => 0x732536,
        Coach => 0x345967,
        Smith => 0x753e2f,
        Granny => 0x22594c,
        Ink => 0x3e4661,
        Herbalist => 0x1a7370,
        Trader => 0x4d3871,
        Boatman => 0x1e648b,
        Driver => 0x60312a,
    }
}

pub(crate) fn palette(npc: Npc) -> (u32, u32) {
    let color = dye(npc);
    let trim = if matches!(npc, Npc::Keeper | Npc::Smith | Npc::Clerk | Npc::Trader) {
        GOLD
    } else {
        ICE
    };
    (color, trim)
}
pub(super) fn mantle(s: &mut Stonework, npc: Npc, bulk: f32) -> (u32, u32) {
    let (color, trim) = palette(npc);
    for side in [-1., 1.] {
        let hem = vec3(side * 0.188 * bulk, 0.55, -0.31);
        let nape = vec3(side * 0.106 * bulk, 1.37, -0.18);
        s.taper(hem, nape, 0.165, 0.233, 7, color);
        s.taper(hem - y(0.065), hem + y(0.048), 0.173, 0.171, 7, FUR);
        for i in 0..4 {
            let a = i as f32 * 0.572;
            let p = vec3(
                side * a.sin() * 0.332 * bulk,
                1.28 + 0.07 * a.cos(),
                a.cos() * 0.261,
            );
            s.crown(p, 0.119, [FUR, 0xc8b89b, FUR]);
        }
    }
    s.taper(y(1.26), y(1.39), 0.346 * bulk, 0.261, 9, FUR);
    s.block(vec3(0.107, 1.264, 0.337), vec3(0.121, 0.137, 0.092), trim);
    (color, trim)
}

pub(super) fn tools(
    s: &mut Stonework,
    working: &mut Stonework,
    npc: Npc,
    l: Vec3,
    r: Vec3,
    trim: u32,
) {
    use Npc::*;
    match npc {
        Keeper => {
            // Plumed helmet, lamellar skirt and a long signal lance.
            s.taper(y(1.69), y(1.838), 0.303, 0.219, 9, STEEL);
            s.taper(y(1.677), y(1.719), 0.319, 0.313, 9, GOLD);
            s.taper(y(1.837), vec3(0., 2.159, -0.114), 0.067, 0.116, 6, SEAL);
            for i in -2..=2 {
                let p = vec3(i as f32 * 0.11, 0.716, 0.314 - (i * i) as f32 * 0.019);
                s.block(p, vec3(0.102, 0.301, 0.064), STEEL);
                s.block(p + y(0.076), Vec3::splat(0.071), GOLD);
            }
            let tip = r + y(0.89);
            working.taper(r - y(1.), tip, 0.041, 0.043, 7, WOOD);
            working.taper(tip, tip + y(0.368), 0.104, 0.004, 5, ICE);
            working.taper(tip - y(0.227), tip, 0.145, 0.057, 7, SEAL);
        }
        Granny => {
            // Hunter's forearms and crossbow swing as one rigid assembly.
            s.taper(y(1.67), y(1.921), 0.298, 0.214, 9, 0x4d3727);
            s.taper(y(1.664), y(1.751), 0.328, 0.323, 9, FUR);
            let mid = l.midpoint(r) + Vec3::Z * 0.127;
            working.block(mid, vec3(0.876, 0.122, 0.19), WOOD);
            working.block(mid + Vec3::Z * 0.308, vec3(0.14, 0.127, 0.87), 0x6b3829);
            working.block(mid + vec3(0., 0.092, 0.39), vec3(0.036, 0.035, 0.81), ICE);
            working.block(mid + Vec3::Z * 0.576, vec3(1.23, 0.082, 0.091), STEEL);
            for side in [-1., 1.] {
                working.block(
                    mid + vec3(0.58 * side, 0., 0.511),
                    vec3(0.109, 0.082, 0.201),
                    GOLD,
                );
            }
            let back = vec3(-0.416, 1.301, -0.27);
            s.taper(back - y(0.519), back + y(0.213), 0.132, 0.176, 7, WOOD);
            for i in -1..=1 {
                let q = back + vec3(0.09 * i as f32, 0., 0.);
                let tip = q + vec3(-0.17, 0.626 + i as f32 * 0.043, -0.037);
                s.taper(q, tip, 0.018, 0.019, 5, GOLD);
                s.taper(tip - y(0.121), tip, 0.034, 0.057, 5, SEAL);
            }
        }
        Trader => {
            // The scout's feather pennant sways from the shoulder harness.
            s.taper(y(1.671), y(1.764), 0.29, 0.282, 9, SEAL);
            s.crown(vec3(0., 1.8, -0.206), 0.183, [INK, STEEL, INK]);
            let pole = vec3(-0.378, 1.28, -0.388);
            working.taper(pole - y(0.519), pole + y(0.927), 0.039, 0.036, 6, WOOD);
            working.crown(pole + y(0.961), 0.072, [GOLD, FUR, GOLD]);
            for (i, width) in [0.555, 0.478, 0.32, 0.205].into_iter().enumerate() {
                working.block(
                    pole + vec3(-width / 2., 0.804 - i as f32 * 0.114, 0.),
                    vec3(width, 0.116, 0.056),
                    if i == 1 { GOLD } else { SEAL },
                );
            }
            s.taper(r - y(0.192), r + y(0.188), 0.079, 0.079, 7, ICE);
        }
        Boatman => {
            s.taper(y(1.68), y(1.889), 0.301, 0.174, 9, dye(npc));
            s.taper(y(1.673), y(1.74), 0.316, 0.299, 9, FUR);
            for side in [-1., 1.] {
                let p = vec3(side * 0.272, 1.455, -0.12);
                s.taper(p - y(0.331), p + y(0.229), 0.043, 0.091, 7, INK);
                s.crown(p - y(0.339), 0.072, [SEAL, SEAL, GOLD]);
            }
            let point = r - y(0.805);
            working.taper(point, r + vec3(0.178, 1.031, 0.), 0.053, 0.04, 7, WOOD);
            working.taper(point - y(0.213), point, 0.01, 0.083, 6, ICE);
            working.block(r + vec3(0.169, 0.912, 0.), vec3(0.334, 0.084, 0.093), GOLD);
            basket(s, l - y(0.423), 0.24, 0.382);
        }
        _ => accessories(s, working, npc, l, r, trim),
    }
}

#[test]
fn every_northern_service_has_a_work_pose_without_caravan_freight() {
    for npc in Npc::ALL {
        let rig = caravan(npc, City::Beiming);
        assert!(rig.body.finish().count_vertices() > 0);
        assert!(rig.working.finish().count_vertices() > 0);
        assert!(rig.freight.is_none());
    }
}
