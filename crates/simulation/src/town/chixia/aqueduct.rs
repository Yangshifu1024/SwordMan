//! Chixia's canal uses fixed banks and collision throughout the story.
//! Only the visible water level follows the local character's quest ledger.
use super::*;
#[cfg(not(headless))]
use crate::{
    character::LocalPlayer,
    quests::Quests,
    scene::Scene,
    town::{Visit, occlusion::Finishes},
};

#[derive(Component, Clone, Copy)]
enum WaterLayer {
    Surface,
    Foam,
}

#[cfg(not(headless))]
pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, build).add_systems(
        PostUpdate,
        flow.before(TransformSystems::Propagate)
            .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
    );
}

#[cfg(not(headless))]
fn build(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, finishes: Res<Finishes>) {
    let scene = Scene::Chixia;
    for (layer, s) in [(WaterLayer::Surface, surface()), (WaterLayer::Foam, foam())] {
        cmd.spawn((
            layer,
            Mesh3d(meshes.add(s.finish())),
            MeshMaterial3d(finishes.solid(scene).clone()),
            Transform::from_translation(scene.origin()),
            Visibility::Hidden,
        ));
    }
}

#[cfg(not(headless))]
fn flow(
    time: Res<Time>,
    local: Query<(&Visit, &Quests), With<LocalPlayer>>,
    mut layers: Query<(&WaterLayer, &mut Visibility, &mut Transform)>,
) {
    let filled = local
        .single()
        .is_ok_and(|(visit, quests)| visit.scene == Scene::Chixia && quests.water_restored());
    for (layer, mut visible, mut tr) in &mut layers {
        visible.set_if_neq(if filled {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if filled && matches!(layer, WaterLayer::Foam) {
            tr.translation.z = Scene::Chixia.origin().z + 0.45 * (time.elapsed_secs() * 1.15).sin();
        }
    }
}

pub(super) fn riverbed(s: &mut Stonework) {
    // An intermittent trickle still reaches the gauge at the north wall.
    // The silty centre line and dark tide marks continue under the bridges.
    slab(s, at(28., 2.) - y(0.684), 12., 168., 0x985c37);
    let mut last = [Vec3::ZERO; 7];
    for i in 0..=84 {
        let z = -82. + i as f32 * 2.;
        let bend = 0.81 * (z * 0.21).sin() + 0.51 * (z * 0.37).cos();
        let row = [-6.0_f32, -4.3, -1.82, 0., 2.16, 4.62, 6.].map(|x| {
            let k = 1. - x.abs() / 6.;
            vec3(
                28. + x + (bend + s.random() * 0.49) * k,
                -0.52 - 0.14 * k,
                z,
            )
        });
        if i > 0 {
            for (j, shade) in [0x966747, 0xb0794f, 0x81513c, 0x88543a, 0xb1774c, 0x926449]
                .into_iter()
                .enumerate()
            {
                s.quad([last[j], row[j], row[j + 1], last[j + 1]], 1., shade);
            }
        }
        last = row;
        for j in 0..10 {
            let x = 22.4 + s.random() * 11.2;
            let bed = -0.52 - 0.14 * (1. - (x - 28.).abs() / 6.);
            let p = vec3(x, bed + 0.012, z + s.random() * 1.94);
            if j < 3 {
                let r = 0.12 + s.random() * 0.27;
                s.crown(p, r, [0x70452e, 0x916247, 0xc39769]);
            } else {
                let d = polar(s.random() * TAU) * (0.24 + s.random() * 0.67);
                let n = at(d.z, -d.x);
                for side in [-1., 1.] {
                    s.up([p + d * side, p - n * 0.053, p + n * 0.053], 0x683b2f);
                    s.up(
                        [p + d * 0.38, p + d * 0.43, p + d * 0.6 + n * 0.31 * side],
                        0x713e2e,
                    );
                }
            }
        }
    }
    for i in 0..16 {
        let z = -55. + i as f32;
        let p = at(28. + 0.74 * (z * 0.2).sin(), z) - y(0.597);
        let r = 0.76 + (1. - i as f32 / 16.);
        s.taper(
            p - y(0.055),
            p,
            r * 1.1,
            r,
            8,
            if i % 3 == 0 { 0x3b7770 } else { 0x33706d },
        );
    }
    for side in [-1., 1.] {
        for i in 0..36 {
            let p = vec3(
                28. + side * (4.1 + s.random()),
                -0.54,
                -53. + i as f32 * 3.15,
            );
            if !water(p.xz()) {
                continue;
            }
            for j in 0..7 {
                let d = polar(j as f32 * 2.4) * 0.29;
                let blade = at(-d.z, d.x) * 0.16;
                let tip = p + d * 1.36 + y(0.28 + 0.33 * s.random());
                s.up(
                    [p + d - blade, p + d + blade, tip],
                    if j % 2 == 0 { 0xac913e } else { 0x867a3b },
                );
            }
        }
    }
}

fn surface() -> Stonework {
    let mut s = Stonework::default();
    let mut last = [Vec3::ZERO; 7];
    for i in 0..=84 {
        let z = -82. + 2. * i as f32;
        let row = [-6.0_f32, -4.65, -3.11, 0., 3.15, 4.67, 6.].map(|x| {
            let drift = (1. - x.abs() / 6.) * 0.67 * (z * 0.33 + x).cos();
            vec3(28. + x + drift, -0.22, z)
        });
        if i > 0 {
            for (j, c) in [0x529c91, 0x348987, WATER, 0x27787d, 0x30898c, 0x5caa92]
                .into_iter()
                .enumerate()
            {
                s.quad([last[j], row[j], row[j + 1], last[j + 1]], 1., c);
            }
        }
        last = row;
    }
    let well = at(WELL.x, WELL.y) + y(1.036);
    s.taper(well - y(0.01), well, 1.24, 1.24, 10, WATER);
    s.ring(well + y(0.01), 0.66, 0.069, 16, 0x7bc3ba);
    s.ring(well + y(0.01), 0.27, 0.037, 12, 0x9bd9c5);
    s
}

fn foam() -> Stonework {
    let mut s = Stonework::default();
    for i in 0..475 {
        let p = vec3(22.61 + 10.78 * s.random(), -0.206, -59. + 123. * s.random());
        let len = 0.36 + s.random() * 1.4;
        let w = at(0.041 + 0.069 * s.random(), 0.);
        let tip = p + at(0.086, len);
        let q = p.lerp(tip, 0.28);
        let c = if i % 4 == 0 { 0x9ad6c5 } else { 0x4eaaa6 };
        s.up([q - w, q + w, p], c);
        s.up([q - w, q + w, tip], c);
    }
    s
}

#[cfg(all(test, not(headless)))]
mod tests {
    use super::*;
    use crate::{
        inventory::Bag,
        progression::Progress,
        quests::Quest,
        scene::{City, Region},
        wild::Kind,
    };
    #[test]
    fn running_water_depends_on_the_current_city_and_saved_hand_in() {
        let mut app = App::new();
        app.init_resource::<Time>().add_systems(Update, flow);
        let id = app
            .world_mut()
            .spawn((LocalPlayer, Visit::in_city(City::Chixia), Quests::default()))
            .id();
        let layers = [WaterLayer::Surface, WaterLayer::Foam].map(|layer| {
            app.world_mut()
                .spawn((layer, Visibility::Inherited, Transform::default()))
                .id()
        });
        let check = |app: &mut App, expected| {
            app.update();
            for entity in layers {
                assert_eq!(
                    app.world().get::<Visibility>(entity).copied(),
                    Some(expected)
                );
            }
        };
        check(&mut app, Visibility::Hidden);
        let mut p = Progress {
            level: 95,
            ..default()
        };
        let mut bag = Bag::default();
        let city = City::Chixia;
        let mut q = Quests::default();
        q.refresh_at(city, p.level);
        for (quest, region, kind) in [
            (Quest::Letter, Region::Canyon, Kind::CliffBlade),
            (Quest::Cart, Region::Canyon, Kind::CliffBlade),
            (Quest::WaterMap, Region::Canyon, Kind::CliffDart),
            (Quest::Oasis, Region::Dunes, Kind::Blowgun),
            (Quest::Sluice, Region::Sun, Kind::BronzeGuard),
            (Quest::Sun, Region::Sun, Kind::SunLord),
        ] {
            let d = quest.details();
            if quest != Quest::Letter {
                for _ in 0..d.target {
                    q.kill(region, kind);
                }
            }
            app.world_mut().entity_mut(id).insert(q.clone());
            check(&mut app, Visibility::Hidden);
            q.deliver_at(city, quest, d.npc, &mut p, &mut bag).unwrap();
        }
        let reloaded: Quests = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
        app.world_mut().entity_mut(id).insert(reloaded);
        check(&mut app, Visibility::Inherited);
        app.world_mut().entity_mut(id).insert(Visit::start());
        check(&mut app, Visibility::Hidden);
        app.world_mut().entity_mut(id).insert(Visit::in_city(city));
        check(&mut app, Visibility::Inherited);
        app.world_mut().entity_mut(id).insert(Quests::default());
        check(&mut app, Visibility::Hidden);
    }
}
