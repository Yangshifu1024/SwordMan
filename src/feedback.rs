//! One transparent batch for reach cues, enemy warnings and combat effects.
//! Every sword trail sample comes from the animated two-handed grip.
use crate::{
    character::LocalPlayer,
    combat::Strike,
    court,
    movement::Hero,
    scene::{Arenas, Scene},
    town::Visit,
};
use bevy::{
    camera::visibility::{NoFrustumCulling, VisibilitySystems},
    light::NotShadowCaster,
    mesh::PrimitiveTopology,
    prelude::*,
};

pub struct Feedback;
impl Plugin for Feedback {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn).add_systems(
            PostUpdate,
            draw.after(TransformSystems::Propagate)
                .before(VisibilitySystems::CheckVisibility),
        );
    }
}

#[derive(Component)]
pub struct Grip;
#[derive(Component, Default)]
struct Trail {
    attack: Option<(Scene, u64, Strike)>,
    face: Vec2,
    samples: Vec<(u64, Vec3, Vec3)>,
}

fn spawn(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    cmd.spawn((
        Trail::default(),
        NotShadowCaster,
        NoFrustumCulling,
        Visibility::Hidden,
        // A hidden degenerate triangle keeps the mesh valid before the first attack.
        Mesh3d(
            meshes.add(
                Mesh::new(PrimitiveTopology::TriangleList, default())
                    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![Vec3::ZERO; 3])
                    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![Vec3::Y; 3])
                    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0_f32; 4]; 3]),
            ),
        ),
        MeshMaterial3d(mats.add(StandardMaterial {
            unlit: true,
            cull_mode: None,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
    ));
}

type Tint = [f32; 4];
const GOLD: Tint = [1., 0.66, 0.11, 1.];
const CYAN: Tint = [0.1, 0.94, 1., 1.];
const RED: Tint = [1., 0.035, 0.045, 1.];
const ORANGE: Tint = [1., 0.32, 0.024, 1.];
const WHITE: Tint = [1., 0.99, 0.82, 1.];

fn fade(mut c: Tint, alpha: f32) -> Tint {
    c[3] *= alpha;
    c
}
fn flat(xz: Vec2) -> Vec3 {
    vec3(xz.x, 0., xz.y)
}

