use super::*;

impl Paint {
    pub(super) fn expanded(&self) -> impl Iterator<Item = (Vec3, Tint)> + '_ {
        assert_eq!(self.positions.len(), self.colors.len());
        assert_eq!(self.indices.len() % 3, 0);
        self.indices
            .iter()
            .map(move |&i| (self.positions[i as usize], self.colors[i as usize]))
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
