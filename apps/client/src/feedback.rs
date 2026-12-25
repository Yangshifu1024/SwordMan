//! One transparent batch for reach cues, enemy warnings and combat effects.
//! Every sword trail sample comes from the animated two-handed grip.
mod sword;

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
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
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
    attack: Option<(Scene, u64, u64, Strike)>,
    face: Vec2,
    samples: Vec<(u64, Vec3, Vec3)>,
}

// Keep a valid indexed batch from startup, including when hidden. This uses
// the same triangle-list topology and vertex layout as the loading probes.
fn batch_mesh() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![Vec3::ZERO; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![Vec3::Y; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0_f32; 4]; 3])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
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
        Mesh3d(meshes.add(batch_mesh())),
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
    detail: bool,
    positions: Vec<Vec3>,
    colors: Vec<Tint>,
    indices: Vec<u32>,
}
impl Paint {
    #[cfg(test)]
    fn expanded(&self) -> impl Iterator<Item = (Vec3, Tint)> + '_ {
        assert_eq!(self.positions.len(), self.colors.len());
        assert_eq!(self.indices.len() % 3, 0);
        self.indices
            .iter()
            .map(move |&i| (self.positions[i as usize], self.colors[i as usize]))
    }

    fn clear(&mut self) {
        self.positions.clear();
        self.colors.clear();
        self.indices.clear();
    }

    // Reuse the vertex and index buffers. A change in triangle order alone
    // can change the appearance of the transparent layers.
    fn matches(&self, mesh: &Mesh) -> bool {
        let Some(VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return false;
        };
        points.len() == self.positions.len()
            && points
                .iter()
                .zip(&self.positions)
                .all(|(a, b)| *a == b.to_array())
            && matches!(mesh.attribute(Mesh::ATTRIBUTE_COLOR),
                Some(VertexAttributeValues::Float32x4(colors)) if colors == &self.colors)
            && matches!(mesh.indices(), Some(Indices::U32(indices)) if indices == &self.indices)
    }

    fn upload(&self, mesh: &mut Mesh) {
        let Some(VertexAttributeValues::Float32x3(points)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        points.clear();
        points.extend(self.positions.iter().map(|v| v.to_array()));
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        else {
            unreachable!()
        };
        normals.resize(self.positions.len(), Vec3::Y.to_array());
        let Some(VertexAttributeValues::Float32x4(colors)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        else {
            unreachable!()
        };
        colors.clone_from(&self.colors);
        let Some(Indices::U32(indices)) = mesh.indices_mut() else {
            unreachable!()
        };
        indices.clone_from(&self.indices);
    }

    fn lane(
        &mut self,
        center: Vec3,
        m: &crate::enemy::Demon,
        face: Vec2,
        width: f32,
        terrain: Option<crate::scene::Region>,
    ) {
        let tangent = flat(face.perp()) * width;
        let line = flat(face) * m.reach();
        let progress = 1. - m.windup as f32 / m.charge() as f32;
        let col = if m.slash > 0 { ORANGE } else { RED };
        let floor = |d: f32, side: f32| {
            let p = center + line * d + tangent * side;
            terrain.map_or(p, |r| {
                p.with_y(crate::terrain::height(r, (p - r.origin()).xz()) + 0.04)
            })
        };
        let steps = if terrain.is_some() { 32 } else { 1 };
        for i in 0..steps {
            let start = i as f32 / steps as f32;
            let end = (i + 1) as f32 / steps as f32;
            let edge = |side: f32| [floor(start, side), floor(end, side)];
            let [a, d] = edge(-1.);
            let [b, c] = edge(1.);
            self.quad([a, b, c, d], fade(col, 0.22));
            if progress > start {
                let t = progress.min(end);
                self.quad([a, b, floor(t, 1.), floor(t, -1.)], fade(col, 0.56));
            }
            for (x, y, side) in [(a, d, -1.), (b, c, 1.)] {
                let [p, q] = edge(side * 0.91);
                self.quad([x, y, q, p], ORANGE);
            }
        }
        if m.slash > 0 {
            let bolt = floor(1. - m.slash as f32 / 10., 0.) + Vec3::Y * 0.9;
            self.tri(
                [
                    bolt,
                    bolt - flat(face) * 0.62 - tangent * 0.16,
                    bolt - flat(face) * 0.62 + tangent * 0.16,
                ],
                GOLD,
            );
        }
    }

    // The guard turns slightly sideways on the camera axis. Bank away from
    // that shoulder so even the longest blade leaves both wings visible.
    fn swallow(&mut self, feet: Vec3, face: Vec2, ticks: u16, landing: u8) {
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
            if t >= 252. && self.detail {
                self.tri(
                    [tail, tail + x * 0.04, tail - y * ((t - 252.) / 80.)],
                    fade(GOLD, 0.78),
                );
            }
        }
    }
    fn tri(&mut self, p: [Vec3; 3], tint: Tint) {
        let i = self.positions.len() as u32;
        self.positions.extend(p);
        self.colors.extend([tint; 3]);
        self.indices.extend([i, i + 1, i + 2]);
    }
    fn quad(&mut self, p: [Vec3; 4], tint: Tint) {
        self.colored_quad(p, [tint; 4]);
    }
    fn colored_quad(&mut self, p: [Vec3; 4], colors: [Tint; 4]) {
        let i = self.positions.len() as u32;
        self.positions.extend(p);
        self.colors.extend(colors);
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    fn arc(&mut self, p: Vec3, dir: Vec2, degrees: f32, outer: f32, inner: f32, tint: Tint) {
        // Full-circle foot shadows use the same sixty directions each frame.
        static CIRCLE: std::sync::LazyLock<[Vec3; 61]> = std::sync::LazyLock::new(|| {
            std::array::from_fn(|i| {
                flat(
                    Vec2::from_angle((i as f32 / 60. - 0.5) * 360_f32.to_radians()).rotate(Vec2::X),
                )
            })
        });
        let steps = (degrees / 6.).ceil() as usize;
        if steps == 0 {
            return;
        }
        let circle = (degrees == 360. && dir == Vec2::X).then(|| &*CIRCLE);
        let axis = |i: usize| {
            if let Some(points) = circle {
                return points[i];
            }
            flat(
                Vec2::from_angle((i as f32 / steps as f32 - 0.5) * degrees.to_radians())
                    .rotate(dir),
            )
        };
        // Share only consecutive edges in one arc. Keep both endpoints of
        // a full circle so the original floating-point positions survive.
        let base = self.positions.len() as u32;
        if inner == 0. {
            self.positions.push(p);
            self.positions
                .extend((0..=steps).map(|i| p + axis(i) * outer));
            self.indices.reserve(3 * steps);
            for i in 1..=steps as u32 {
                self.indices.extend([base, base + i, base + i + 1]);
            }
        } else {
            self.positions.reserve(2 * (steps + 1));
            for i in 0..=steps {
                let d = axis(i);
                self.positions.extend([p + d * inner, p + d * outer]);
            }
            self.indices.reserve(6 * steps);
            for i in 0..steps as u32 {
                let j = base + i * 2;
                // Previous inner/outer then next outer/inner, as in quad().
                self.indices.extend([j, j + 1, j + 3, j, j + 3, j + 2]);
            }
        }
        self.colors.resize(self.positions.len(), tint);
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
    (arenas, network): (Res<Arenas>, Option<Res<crate::multiplayer::Network>>),
    time: Res<Time<Fixed>>,
    grips: Query<&GlobalTransform, With<Grip>>,
    batch: Single<(&Mesh3d, &mut Visibility, &mut Trail)>,
    (mut meshes, mut brush): (ResMut<Assets<Mesh>>, Local<Paint>),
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
    let feet = hero.display_feet(alpha);
    let pitch = visit.camera_mode().pitch();
    let up = vec3(0., pitch.cos(), -pitch.sin());
    brush.up = up;
    brush.detail = prefs.quality.shadows != crate::settings::Shadows::Off;
    brush.clear();
    let position = |m: &crate::enemy::Demon| {
        network
            .as_ref()
            .map_or_else(|| m.previous.lerp(m.pos, alpha), |n| n.motion.pose(m).0)
    };
    for m in arena
        .mobs
        .iter()
        .filter(|m| m.pos.distance_squared(feet) < 19. * 19.)
    {
        let p = position(m);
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
            if m.kind.is_boss() {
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
                if let Some((point, radius)) = m.drop_zone() {
                    let at = vec3(point.x, center.y, point.y);
                    brush.arc(at, Vec2::X, 360., radius, 0., fade(col, 0.18));
                    brush.arc(at, Vec2::X, 360., radius * t, 0., fade(col, 0.35));
                    brush.arc(at, Vec2::X, 360., radius, radius - 0.07, ORANGE);
                    if m.kind == crate::wild::Kind::Judge {
                        for i in 0..8 {
                            let dir = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 8.);
                            let center = at + flat(dir) * radius * 0.74 + Vec3::Y * 0.008;
                            let across = flat(dir.perp()) * 0.34;
                            let along = flat(dir) * 0.31;
                            let elapsed = t * 9. - i as f32;
                            let glow = if (0. ..1.6).contains(&elapsed) {
                                GOLD
                            } else {
                                fade(ORANGE, 0.24)
                            };
                            brush.quad(
                                [
                                    center - along - across,
                                    center - along + across,
                                    center + along + across,
                                    center + along - across,
                                ],
                                glow,
                            );
                        }
                    }
                    let bell = at + Vec3::Y * (1. - t) * 2.7;
                    brush.arc(bell, Vec2::X, 360., 0.23, 0.14, GOLD);
                } else if let Some(core) = m.safe_core() {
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
                    let terrain = match visit.scene {
                        Scene::Field(region) if m.kind == crate::wild::Kind::CliffDart => {
                            Some(region)
                        }
                        _ => None,
                    };
                    for dir in m.lane_directions() {
                        brush.lane(center, m, dir, width, terrain);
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
            brush.contact(p, m, c.swing.as_ref());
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
        let p = position(m) + Vec3::Y * m.bar_height() + up * 0.14;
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
        vis.set_if_neq(Visibility::Hidden);
        return;
    }
    vis.set_if_neq(Visibility::Visible);
    if !brush.matches(meshes.get(&mesh.0).unwrap()) {
        brush.upload(&mut meshes.get_mut(&mesh.0).unwrap());
    }
}

#[test]
fn filled_and_hollow_warnings_keep_every_non_degenerate_triangle_and_tint() {
    let mut mesh = batch_mesh();
    let p = vec3(-1.3, 0.04, 334.);
    for (dir, degrees, outer, inner) in [
        (Vec2::X, 360_f32, 0.4, 0.),
        (Vec2::from_angle(1.37), 114., 1.62, 0.),
        (Vec2::from_angle(-0.69), 151., 2.93, 2.75),
        (Vec2::Y, 360., 4.6, 1.04),
        (Vec2::X, 360., 1.04, 0.99),
    ] {
        let mut batch = Paint::default();
        // An earlier primitive forces a nonzero base for every arc.
        let prefix = [Vec3::X, Vec3::Y, Vec3::Z];
        batch.tri(prefix, CYAN);
        batch.arc(p, dir, degrees, outer, inner, RED);
        let steps = (degrees / 6.).ceil() as usize;
        let axis = |i: usize| {
            flat(
                Vec2::from_angle((i as f32 / steps as f32 - 0.5) * degrees.to_radians())
                    .rotate(dir),
            )
        };
        // Expand the old triangle list independently of the new helpers.
        let mut reference = prefix.map(|q| (q, CYAN)).to_vec();
        for i in 0..steps {
            let (a, b) = (axis(i), axis(i + 1));
            if inner == 0. {
                reference.extend([p, p + a * outer, p + b * outer].map(|q| (q, RED)));
            } else {
                let (x, y, z, w) = (p + a * inner, p + a * outer, p + b * outer, p + b * inner);
                reference.extend([x, y, z, x, z, w].map(|q| (q, RED)));
            }
        }
        assert_eq!(batch.expanded().collect::<Vec<_>>(), reference);
        let vertices = if inner == 0. {
            steps + 2
        } else {
            2 * (steps + 1)
        };
        assert_eq!(batch.positions.len(), prefix.len() + vertices);
        assert!(!batch.matches(&mesh));
        batch.upload(&mut mesh);
        assert!(batch.matches(&mesh));
        assert_eq!(
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().len(),
            batch.positions.len()
        );
        batch.colors[0] = RED;
        assert!(!batch.matches(&mesh));
    }
}

#[test]
fn indexed_batch_tracks_order_only_changes_growth_and_clear() {
    let mut mesh = batch_mesh();
    assert_eq!(mesh.primitive_topology(), PrimitiveTopology::TriangleList);
    assert_eq!(mesh.count_vertices(), 3);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 1, 2])));
    let mut paint = Paint::default();
    paint.quad([Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Y], ORANGE);
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    paint.indices.rotate_left(3);
    assert!(!paint.matches(&mesh));
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 2, 3, 0, 1, 2])));

    paint.clear();
    let discs = usize::from(u16::MAX) / 62 + 1;
    for i in 0..discs {
        paint.arc(Vec3::X * i as f32, Vec2::X, 360., 0.4, 0., RED);
    }
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    assert_eq!(mesh.count_vertices(), discs * 62);
    let indices = mesh.indices().unwrap();
    assert_eq!(indices.len(), discs * 180);
    assert_eq!(indices.iter().max(), Some(discs * 62 - 1));

    paint.clear();
    paint.tri([Vec3::X, Vec3::Z, Vec3::Y], WHITE);
    paint.upload(&mut mesh);
    assert!(paint.matches(&mesh));
    assert_eq!(mesh.count_vertices(), 3);
    assert_eq!(mesh.indices(), Some(&Indices::U32(vec![0, 1, 2])));
}
