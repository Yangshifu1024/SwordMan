//! Flat-shaded, vertex-coloured scenery built from independent triangles.
use super::*;
use std::sync::LazyLock;

#[derive(Default)]
pub(crate) struct Stonework {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    seed: u32,
}

/// Convert a model dimension in millimetres to world metres.
pub(crate) const fn mm(millimetres: u16) -> f32 {
    millimetres as f32 / 1000.
}

pub(crate) fn polar(angle: f32) -> Vec3 {
    vec3(angle.cos(), 0., angle.sin())
}

// All scenery tints are opaque 8-bit sRGB. Use Bevy's transfer function
// once per channel value instead of three times per triangle.
fn linear_tint(tint: u32) -> [f32; 4] {
    static LINEAR: LazyLock<[f32; 256]> =
        LazyLock::new(|| std::array::from_fn(|i| Color::srgb_u8(i as u8, 0, 0).to_linear().red));
    let [_, r, g, b] = tint.to_be_bytes();
    let table = &*LINEAR;
    [table[r as usize], table[g as usize], table[b as usize], 1.]
}

impl Stonework {
    pub fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    // Keep triangles intact, including their normals and colours. The resulting
    // mesh bounds include all three corners even when they cross a cell edge.
    pub fn spatial_batches(self, size: f32) -> impl Iterator<Item = Self> {
        let mut cells = std::collections::BTreeMap::new();
        let (triangles, _) = self.positions.as_chunks::<3>();
        let mut keys = triangles
            .iter()
            .map(|p| {
                let [a, b, c] = p.map(|vertex| vertex.xz());
                let span = a.max(b).max(c) - a.min(b).min(c);
                // Long river and road surfaces would inflate a local cell's bounds.
                (span.max_element() <= size * 0.5).then(|| {
                    let center = (a + b + c) / (3. * size) + Vec2::splat(0.5);
                    (center.x.floor() as i32, center.y.floor() as i32)
                })
            })
            .peekable();
        // A single prop typically contributes many consecutive faces to
        // one cell. Append each run in order with just one tree lookup.
        let mut start = 0;
        while let Some(key) = keys.next() {
            while keys.next_if_eq(&key).is_some() {}
            let end = 3 * (triangles.len() - keys.len());
            let batch = cells.entry(key).or_insert_with(Self::default);
            batch
                .positions
                .extend_from_slice(&self.positions[start..end]);
            batch.normals.extend_from_slice(&self.normals[start..end]);
            batch.colors.extend_from_slice(&self.colors[start..end]);
            start = end;
        }
        cells.into_values()
    }