#[derive(Default)]
struct Paint {
    up: Vec3,
    positions: Vec<Vec3>,
    colors: Vec<Tint>,
}
impl Paint {
    // The guard turns slightly sideways on the camera axis. Bank away from
    // that shoulder so even the longest blade leaves both wings visible.
    fn swallow(&mut self, feet: Vec3, face: Vec2, ticks: u16, landing: u8, detail: bool) {
        let t = ticks.saturating_sub(1) as f32;
        let arrival = landing as f32 / 42.;
        let k = if landing > 0 {
            1.
        } else {
            (t / 244.).clamp(0., 1.)
        };
        let lift = k * k * (3. - 2. * k);
        let size = if landing > 0 {
            arrival
        } else {
            (t / 22.).min(1.)
        };
        let wing = (t / 10.).sin();
        let bank = if face.x - face.y * 0.3 > 0. { -1. } else { 1. };
        let arc = lift * (1.06 + 0.66 * (1. - lift));
        let p = feet
            + vec3(
                bank * arc,
                0.28 + 2.67 * lift + 0.07 * wing,
                0.13 - 0.52 * lift,
            );
        let size = size * (1. + 0.19 * lift);
        let y = self.up * size;
        let jade = [0.07, 0.88, 0.71, 0.97];
        for side in [-1., 1.] {
            let x = Vec3::X * side * size;
            let root =
                p + Vec3::X * side * ((1. - lift) * 0.78 + (1. - lift) * (t / 34.).sin() * 0.24);
            let middle = root + x * 0.26 + y * 0.08;
            let tip = root + x * (0.39 + lift * 0.27) + y * (0.39 - 0.24 * lift + wing * 0.19);
            let tail = root + x * 0.19 - y * 0.38;
            self.tri([root, middle, tip], jade);
            self.tri([root - y * 0.12, root, tip], fade(CYAN, 0.73));
            self.tri([root - y * 0.12, root, tail], jade);
            self.tri([root, root + y * 0.21, root + x * 0.082], WHITE);
            if t >= 252. && detail {
                self.tri(
                    [tail, tail + x * 0.04, tail - y * ((t - 252.) / 80.)],
                    fade(GOLD, 0.78),
                );
            }
        }
    }
    fn tri(&mut self, p: [Vec3; 3], tint: Tint) {
        self.positions.extend(p);
        self.colors.extend([tint; 3]);
    }
    fn quad(&mut self, [a, b, c, d]: [Vec3; 4], tint: Tint) {
        self.tri([a, b, c], tint);
        self.tri([a, c, d], tint);
    }
    fn arc(&mut self, p: Vec3, dir: Vec2, degrees: f32, outer: f32, inner: f32, tint: Tint) {
        let steps = (degrees / 6.).ceil() as usize;
        let axis = |i: usize| {
            flat(
                Vec2::from_angle((i as f32 / steps as f32 - 0.5) * degrees.to_radians())
                    .rotate(dir),
            )
        };
        for i in 0..steps {
            let (a, b) = (axis(i), axis(i + 1));
            self.quad(
                [p + a * inner, p + a * outer, p + b * outer, p + b * inner],
                tint,
            );
        }
    }
    fn bar(&mut self, mid: Vec3, width: f32, height: f32, tint: Tint) {
        let side = Vec3::X * width * 0.5;
        let vertical = self.up * height * 0.5;
        self.quad(
            [
                mid - side - vertical,
                mid - side + vertical,
                mid + side + vertical,
                mid + side - vertical,
            ],
            tint,
        );
    }
    fn spark(&mut self, p: Vec3, t: f32, tint: Tint) {
        for i in 0..10 {
            let (sn, cs) = (i as f32 * 2.4).sin_cos();
            let dir = Vec3::X * cs + self.up * sn;
            let tangent = (Vec3::X * sn - self.up * cs) * 0.056 * (1. - t);
            let scale = if i % 2 == 0 { 1. } else { 0.61 };
            let tip = p + dir * scale * (0.68 + 0.36 * t);
            let base = p + dir * scale * (0.14 + 0.88 * t);
            self.tri(
                [base + tangent, tip, base - tangent],
                fade(if i % 3 == 0 { WHITE } else { tint }, 1. - t),
            );
        }
    }
    fn sword(
        &mut self,
        hero: &Hero,
        scene: Scene,
        feet: Vec3,
        trail: &mut Trail,
        grip: Option<&GlobalTransform>,
        progress: &crate::progression::Progress,
    ) {
        let c = &hero.combat;
        // Travel and repeated cuts can keep both the same clip and facing.
        let attack = c.swing.as_ref().map(|a| (scene, a.started_at, a.kind));
        if attack != trail.attack || c.face != trail.face || c.tick == 0 {
            trail.samples.clear();
            trail.face = c.face;
            trail.attack = attack;
        }
        let Some(a) = &c.swing else {
            return;
        };
        let d = a.kind.data();
        let f = a.frame();
        let tint = if a.kind.strong() { GOLD } else { CYAN };
        if a.kind != Strike::Plunge && f < d.end + 4 {
            let reach = a.skill.reach;
            let live = (d.start..d.end).contains(&f);
            let intensity = if f < d.start {
                0.34
            } else if live {
                1.
            } else {
                (d.end + 4 - f) as f32 / 5.
            };
            let p = feet + Vec3::Y * 0.052;
            self.arc(
                p,
                c.face,
                a.skill.degrees,
                reach,
                0.,
                fade(tint, 0.13 * intensity),
            );
            self.arc(
                p,
                c.face,
                a.skill.degrees,
                reach,
                reach - if live { 0.079 } else { 0.034 },
                fade(tint, intensity),
            );
            if live {
                self.arc(
                    p + Vec3::Y * 0.04,
                    c.face,
                    a.skill.degrees - 8.,
                    reach - 0.12,
                    reach - 0.155,
                    fade(WHITE, 0.92),
                );
            }
        }
        let Some(grip) = grip else {
            return;
        };
        let tip = crate::outfit::tip(progress.look());
        let begin = if a.kind == Strike::Plunge {
            7
        } else {
            d.start.saturating_sub(3)
        };
        if f < begin || f >= d.end + 6 {
            return;
        }
        trail
            .samples
            .retain(|(t, _, _)| *t <= c.tick && c.tick - *t <= 6);
        if trail.samples.last().is_none_or(|(t, _, _)| *t != c.tick) {
            trail.samples.push((
                c.tick,
                grip.translation(),
                grip.affine().transform_vector3(Vec3::X).normalize_or_zero(),
            ));
        }
        for (i, pair) in trail.samples.windows(2).enumerate() {
            let [(_, p, u), (_, q, v)] = [pair[0], pair[1]];
            let opacity = (i + 1) as f32 / trail.samples.len() as f32
                * (1. - f.saturating_sub(d.end) as f32 / 6.);
            let turn = Quat::from_rotation_arc(u, v);
            let edge = |t: f32| {
                let origin = p.lerp(q, t);
                let dir = Quat::IDENTITY.slerp(turn, t) * u;
                [
                    origin + dir * 0.72,
                    origin + dir * (tip - 0.07),
                    origin + dir * (tip + 0.01),
                ]
            };
            for k in 0..4 {
                let [a, b, c] = edge(k as f32 / 4.);
                let [x, y, z] = edge((k + 1) as f32 / 4.);
                self.quad([a, b, y, x], fade(tint, opacity * 0.58));
                self.quad([b, c, z, y], fade(WHITE, opacity));
                if progress.glow() == 20 {
                    self.quad(
                        [
                            a.lerp(b, 0.81),
                            a.lerp(b, 0.85),
                            x.lerp(y, 0.85),
                            x.lerp(y, 0.81),
                        ],
                        fade(GOLD, opacity),
                    );
                }
            }
        }
    }
}

