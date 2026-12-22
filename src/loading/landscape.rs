//! An unlit chapter illustration. It can be shown before any 3D asset or
//! PBR pipeline is available, without decoding another file at startup.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const W: i32 = 1440;
const H: i32 = 810;
type Point = (i32, i32);
struct Art(Vec<u8>);

fn rgb(c: u32) -> [u8; 4] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
}
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let (a, b) = (rgb(a), rgb(b));
    let v = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u32;
    (v(0) << 16) | (v(1) << 8) | v(2)
}

impl Art {
    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (l, r) = (x.clamp(0, W), (x + w).clamp(0, W));
        for row in y.max(0)..(y + h).min(H) {
            for p in self.0[((row * W + l) * 4) as usize..((row * W + r) * 4) as usize]
                .chunks_exact_mut(4)
            {
                p.copy_from_slice(&rgb(c));
            }
        }
    }
    fn tri(&mut self, a: Point, b: Point, c: Point, tint: u32) {
        let mut pts = [a, b, c];
        pts.sort_by_key(|p| p.1);
        let [a, b, c] = pts;
        let at = |p: Point, q: Point, y: i32| p.0 + (q.0 - p.0) * (y - p.1) / (q.1 - p.1).max(1);
        for y in a.1.max(0)..c.1.min(H) {
            let l = at(a, c, y);
            let r = if y < b.1 { at(a, b, y) } else { at(b, c, y) };
            self.bar(l.min(r), y, (l - r).abs() + 1, 1, tint);
        }
    }
    fn pine(&mut self, x: i32, y: i32, h: i32, light: u32, dark: u32) {
        self.bar(x - h / 48, y - h / 2, (h / 24).max(2), h / 2, dark);
        for tier in 0..4 {
            let top = y - h + h * tier / 6;
            let b = top + 3 * h / 8;
            let w = h * (5 + tier) / 36;
            self.tri((x, top), (x - w, b), (x, b - h / 25), light);
            self.tri((x, top), (x + w, b), (x, b - h / 25), dark);
        }
    }
    fn pagoda(&mut self, x: i32, y: i32, levels: i32, size: i32) {
        for n in 0..levels {
            let w = size - n * 7;
            let z = y - n * 43;
            self.bar(x - w * 2 / 3, z - 43, w * 4 / 3, 43, 0x193a41);
            self.bar(x - w * 2 / 3, z - 39, w * 2 / 3, 39, 0x25545a);
            for j in -2..=2 {
                self.bar(x + j * w / 4 - 3, z - 21, 6, 13, 0xf7b169);
                self.bar(x + j * w / 4 - 3, z - 17, 6, 2, 0x593e33);
            }
            for sign in [-1, 1] {
                let point = (x + sign * w, z - 39);
                let eave = (x + sign * (w - 12), z - 27);
                self.tri(
                    (x, z - 65),
                    eave,
                    (x, z - 23),
                    if sign < 0 { 0x286067 } else { 0x13333f },
                );
                self.tri(point, eave, (x, z - 35), 0x102c39);
                self.tri((x, z - 25), eave, (x, z - 23), 0xeb995c);
                self.bar(x + sign * (w - 26) - 3, z - 25, 6, 9, 0xff8d49);
            }
        }
        self.bar(x - 2, y - levels * 43 - 54, 4, 38, 0x163647);
        self.bar(x - 4, y - levels * 43 - 42, 8, 7, 0xe5aa63);
    }
}

pub(super) fn chapter() -> Image {
    let mut a = Art(vec![0; (W * H * 4) as usize]);
    for y in 0..H {
        let c = match y {
            0..210 => blend(0x0d283b, 0x295568, y as f32 / 210.),
            210..460 => blend(0x295568, 0xffc58a, (y - 210) as f32 / 250.),
            _ => blend(0x418888, 0x081c2d, ((y - 460) as f32 / 205.).min(1.)),
        };
        a.bar(0, y, W, 1, c);
    }
    let mut seed = 17u32;
    let mut random = |n: i32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 9) as i32 % n
    };
    for _ in 0..117 {
        a.bar(random(W), random(226), 2, 2, 0x97c6c1);
    }
    for dy in -52..=52 {
        let dx = ((52 * 52 - dy * dy) as f32).sqrt() as i32;
        a.bar(965 - dx, 184 + dy, dx * 2, 1, 0xffdf9e);
    }
    for _ in 0..20 {
        a.bar(
            random(W),
            208 + random(139),
            27 + random(184),
            1 + random(4),
            0xf7c08b,
        );
    }
    for (y, count, height, l, r) in [
        (467, 15, 155, 0x709692, 0x608b8b),
        (475, 11, 107, 0x467d7d, 0x346871),
        (480, 9, 65, 0x275a61, 0x1b4e5a),
    ] {
        for j in 0..=count {
            let x = j * W / count;
            let h = height / 2 + random(height) + ((x - 720).abs() / 4);
            let p = (x + random(75) - 35, y - h);
            let seam = (x - 42 + random(85), y);
            let w = 2 * W / count;
            a.tri(p, (x - w, y), seam, l);
            a.tri(p, (x + w, y), seam, r);
        }
    }
    for _ in 0..240 {
        let d = random(157);
        let x = random(W);
        let tint = if (x - 947).abs() < 52 + random(57) && d < 98 {
            0xefbd7a
        } else {
            blend(0x67b0a8, 0x102b3c, d as f32 / 157.)
        };
        a.bar(x, 480 + d, random(52) + 4, 1 + random(3), tint);
    }
    for _ in 0..10 {
        let (x, y) = (786 + random(174), 249 + random(47));
        a.tri((x - 10, y - 4), (x, y), (x, y + 2), 0x2c4b52);
        a.tri((x + 10, y - 6), (x, y), (x, y + 2), 0x2c4b52);
    }
    a.pagoda(270, 487, 4, 100);
    a.pagoda(421, 490, 2, 61);
    a.pagoda(1172, 493, 3, 76);
    for side in [0, 1] {
        let x = side * W;
        let sign = 1 - 2 * side;
        a.tri((x, 354), (x, 525), (x + sign * 567, 491), 0x163942);
        a.tri((x, 497), (x, 574), (x + sign * 567, 491), 0x102d38);
        for j in 0..18 {
            let h = (115 - j * 6) + random(50);
            a.pine(x + sign * (j * 27 + random(20)), 490, h, 0x184147, 0x12303c);
        }
        a.tri((x, 445), (x, 750), (x + sign * 590, 681), 0x081c2d);
        for j in 0..10 {
            a.pine(
                x + sign * (j * 38 + random(28)),
                635,
                325 - 30 * j + random(95),
                0x0f303b,
                0x0a202f,
            );
        }
    }
    Image::new(
        Extent3d {
            width: W as u32,
            height: H as u32,
            ..default()
        },
        TextureDimension::D2,
        a.0,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
