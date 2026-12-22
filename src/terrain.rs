//! Chapter one. Coordinates are local metres east and south of each trailhead.
//! The collision plan is shared by Avian, spawn validation and ranged sight lines.
mod ground;
mod scenery;

use crate::{
    character::LocalPlayer,
    court::geometry::{Stonework, polar},
    movement::Hero,
    scene::{Region, Scene},
    town::Visit,
};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::{f32::consts::TAU, sync::LazyLock};

pub fn install(app: &mut App) {
    app.add_systems(Startup, colliders)
        .add_systems(Update, (build, reveal).chain());
}

fn at(x: f32, z: f32) -> Vec3 {
    vec3(x, 0., z)
}
fn y(height: f32) -> Vec3 {
    Vec3::Y * height
}

// Main track, tea terraces, the pine/ford detour and the two southern approaches.
const MAIN: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 10.),
    vec2(-6., 24.),
    vec2(-17., 38.),
    vec2(-20., 50.),
    vec2(-14., 62.),
    vec2(0., 74.),
    vec2(15., 90.),
    vec2(8., 103.),
    vec2(-13., 117.),
    vec2(-25., 135.),
    vec2(-25., 145.),
];
const TEA: &[Vec2] = &[
    vec2(-20., 50.),
    vec2(-38., 46.),
    vec2(-61., 48.),
    vec2(-73., 56.),
    vec2(-68., 72.),
    vec2(-57., 89.),
    vec2(-34., 96.),
    vec2(-10., 94.),
    vec2(15., 90.),
];
const FORD: &[Vec2] = &[
    vec2(15., 90.),
    vec2(29., 83.),
    vec2(43., 85.),
    vec2(53., 104.),
    vec2(65., 128.),
    vec2(65., 145.),
];
const BRIDGE_EXIT: &[Vec2] = &[
    vec2(-25., 155.),
    vec2(-24., 165.),
    vec2(-8., 174.),
    vec2(5., 184.),
];
const FORD_EXIT: &[Vec2] = &[
    vec2(65., 155.),
    vec2(50., 166.),
    vec2(27., 178.),
    vec2(5., 184.),
];
const STATION: &[Vec2] = &[
    vec2(5., 184.),
    vec2(5., 199.),
    vec2(5., 220.),
    vec2(5., 240.),
];
const PASS: &[Vec2] = &[
    vec2(0., 0.),
    vec2(0., 14.),
    vec2(-6., 38.),
    vec2(22., 62.),
    vec2(-32., 84.),
    vec2(13., 108.),
    vec2(-21., 132.),
    vec2(38., 163.),
    vec2(-10., 187.),
    vec2(4., 211.),
    vec2(6., 222.),
    vec2(6., 240.),
];

pub(crate) type Route = (&'static [Vec2], f32);

pub(crate) fn routes(region: Region) -> &'static [Route] {
    if region == Region::Chama {
        &[
            (MAIN, 8.8),
            (TEA, 5.),
            (FORD, 5.),
            (BRIDGE_EXIT, 8.8),
            (FORD_EXIT, 5.),
            (STATION, 8.8),
        ]
    } else {
        &[(PASS, 8.8)]
    }
}

fn road_distance(region: Region, p: Vec2) -> f32 {
    let mut nearest = f32::INFINITY;
    for &(track, width) in routes(region) {
        for pair in track.windows(2) {
            let d = pair[1] - pair[0];
            let t = ((p - pair[0]).dot(d) / d.length_squared()).clamp(0., 1.);
            nearest = nearest.min(p.distance(pair[0] + t * d) - width * 0.5);
        }
    }
    nearest
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Water,
    Pine,
    Gold,
    Rock,
    Tea,
    Terrace,
    Steps,
    Cart,
    Shed,
    Flag,
    Wall,
    Kiln,
    Crystal,
    Horse,
    Pillar,
    Ferry,
    Reeds,
    Stone,
    Cargo,
    Arch,
}
use Kind::*;

#[derive(Clone, Copy)]
struct Lot {
    kind: Kind,
    center: Vec2,
    size: Vec2,
    height: f32,
}

impl Lot {
    fn contains(&self, p: Vec2, margin: f32) -> bool {
        (p - self.center)
            .abs()
            .cmple(self.size * 0.5 + Vec2::splat(margin))
            .all()
    }

    fn blocks_shot(&self, from: Vec2, to: Vec2) -> bool {
        if self.height < 1.15 || self.kind == Water {
            return false;
        }
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for axis in 0..2 {
            let half = self.size[axis] * 0.5;
            let a = self.center[axis] - from[axis];
            let d = to[axis] - from[axis];
            if d.abs() < 0.00001 {
                if a.abs() > half {
                    return false;
                }
            } else {
                let (u, v) = ((a - half) / d, (a + half) / d);
                lo = lo.max(u.min(v));
                hi = hi.min(u.max(v));
            }
        }
        lo <= hi
    }
}

