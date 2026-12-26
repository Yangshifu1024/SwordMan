#[derive(Component)]
struct Signal(Quest);
pub(crate) fn install(app: &mut App) {
    app.add_systems(Startup, build_signals)
        .add_systems(Update, light_signals);
}

fn build_signals(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    finishes: Res<super::occlusion::Finishes>,
) {
    let scene = crate::scene::Scene::Beiming;
    let mut show = |quest, offset: Vec3, s: Stonework| {
        cmd.spawn((
            Signal(quest),
            Mesh3d(meshes.add(s.finish())),
            MeshMaterial3d(finishes.solid(scene).clone()),
            Transform::from_translation(scene.origin() + offset),
            Visibility::Hidden,
        ));
    };
    let mut lamp = Stonework::default();
    lamp.block(y(1.33), vec3(0.12, 2.65, 0.12), WOOD);
    lamp.block(vec3(0.41, 2.64, 0.), vec3(0.96, 0.12, 0.14), BRASS);
    buildings::lamp(&mut lamp, vec3(0.8, 1.62, 0.), 1.13);
    show(Quest::SnowTracks, vec3(-43.58, 1.04, 38.), lamp);

    let mut seal = Stonework::default();
    seal.block(y(0.74), vec3(1.35, 1.48, 0.15), INK);
    seal.block(vec3(0., 0.74, 0.114), vec3(0.068, 1.19, 0.089), BRASS);
    for side in [-1., 1.] {
        for i in 0..3 {
            let base = vec3(0., 0.169 + i as f32 * 0.29, 0.157);
            seal.quad(
                [
                    base,
                    base + vec3(side * 0.44, 0.34, 0.),
                    base + vec3(side * 0.44, 0.53, 0.),
                    base + y(0.164),
                ],
                side,
                BRASS,
            );
        }
    }
    show(Quest::MirrorSeal, vec3(47.31, 1.04, 38.83), seal);

    let mut flags = Stonework::default();
    for side in [-1., 1.] {
        let pole = at(side * 2.81, 0.);
        flags.block(pole + y(1.53), vec3(0.12, 3.06, 0.12), INK);
        flags.block(pole + y(3.17), vec3(0.193, 0.193, 0.193), BRASS);
        for (i, w) in [1.11, 0.94, 0.77, 0.59, 0.4].into_iter().enumerate() {
            let p = pole + vec3(-side * w * 0.5, 2.89 - i as f32 * 0.257, 0.);
            flags.block(p, vec3(w, 0.259, 0.087), if i == 1 { BRASS } else { RED });
        }
    }
    show(Quest::Beacons, vec3(0., 5.79, -48.82), flags);
    for x in [-9., 9.] {
        let mut s = Stonework::default();
        for i in 0..8 {
            let d = polar(i as f32 * 2.4);
            s.taper(
                d * 0.87,
                d * 0.36 + y(2.8 + (i % 3) as f32),
                0.66,
                0.027,
                6,
                if i % 2 == 0 { 0xff5211 } else { 0xffb126 },
            );
        }
        show(Quest::NorthernFire, vec3(x, 10.2, -50.), s);
    }
}

fn light_signals(
    time: Res<Time>,
    actor: Query<(&super::Visit, &crate::quests::Quests), With<crate::character::LocalPlayer>>,
    mut lights: Query<(&Signal, &mut Transform, &mut Visibility)>,
) {
    let current = actor
        .single()
        .ok()
        .filter(|(v, _)| v.scene == crate::scene::Scene::Beiming);
    for (signal, mut tr, mut vis) in &mut lights {
        let lit = current.is_some_and(|(_, q)| {
            q.stage(signal.0, signal.0.details().level) == crate::quests::Stage::Done
        });
        vis.set_if_neq(if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if lit && signal.0 == Quest::NorthernFire {
            tr.scale.y = 0.96 + 0.17 * (time.elapsed_secs() * 7. + tr.translation.x).sin();
        }
    }
}
