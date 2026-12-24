//! Field leaders retain the five articulated meshes of ordinary fighters.
//! Their second silhouette replaces only the torso, carrying the same limb
//! pivots and every weapon through a phase change during a wind-up.
use super::*;
mod beasts;
mod desert;
mod north;
mod patrol;
mod stance;

const FROST: u32 = 0x94deec;
const AZURE: u32 = 0x30577b;
const JADE: u32 = 0x1a6c6a;
const HONEY: u32 = 0xf7a637;
const OXBLOOD: u32 = 0x691f35;

pub(in crate::demon) fn awakened(kind: Kind) -> Mesh {
    let mut s = Stonework::default();
    assert!(draw(&mut s, kind, Part::Body, true));
    s.finish()
}

pub(super) fn draw(s: &mut Stonework, k: Kind, part: Part, awake: bool) -> bool {
    match k {
        CloudEagle | AstralDrake | SwordGhost | Censor | SunCrane => {
            return super::sky::draw(s, k, part, if awake { 2 } else { 1 });
        }
        MoonWolf | RockBoar | FloodDragon | SnowBear | IceTurtle | SunLion => {
            beasts::beast(s, k, part, awake)
        }
        InkApe | FrostSword | SnowApe | IronGiant => north::fighter(s, k, part, awake),
        RedBlade | SandScorpion => desert::draw(s, k, part, awake),
        HookArmor | RedArmor | FrostFang | NetGuard | PackFang | Lieutenant | StoneGuard => {
            patrol::draw(s, k, part)
        }
        _ => return false,
    }
    true
}

pub(in crate::demon) use stance::pose;

// Paired eye slits on either cheek, visible past the muzzle in profile.
fn eyes(s: &mut Stonework, root: Vec3, color: u32) {
    for d in BOTH {
        let a = root * vec3(1., 1., d);
        let b = a + vec3(0.123, -0.04, -0.061 * d);
        shaft(s, a, b, 0.064, 0.04, INK);
        let offset = vec3(0.018, 0.001, 0.034 * d);
        shaft(s, a + offset, b + offset, 0.041, 0.031, color);
    }
}

// Bent tusks, plumes and hooks. All sections taper to finite tips so
// flat face normals remain valid when converted to shared indexed meshes.
fn barb(s: &mut Stonework, a: Vec3, bend: Vec3, b: Vec3, r: f32, color: u32) {
    shaft(s, a, bend, r, r * 0.65, color);
    shaft(s, bend, b, r * 0.67, 0.009, color);
}

#[cfg(test)]
mod tests;