fn landmarks(region: Region) -> Vec<Lot> {
    let mut lots = Vec::new();
    let mut add = |kind, x, z, w, d, height| {
        lots.push(Lot {
            kind,
            center: vec2(x, z),
            size: vec2(w, d),
            height,
        });
    };
    for side in [-1., 1.] {
        add(Pillar, 4.8 * side, 2., 0.62, 0.62, 3.8);
        add(Flag, 5.7 * side, 10., 0.28, 0.28, 3.);
    }
    match region {
        Region::Chama => {
            // Only the bridge and the stepping stones break the river barrier.
            for (west, east) in [(-105., -29.5), (-20.5, 62.), (68., 105.)] {
                add(Water, (west + east) * 0.5, 150., east - west, 10., 10.);
            }
            add(Cart, -14.4, 49., 2.2, 3.1, 1.8);
            add(Gold, -12.7, 47.8, 0.72, 0.72, 4.8);
            add(Stone, -25.7, 45.8, 1.5, 1.2, 0.9);
            add(Arch, -29., 42.2, 4.8, 0.66, 3.7);
            add(Cargo, -15.7, 51., 0.9, 0.9, 0.85);
            add(Cargo, -30., 136., 1.5, 1.5, 1.3);
            for i in 0..3 {
                add(
                    Tea,
                    -30. - i as f32 * 0.5,
                    51. + i as f32 * 1.9,
                    7.,
                    1.4,
                    0.8,
                );
            }
            for i in 0..3 {
                for x in [-57., -46.] {
                    add(Tea, x, 63. + i as f32 * 6., 8., 2.2, 0.8);
                }
            }
            add(Terrace, -81., 72., 9., 7., 2.1);
            add(Steps, -81., 65., 3., 7., 2.1);
            add(Shed, 22., 92., 4.8, 4., 3.);
            add(Horse, 21., 96., 1., 2.1, 1.7);
            add(Cargo, 18.5, 94., 1.5, 1.5, 1.3);
            add(Flag, -20., 141., 0.25, 0.25, 3.1);
            add(Cart, 69.5, 137., 2.2, 3.1, 1.8);
            for sign in [-1., 1.] {
                add(Shed, 5. + 17. * sign, 199., 5.5, 13., 3.7);
                for z in [186., 212.] {
                    add(Wall, 5. + 10.5 * sign, z, 12., 0.55, 1.75);
                    add(Flag, 5. + 4.7 * sign, z - 0.8, 0.28, 0.28, 3.6);
                }
                add(Horse, 5. + 3.6 * sign, 219., 1., 2.1, 1.7);
            }
            add(Shed, -4.5, 218., 7., 5., 3.3);
        }
        Region::Pine => {
            for (x, z) in [
                (-9., 16.),
                (-17., 38.),
                (35., 64.),
                (-46., 84.),
                (26., 109.),
                (4., 190.),
            ] {
                add(Kiln, x, z, 4.8, 4.8, 3.6);
            }
            for i in 0..7 {
                add(
                    Pine,
                    6.5 + i as f32 * 0.8,
                    14. + i as f32 * 3.,
                    0.63,
                    0.63,
                    5.5,
                );
            }
            add(Shed, 30., 151., 7., 4., 3.2);
        }
        Region::Reed => {
            // The channel comes alongside the road again at the raider camp.
            for (x, z, w, d) in [
                (57., 19., 96., 38.),
                (66., 60., 78., 44.),
                (76., 95., 58., 26.),
                (85., 174., 40., 132.),
            ] {
                add(Water, x, z, w, d, 10.);
            }
            for (x, z) in [(11., 13.), (28.8, 60.), (68., 160.)] {
                add(Ferry, x, z, 2.4, 6.4, 0.);
            }
            for z in [4., 7.5, 18., 21.5, 25., 28.5, 32., 35.5] {
                add(Reeds, 9.94, z, 1., 2., 0.);
            }
            for z in [43., 46., 49., 52., 55., 65., 68., 71., 74., 77., 80.] {
                add(Reeds, 26.6, z, 0.8, 1.2, 0.8);
            }
            add(Shed, -10., 20., 6., 5., 3.);
            add(Shed, 17., 45., 5., 5., 3.);
        }
        Region::Gorge => {
            for (x, z) in [
                (-7., 12.),
                (9., 18.),
                (-18., 35.),
                (34., 58.),
                (-44., 82.),
                (24., 108.),
                (-31., 134.),
                (49., 163.),
                (-22., 184.),
            ] {
                add(Crystal, x, z, 2.8, 2.8, 4.8);
            }
            for side in [-1., 1.] {
                for i in 0..5 {
                    add(Pillar, 6. + side * 11., 207. + i as f32 * 6., 1.2, 1.2, 5.);
                }
            }
        }
    }
    // A reproducible woodland layout shared by graphics and headless worlds.
    // Keep adjoining clearings and the forks themselves open for combat.
    let mut seed = 19421_u32;
    let mut rand = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.
    };
    for row in 0..22 {
        for col in 0..19 {
            let center = vec2(
                -99. + col as f32 * 11. + rand() * 6.,
                2. + row as f32 * 11. + rand() * 6.,
            );
            if road_distance(region, center) < 3.6
                || lots.iter().any(|p| p.contains(center, 3.5))
                || region == Region::Chama
                    && ((center.y - 150.).abs() < 10.
                        || (center - vec2(5., 201.)).abs().cmplt(vec2(21., 26.)).all())
            {
                continue;
            }
            let r = rand();
            let (kind, span, height) = match region {
                Region::Pine if r < 0.82 => (Pine, 0.65, 4. + rand() * 3.),
                Region::Reed if r < 0.55 => (Reeds, 1.7, 0.85),
                Region::Gorge if r < 0.64 => (Rock, 3.4, 4. + rand() * 4.),
                _ if r < 0.4 => (Rock, 2.8, 1.1 + rand() * 2.),
                _ if r > 0.88 => (Gold, 0.52, 4.2 + rand()),
                _ => (Pine, 0.62, 3.8 + rand() * 2.3),
            };
            lots.push(Lot {
                kind,
                center,
                size: Vec2::splat(span),
                height,
            });
        }
    }
    lots
}

