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

    #[cfg(not(headless))]
    pub fn clear(&mut self) {
        self.positions.clear();
        self.normals.clear();
        self.colors.clear();
        self.seed = 0;
    }
    #[cfg(not(headless))]
    pub fn fingerprint(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        let mut mix = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        mix(self.positions.len() as u64);
        for p in &self.positions {
            mix(u64::from(p.x.to_bits()));
            mix(u64::from(p.y.to_bits()));
            mix(u64::from(p.z.to_bits()));
        }
        for c in &self.colors {
            for v in c {
                mix(u64::from(v.to_bits()));
            }
        }
        h
    }
    #[cfg(not(headless))]
    pub fn to_mesh(&self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone());
        mesh
    }
    #[cfg(not(headless))]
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

#[cfg(test)]
mod tests;
