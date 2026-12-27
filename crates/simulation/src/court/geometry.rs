//! Flat-shaded, vertex-coloured scenery built from independent triangles.
use super::*;
use std::sync::LazyLock;

pub(crate) struct Stonework {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    min: Vec3,
    max: Vec3,
    seed: u32,
}

impl Default for Stonework {
    fn default() -> Self {
        Self::with_capacity(0)
    }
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
    pub fn with_capacity(vertices: usize) -> Self {
        Self {
            positions: Vec::with_capacity(vertices),
            normals: Vec::with_capacity(vertices),
            colors: Vec::with_capacity(vertices),
            min: Vec3::INFINITY,
            max: Vec3::NEG_INFINITY,
            seed: 0,
        }
    }
    pub fn reserve(&mut self, vertices: usize) {
        self.positions.reserve(vertices);
        self.normals.reserve(vertices);
        self.colors.reserve(vertices);
    }
    pub fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.
    }
    // Keep triangles intact, including their normals and colours. The resulting
    // mesh bounds include all three corners even when they cross a cell edge.
    pub fn spatial_batches(self, size: f32) -> impl Iterator<Item = Self> {
        const X0: i32 = -8;
        const Z0: i32 = -4;
        const DIM: i32 = 16;
        const SLOTS: usize = 1 + (DIM * DIM) as usize;
        let slot_of = |key: Option<(i32, i32)>| -> Option<usize> {
            match key {
                None => Some(0),
                Some((cx, cz)) if (X0..X0 + DIM).contains(&cx) && (Z0..Z0 + DIM).contains(&cz) => {
                    Some(1 + ((cx - X0) * DIM + (cz - Z0)) as usize)
                }
                _ => None,
            }
        };
        let mut runs = Vec::<(Option<(i32, i32)>, usize, usize)>::new();
        let (triangles, _) = self.positions.as_chunks::<3>();
        let mut keys = triangles
            .iter()
            .map(|p| {
                let [a, b, c] = p.map(|v| vec2(v[0], v[2]));
                let span = a.max(b).max(c) - a.min(b).min(c);
                // Long river and road surfaces would inflate a local cell's bounds.
                (span.max_element() <= size * 0.5).then(|| {
                    let center = (a + b + c) / (3. * size) + Vec2::splat(0.5);
                    (center.x.floor() as i32, center.y.floor() as i32)
                })
            })
            .peekable();
        let mut flat_counts = [0usize; SLOTS];
        let mut in_bounds = true;
        // A single prop typically contributes many consecutive faces to
        // one cell. Record each run once and size every cell exactly.
        let mut start = 0;
        while let Some(key) = keys.next() {
            while keys.next_if_eq(&key).is_some() {}
            let end = 3 * (triangles.len() - keys.len());
            runs.push((key, start, end));
            if in_bounds {
                if let Some(slot) = slot_of(key) {
                    flat_counts[slot] += end - start;
                } else {
                    in_bounds = false;
                }
            }
            start = end;
        }
        let batches: Vec<Self> = if in_bounds {
            let mut slots: Vec<Option<Self>> = flat_counts
                .into_iter()
                .map(|count| (count > 0).then(|| Self::with_capacity(count)))
                .collect();
            for (key, start, end) in runs {
                let batch = slots[slot_of(key).unwrap()].as_mut().unwrap();
                let slice = &self.positions[start..end];
                for p in slice {
                    let v = Vec3::from_array(*p);
                    batch.min = batch.min.min(v);
                    batch.max = batch.max.max(v);
                }
                batch.positions.extend_from_slice(slice);
                batch.normals.extend_from_slice(&self.normals[start..end]);
                batch.colors.extend_from_slice(&self.colors[start..end]);
            }
            slots.into_iter().flatten().collect()
        } else {
            let mut counts = std::collections::BTreeMap::<Option<(i32, i32)>, usize>::new();
            for &(key, start, end) in &runs {
                *counts.entry(key).or_insert(0) += end - start;
            }
            let mut cells: std::collections::BTreeMap<Option<(i32, i32)>, Self> = counts
                .into_iter()
                .map(|(k, count)| (k, Self::with_capacity(count)))
                .collect();
            for (key, start, end) in runs {
                let batch = cells.get_mut(&key).unwrap();
                let slice = &self.positions[start..end];
                for p in slice {
                    let v = Vec3::from_array(*p);
                    batch.min = batch.min.min(v);
                    batch.max = batch.max.max(v);
                }
                batch.positions.extend_from_slice(slice);
                batch.normals.extend_from_slice(&self.normals[start..end]);
                batch.colors.extend_from_slice(&self.colors[start..end]);
            }
            cells.into_values().collect()
        };
        batches.into_iter()
    }

    #[cfg(not(headless))]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
    #[cfg(not(headless))]
    pub fn aabb(&self) -> Option<bevy::camera::primitives::Aabb> {
        (!self.positions.is_empty())
            .then(|| bevy::camera::primitives::Aabb::from_min_max(self.min, self.max))
    }
    #[cfg(not(headless))]
    pub fn clear(&mut self) {
        self.positions.clear();
        self.normals.clear();
        self.colors.clear();
        self.min = Vec3::INFINITY;
        self.max = Vec3::NEG_INFINITY;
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
            mix(u64::from(p[0].to_bits()));
            mix(u64::from(p[1].to_bits()));
            mix(u64::from(p[2].to_bits()));
        }
        for c in &self.colors {
            for v in c {
                mix(u64::from(v.to_bits()));
            }
        }
        h
    }
    #[cfg(not(headless))]
    pub fn upload(&self, mesh: &mut Mesh) {
        use bevy::mesh::VertexAttributeValues;
        if let Some(VertexAttributeValues::Float32x3(dst)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            dst.clear();
            dst.extend_from_slice(&self.positions);
        } else {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone());
        }
        if let Some(VertexAttributeValues::Float32x3(dst)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        {
            dst.clear();
            dst.extend_from_slice(&self.normals);
        } else {
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone());
        }
        if let Some(VertexAttributeValues::Float32x4(dst)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
        {
            dst.clear();
            dst.extend_from_slice(&self.colors);
        } else {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors.clone());
        }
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
    fn tri_color(&mut self, [a, b, c]: [Vec3; 3], color: [f32; 4]) {
        let normal = (b - a).cross(c - a).normalize_or_zero().to_array();
        self.min = self.min.min(a).min(b).min(c);
        self.max = self.max.max(a).max(b).max(c);
        self.positions
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.normals.extend([normal; 3]);
        self.colors.extend([color; 3]);
    }
    fn tri(&mut self, verts: [Vec3; 3], tint: u32) {
        self.tri_color(verts, linear_tint(tint));
    }
    fn quad_color(&mut self, [a, b, c, d]: [Vec3; 4], sign: f32, color: [f32; 4]) {
        self.min = self.min.min(a).min(b).min(c).min(d);
        self.max = self.max.max(a).max(b).max(c).max(d);
        let (n1, n2, verts) = if sign > 0. {
            (
                (b - a).cross(c - a).normalize_or_zero().to_array(),
                (c - a).cross(d - a).normalize_or_zero().to_array(),
                [a, b, c, a, c, d],
            )
        } else {
            (
                (c - a).cross(b - a).normalize_or_zero().to_array(),
                (d - a).cross(c - a).normalize_or_zero().to_array(),
                [a, c, b, a, d, c],
            )
        };
        self.positions.extend(verts.map(|v| v.to_array()));
        self.normals.extend([n1, n1, n1, n2, n2, n2]);
        self.colors.extend([color; 6]);
    }
    pub fn up(&mut self, [a, b, c]: [Vec3; 3], tint: u32) {
        if (b - a).cross(c - a).y < 0. {
            self.tri([a, c, b], tint)
        } else {
            self.tri([a, b, c], tint)
        }
    }
    pub fn quad(&mut self, verts: [Vec3; 4], sign: f32, tint: u32) {
        self.reserve(6);
        self.quad_color(verts, sign, linear_tint(tint));
    }
    pub fn block(&mut self, p: Vec3, size: Vec3, tint: u32) {
        let color = linear_tint(tint);
        self.reserve(36);
        let x = Vec3::X * size.x * 0.5;
        let y = Vec3::Y * size.y * 0.5;
        let z = Vec3::Z * size.z * 0.5;
        for (a, b, n) in [(x, y, z), (z, x, y), (y, z, x)] {
            for sign in [-1., 1.] {
                let c = p + n * sign;
                self.quad_color([c - a - b, c + a - b, c + a + b, c - a + b], sign, color);
            }
        }
    }
    pub fn ring(&mut self, p: Vec3, r: f32, w: f32, count: usize, tint: u32) {
        let color = linear_tint(tint);
        self.reserve(count * 6);
        let unit = |i| polar((i as f32 + 0.5) * TAU / count as f32);
        let mut a = unit(0);
        for i in 0..count {
            let b = unit(i + 1);
            self.quad_color(
                [p + a * r, p + a * (r - w), p + b * (r - w), p + b * r],
                1.,
                color,
            );
            a = b;
        }
    }
    // Tapered posts, lanterns, sloping branches and rock faces.
    pub fn taper(&mut self, base: Vec3, top: Vec3, r: f32, end: f32, n: usize, tint: u32) {
        // Keep i == n distinct from i == 0 so sin(TAU) stays bit-identical.
        static RING: LazyLock<[[Vec3; 25]; 22]> = LazyLock::new(|| {
            std::array::from_fn(|k| {
                let sides = k + 3;
                std::array::from_fn(|i| {
                    if i <= sides {
                        polar(i as f32 * TAU / sides as f32)
                    } else {
                        Vec3::ZERO
                    }
                })
            })
        });
        let color = linear_tint(tint);
        self.reserve(n * 12);
        let table = (3..=24).contains(&n).then(|| &RING[n - 3]);
        for i in 0..n {
            let (a, b) = if let Some(row) = table {
                (row[i], row[i + 1])
            } else {
                (
                    polar(i as f32 * TAU / n as f32),
                    polar((i + 1) as f32 * TAU / n as f32),
                )
            };
            self.quad_color(
                [base + a * r, top + a * end, top + b * end, base + b * r],
                1.,
                color,
            );
            self.tri_color([top, top + b * end, top + a * end], color);
            self.tri_color([base, base + a * r, base + b * r], color);
        }
    }
    pub fn crown(&mut self, p: Vec3, r: f32, tints: [u32; 3]) {
        self.reserve(84);
        let tints = tints.map(linear_tint);
        let turn = self.random() * TAU;
        let rim = |i| p + polar(turn + i as f32 * TAU / 7.) * r;
        let mut a = rim(0);
        for i in 0..7 {
            let b = rim(i + 1);
            let c = p + Vec3::Y * r * 0.44 + (a - p) * 0.54;
            let d = p + Vec3::Y * r * 0.44 + (b - p) * 0.54;
            self.tri_color([a, c, b], tints[1]);
            self.tri_color([b, c, d], tints[2]);
            self.tri_color([c, p + Vec3::Y * r * 0.61, d], tints[2]);
            self.tri_color([a, b, p - Vec3::Y * r * 0.46], tints[0]);
            a = b;
        }
    }
}

#[cfg(test)]
mod tests;