impl Region {
    fn lots(self) -> &'static [Lot] {
        static LAYOUTS: LazyLock<[(Region, Vec<Lot>); 4]> =
            LazyLock::new(|| Region::ALL.map(|region| (region, landmarks(region))));
        &LAYOUTS.iter().find(|(r, _)| *r == self).unwrap().1
    }

    pub fn walkable(self, local: Vec2) -> bool {
        local.x.abs() <= 104.5
            && (0.5..=239.5).contains(&local.y)
            && !self.lots().iter().any(|p| p.contains(local, 0.5))
    }

    pub fn clear_line(self, from: Vec2, to: Vec2) -> bool {
        !self.lots().iter().any(|p| p.blocks_shot(from, to))
    }
}

pub fn colliders(mut cmd: Commands) {
    for region in Region::ALL {
        let mut parts = vec![(
            vec3(0., -0.5, 120.),
            Quat::IDENTITY,
            Collider::cuboid(210., 1., 240.),
        )];
        for sign in [-1., 1.] {
            parts.push((
                vec3(sign * 105.5, 4., 120.),
                Quat::IDENTITY,
                Collider::cuboid(1., 10., 242.),
            ));
            parts.push((
                vec3(0., 4., 120. + sign * 120.5),
                Quat::IDENTITY,
                Collider::cuboid(210., 10., 1.),
            ));
        }
        for l in region.lots().iter().filter(|l| l.height > 0.) {
            let p = at(l.center.x, l.center.y) + y(l.height * 0.5);
            let (w, d) = (l.size.x, l.size.y);
            if l.kind == Steps {
                // A continuous incline under the stair treads allows ordinary walking.
                let rot = Quat::from_rotation_x(-(l.height / d).atan());
                parts.push((
                    p - rot * y(0.1),
                    rot,
                    Collider::cuboid(w, 0.2, d.hypot(l.height)),
                ));
            } else {
                parts.push((p, Quat::IDENTITY, Collider::cuboid(w, l.height, d)));
            }
        }
        cmd.spawn((
            RigidBody::Static,
            Collider::compound(parts),
            Transform::from_translation(region.origin()),
        ));
    }
}

#[derive(Component)]
struct Cover {
    region: Region,
    center: Vec3,
    half: Vec3,
}

#[derive(Resource)]
struct Paint {
    matte: Handle<StandardMaterial>,
    ghost: Handle<StandardMaterial>,
}