fn draw(
    player: Single<
        (
            &Hero,
            &Visit,
            &crate::loot::Journal,
            &crate::progression::Progress,
        ),
        With<LocalPlayer>,
    >,
    prefs: Res<crate::settings::Settings>,
    arenas: Res<Arenas>,
    time: Res<Time<Fixed>>,
    grips: Query<&GlobalTransform, With<Grip>>,
    batch: Single<(&Mesh3d, &mut Visibility, &mut Trail)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (mesh, mut vis, mut trail) = batch.into_inner();
    let (hero, visit, journal, progress) = player.into_inner();
    let arena = arenas.get(visit.scene);
    let c = &hero.combat;
    let alpha = if c.stop > 0 {
        1.
    } else {
        time.overstep_fraction()
    };
    let feet = hero.feet(alpha);
    let pitch = visit.camera_mode().pitch();
    let up = vec3(0., pitch.cos(), -pitch.sin());
    let mut brush = Paint { up, ..default() };
    for m in arena
        .mobs
        .iter()
        .filter(|m| m.pos.distance_squared(feet) < 19. * 19.)
    {
        let p = m.previous.lerp(m.pos, alpha);
        if m.hp > 0 {
            let floor = match visit.scene {
                Scene::Field(region) => crate::terrain::height(region, (p - region.origin()).xz()),
                _ => court::height(p.xz()),
            };
            let center = p.with_y(floor + 0.04);
            brush.arc(
                center,
                Vec2::X,
                360.,
                0.4 * m.scale(),
                0.,
                [0.02, 0.01, 0.06, 0.44],
            );
            if m.kind == crate::wild::Kind::Boss {
                let tone = match m.boss_phase() {
                    1 => GOLD,
                    2 => CYAN,
                    _ => [0.92, 0.36, 1., 1.],
                };
                let jewel = p + flat(m.face) * 0.65 + Vec3::Y * 1.22;
                let a = Vec3::X * 0.13;
                let b = up * 0.185;
                brush.quad([jewel - b, jewel - a, jewel + b, jewel + a], tone);
                for i in 0..m.boss_phase() {
                    let axis = Vec2::from_angle(i as f32 * 2.094 + time.elapsed_secs() * 0.72);
                    brush.arc(center, axis, 72., 1.04, 0.99, fade(tone, 0.87));
                }
            }
            if m.windup > 0 || m.slash > 0 {
                let t = 1. - m.windup as f32 / m.charge() as f32;
                let r = m.reach();
                let col = if m.slash > 0 { ORANGE } else { RED };
                if let Some(core) = m.safe_core() {
                    // A safe disc remains visibly open even on low quality.
                    brush.arc(center, m.face, 360., r, core, fade(col, 0.19));
                    brush.arc(
                        center,
                        m.face,
                        360.,
                        core + (r - core) * t,
                        core,
                        fade(col, 0.35),
                    );
                    brush.arc(center, m.face, 360., core + 0.078, core, CYAN);
                    brush.arc(center, m.face, 360., r, r - 0.075, ORANGE);
                    let front = core + (r - core) * t;
                    brush.arc(
                        center + Vec3::Y * 0.083,
                        m.face,
                        360.,
                        front,
                        (front - 0.12).max(core),
                        fade(ORANGE, 0.91),
                    );
                    if m.slash > 0 {
                        let h = m.slash as f32 * 0.048;
                        brush.arc(
                            center + Vec3::Y * h,
                            m.face,
                            360.,
                            r,
                            r - 0.32,
                            fade(CYAN, h * 1.7),
                        );
                    }
                } else if let Some(width) = m.line_width() {
                    let tangent = flat(m.face.perp()) * width;
                    let line = flat(m.face) * r;
                    let a = center - tangent;
                    let b = center + tangent;
                    brush.quad([a, b, b + line, a + line], fade(col, 0.22));
                    brush.quad([a, b, b + line * t, a + line * t], fade(col, 0.56));
                    for side in [-1., 1.] {
                        let c = center + tangent * side;
                        brush.quad(
                            [
                                c,
                                c + line,
                                c + line - tangent * (0.09 * side),
                                c - tangent * (0.09 * side),
                            ],
                            ORANGE,
                        );
                    }
                    if m.slash > 0 {
                        let bolt = center + line * (1. - m.slash as f32 / 10.) + Vec3::Y * 0.9;
                        brush.tri(
                            [
                                bolt,
                                bolt - flat(m.face) * 0.62 - tangent * 0.16,
                                bolt - flat(m.face) * 0.62 + tangent * 0.16,
                            ],
                            GOLD,
                        );
                    }
                } else {
                    brush.arc(center, m.face, m.threat(), r, 0., fade(col, 0.2));
                    brush.arc(center, m.face, m.threat(), r * t, 0., fade(col, 0.36));
                    brush.arc(center, m.face, m.threat(), r, r - 0.055, ORANGE);
                    if m.slash > 0 {
                        brush.arc(
                            p + Vec3::Y * 0.67,
                            m.face,
                            m.threat(),
                            r,
                            r - 0.18,
                            fade(ORANGE, m.slash as f32 / 10.),
                        );
                    }
                }
            }
        }
        if m.flash > 0 {
            brush.spark(
                p + Vec3::Y * 1.16 + Vec3::Z * 0.4,
                1. - m.flash as f32 / 10.,
                GOLD,
            );
        }
        if m.hp == 0 && m.fallen > 0 {
            brush.spark(p + Vec3::Y * 0.83, 1. - m.fallen as f32 / 20., RED);
        }
    }
    if hero.recall.ticks > 0 || hero.recall.landing > 0 {
        brush.swallow(
            feet,
            hero.combat.face,
            hero.recall.ticks,
            hero.recall.landing,
            prefs.quality.shadows != crate::settings::Shadows::Off,
        );
    }
    for drop in journal
        .drops
        .iter()
        .filter(|d| d.scene == visit.scene && d.position.distance_squared(feet) < 225.)
    {
        let p = drop.position + Vec3::Y * 0.19;
        let sand = drop.stack.item == crate::inventory::Item::Sand;
        let color = if sand {
            CYAN
        } else if drop.stack.item == crate::inventory::Item::Gold {
            GOLD
        } else {
            WHITE
        };
        let x = Vec3::X * 0.115;
        let y = up * 0.14;
        brush.tri([p + y, p - x, p - y], color);
        brush.tri([p + y, p - y, p + x], fade(color, 0.62));
        if sand {
            brush.quad(
                [
                    p - x,
                    p + x,
                    p + Vec3::Y * 1.7 + x * 0.35,
                    p + Vec3::Y * 1.7 - x * 0.35,
                ],
                fade(CYAN, 0.48),
            );
        }
    }
    brush.sword(
        hero,
        visit.scene,
        feet,
        &mut trail,
        grips.iter().next(),
        progress,
    );
    if let Some((origin, age)) = c.wave {
        let t = age as f32 / 28.;
        let p = origin + Vec3::Y * 0.068;
        let r = c.wave_radius * (1. - (1. - t).powi(5)).max(0.2);
        brush.arc(
            p,
            Vec2::X,
            360.,
            c.wave_radius,
            0.,
            fade(GOLD, 0.16 * (1. - t)),
        );
        brush.arc(
            p,
            Vec2::X,
            360.,
            c.wave_radius,
            c.wave_radius - 0.048,
            fade(GOLD, 1. - t),
        );
        brush.arc(p, Vec2::X, 360., r, r - 0.16, fade(WHITE, 1. - t));
        brush.arc(
            p,
            Vec2::X,
            360.,
            r * 0.82,
            r * 0.82 - 0.08,
            fade(CYAN, 1. - t),
        );
        for i in 0..24 {
            let axis = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.);
            let base = p + flat(axis) * r * 0.92;
            let side = flat(axis.perp()) * 0.13;
            brush.tri(
                [
                    base - side,
                    base + side,
                    base + flat(axis) * 0.18 + Vec3::Y * (1. - t) * (0.34 + (i % 3) as f32 * 0.26),
                ],
                fade(GOLD, 1. - t),
            );
        }
    }
    if c.invulnerable > 0 {
        let p = feet + Vec3::Y * 0.05;
        if c.invulnerable > 36 {
            brush.spark(
                feet + Vec3::Y + Vec3::Z * 0.4,
                1. - (c.invulnerable - 36) as f32 / 12.,
                RED,
            );
        }
        brush.arc(
            p,
            Vec2::X,
            360.,
            0.59,
            0.53,
            fade(RED, c.invulnerable as f32 / 48.),
        );
    }
    for m in arena
        .mobs
        .iter()
        .filter(|m| m.hp > 0 && m.pos.distance_squared(feet) < 19. * 19.)
    {
        let p = m.previous.lerp(m.pos, alpha) + Vec3::Y * m.bar_height() + up * 0.14;
        let width = 1.03 * m.scale();
        let fill = m.hp as f32 / m.max as f32;
        brush.bar(p, width + 0.056, 0.137, [0.015, 0.009, 0.027, 1.]);
        brush.bar(
            p - Vec3::X * width * (1. - fill) * 0.5,
            width * fill,
            0.073,
            if m.elite() {
                [0.95, 0.14, 0.56, 1.]
            } else {
                RED
            },
        );
    }
    if brush.positions.is_empty() {
        *vis = Visibility::Hidden;
        return;
    }
    *vis = Visibility::Visible;
    let mut mesh = meshes.get_mut(&mesh.0).unwrap();
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![Vec3::Y; brush.positions.len()]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, brush.positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, brush.colors);
}