    pub fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh
    }
    fn tri(&mut self, [a, b, c]: [Vec3; 3], tint: u32) {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        self.positions.extend([a, b, c]);
        self.normals.extend([normal; 3]);
        self.colors.extend([linear_tint(tint); 3]);
    }
    pub fn up(&mut self, [a, b, c]: [Vec3; 3], tint: u32) {
        if (b - a).cross(c - a).y < 0. {
            self.tri([a, c, b], tint)
        } else {
            self.tri([a, b, c], tint)
        }
    }
    pub fn quad(&mut self, [a, b, c, d]: [Vec3; 4], sign: f32, tint: u32) {
        if sign > 0. {
            self.tri([a, b, c], tint);
            self.tri([a, c, d], tint);
        } else {
            self.tri([a, c, b], tint);
            self.tri([a, d, c], tint);
        }
    }
    pub fn block(&mut self, p: Vec3, size: Vec3, tint: u32) {
        let x = Vec3::X * size.x * 0.5;
        let y = Vec3::Y * size.y * 0.5;
        let z = Vec3::Z * size.z * 0.5;
        for (a, b, n) in [(x, y, z), (z, x, y), (y, z, x)] {
            for sign in [-1., 1.] {
                let c = p + n * sign;
                self.quad([c - a - b, c + a - b, c + a + b, c - a + b], sign, tint);
            }
        }
    }
    pub fn ring(&mut self, p: Vec3, r: f32, w: f32, count: usize, tint: u32) {
        let unit = |i| polar((i as f32 + 0.5) * TAU / count as f32);
        for i in 0..count {
            let (a, b) = (unit(i), unit(i + 1));
            self.quad(
                [p + a * r, p + a * (r - w), p + b * (r - w), p + b * r],
                1.,
                tint,
            );
        }
    }
    // Tapered posts, lanterns, sloping branches and rock faces.
    pub fn taper(&mut self, base: Vec3, top: Vec3, r: f32, end: f32, n: usize, tint: u32) {
        for i in 0..n {
            let a = polar(i as f32 * TAU / n as f32);
            let b = polar((i + 1) as f32 * TAU / n as f32);
            self.quad(
                [base + a * r, top + a * end, top + b * end, base + b * r],
                1.,
                tint,
            );
            self.tri([top, top + b * end, top + a * end], tint);
            self.tri([base, base + a * r, base + b * r], tint);
        }
    }
    pub fn crown(&mut self, p: Vec3, r: f32, tints: [u32; 3]) {
        let turn = self.random() * TAU;
        let rim = |i| p + polar(turn + i as f32 * TAU / 7.) * r;
        for i in 0..7 {
            let a = rim(i);
            let b = rim(i + 1);
            let c = p + Vec3::Y * r * 0.44 + (a - p) * 0.54;
            let d = p + Vec3::Y * r * 0.44 + (b - p) * 0.54;
            self.tri([a, c, b], tints[1]);
            self.tri([b, c, d], tints[2]);
            self.tri([c, p + Vec3::Y * r * 0.61, d], tints[2]);
            self.tri([a, b, p - Vec3::Y * r * 0.46], tints[0]);
        }
    }
}

#[test]
fn scenery_tints_match_bevy_for_every_channel_value() {
    for r in 0..=u8::MAX {
        let (g, b) = (r.rotate_left(3), !r);
        let tint = u32::from_be_bytes([0, r, g, b]);
        let expected = Color::srgb_u8(r, g, b).to_linear().to_f32_array();
        assert_eq!(
            linear_tint(tint).map(f32::to_bits),
            expected.map(f32::to_bits)
        );
    }
}

#[test]
fn spatial_batches_preserve_order_across_separate_runs_in_the_same_cell() {
    assert_eq!(Stonework::default().spatial_batches(30.).count(), 0);
    let mut source = Stonework::default();
    for (i, x) in [0., 0., -30., 0., 30., 30.].into_iter().enumerate() {
        let p = Vec3::X * x;
        source.tri([p, p + Vec3::Y, p + Vec3::Z], i as u32);
    }
    let batches = source.spatial_batches(30.).collect::<Vec<_>>();
    assert_eq!(batches.len(), 3);
    for (batch, faces) in batches.iter().zip([&[2][..], &[0, 1, 3], &[4, 5]]) {
        let expected: Vec<_> = faces.iter().flat_map(|&i| [linear_tint(i); 3]).collect();
        assert_eq!(batch.colors, expected);
    }
}

#[test]
fn spatial_batches_keep_complete_faces_and_vertex_attributes() {
    let mut source = Stonework::default();
    for x in [-92., 31.75, 90.] {
        source.block(vec3(x, 0., -3.), Vec3::splat(2.), 0x56abce);
    }
    source.block(Vec3::ZERO, vec3(190., 1., 3.), 0x453182);
    let triangles = |s: &Stonework| {
        let mut faces = Vec::new();
        for start in (0..s.positions.len()).step_by(3) {
            faces.push(std::array::from_fn::<_, 3, _>(|j| {
                let i = start + j;
                (s.positions[i], s.normals[i], s.colors[i])
            }));
        }
        faces
    };
    let mut expected = triangles(&source);
    let batches = source.spatial_batches(64.).collect::<Vec<_>>();
    assert!(batches.len() >= 4);
    for face in batches.iter().flat_map(triangles) {
        let i = expected.iter().position(|f| f == &face).unwrap();
        expected.swap_remove(i);
    }
    assert!(expected.is_empty());
}