fn build(
    mut cmd: Commands,
    visit: Single<&Visit, With<LocalPlayer>>,
    mut loaded: Local<Vec<Region>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    paint: Option<Res<Paint>>,
) {
    let Scene::Field(region) = visit.scene else {
        return;
    };
    if loaded.contains(&region) {
        return;
    }
    loaded.push(region);
    let matte = if let Some(paint) = paint {
        paint.matte.clone()
    } else {
        let base = StandardMaterial {
            perceptual_roughness: 0.94,
            reflectance: 0.15,
            ..default()
        };
        let matte = materials.add(base.clone());
        let ghost = materials.add(StandardMaterial {
            base_color: Color::srgba(1., 1., 1., 0.055),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..base
        });
        cmd.insert_resource(Paint {
            matte: matte.clone(),
            ghost,
        });
        matte
    };
    let mut land = Stonework::default();
    ground::draw(&mut land, region);
    for &lot in region.lots() {
        if lot.height < 1.2 || lot.kind == Water || lot.kind == Steps || lot.kind == Terrace {
            scenery::draw(&mut land, lot, region);
            continue;
        }
        let mut model = Stonework::default();
        scenery::draw(&mut model, lot, region);
        let width = if matches!(lot.kind, Pine | Gold) {
            lot.height * 0.84
        } else {
            lot.size.x
        };
        let center = vec3(lot.center.x, lot.height * 0.5, lot.center.y);
        let half = vec3(width, lot.height, lot.size.y.max(width * 0.5)) * 0.5;
        cmd.spawn((
            Mesh3d(meshes.add(model.finish())),
            MeshMaterial3d(matte.clone()),
            Transform::from_translation(region.origin()),
            Cover {
                region,
                center,
                half,
            },
        ));
    }
    for mesh in land.spatial_batches(30.) {
        cmd.spawn((
            Mesh3d(meshes.add(mesh.finish())),
            MeshMaterial3d(matte.clone()),
            Transform::from_translation(region.origin()),
        ));
    }
}

fn reveal(
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    paint: Option<Res<Paint>>,
    mut cmd: Commands,
    mut q: Query<(Entity, &Cover, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let (hero, visit) = player.into_inner();
    let (Some(paint), Scene::Field(region)) = (paint, visit.scene) else {
        return;
    };
    let p = hero.feet(1.) - region.origin();
    let slope = visit.camera_mode().pitch().tan();
    for (entity, cover, mut mat) in &mut q {
        if cover.region != region {
            continue;
        }
        let d = cover.center - p;
        let near = (d.z - cover.half.z).max(0.);
        let fade = !visit.map
            && d.x.abs() < cover.half.x + 0.55
            && d.z + cover.half.z > 0.
            && near * slope < d.y + cover.half.y + 0.25;
        let target = if fade { &paint.ghost } else { &paint.matte };
        if mat.0 != *target {
            mat.0 = target.clone();
            if fade {
                cmd.entity(entity).insert(bevy::light::NotShadowCaster);
            } else {
                cmd.entity(entity).remove::<bevy::light::NotShadowCaster>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        character::{Character, CharacterId, WeaponId},
        input::{Actions, InputQueue, PlayerCommand},
    };

    #[test]
    fn avian_capsules_walk_over_both_crossings_and_up_the_tea_steps() {
        let mut app = crate::tests::simulation();
        app.add_systems(Startup, colliders);
        // Keep the arena empty to isolate static geometry from enemy pushes.
        let runners = [
            (1, -25., 143.),
            (2, 65., 143.),
            (3, 0., 143.),
            (4, -81., 60.),
        ]
        .map(|(id, x, z)| {
            let actor = CharacterId(id);
            let entity = app
                .world_mut()
                .spawn((
                    Character::swordsman(actor, "行者", WeaponId(id)),
                    Hero::field(Region::Chama, vec2(x, z)),
                ))
                .id();
            app.world_mut()
                .resource_mut::<InputQueue>()
                .submit(PlayerCommand {
                    actor,
                    sequence: 1,
                    actions: Actions {
                        direction: Vec2::Y,
                        ..default()
                    },
                });
            entity
        });
        app.finish();
        app.cleanup();
        for _ in 0..170 {
            app.update();
        }
        let [bridge, ford, channel, steps] = runners.map(|entity| {
            app.world().get::<Hero>(entity).unwrap().feet(1.) - Region::Chama.origin()
        });
        assert!(bridge.z > 155. && ford.z > 155., "{bridge:?} {ford:?}");
        assert!((144.5..145.).contains(&channel.z), "{channel:?}");
        assert!(steps.z > 68.5 && (steps.y - 2.1).abs() < 0.03, "{steps:?}");
    }

    #[test]
    fn marked_routes_clear_the_capsule_and_cross_the_stream_only_at_openings() {
        for region in Region::ALL {
            assert!(region.walkable(region.entry()));
            for &(path, _) in routes(region) {
                for pair in path.windows(2) {
                    let len = (pair[1] - pair[0]).length().ceil() as usize;
                    for i in 0..=len {
                        let p = pair[0].lerp(pair[1], i as f32 / len as f32);
                        if (1.0..=239.).contains(&p.y) {
                            assert!(region.walkable(p), "{region:?} {p:?}");
                        }
                    }
                }
            }
        }
        let south = Region::Chama;
        for z in 145..=155 {
            assert!(south.walkable(vec2(-25., z as f32)));
            assert!(south.walkable(vec2(65., z as f32)));
            assert!(!south.walkable(vec2(0., z as f32)));
        }
        assert!(!south.clear_line(vec2(-17., 49.), vec2(-10., 49.)));
        assert!(south.clear_line(vec2(-24., 49.), vec2(-18., 49.)));
    }
}
