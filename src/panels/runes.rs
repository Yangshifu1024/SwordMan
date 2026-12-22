//! Die-cut chapter emblems drawn once at three times the grid size. Reuse
//! their textures in the selected technique and on the character sheet.
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
const N: usize = 144;
const GOLD: u32 = 0xf3be6c;
const WHITE: u32 = 0xffecc1;
const DARK: u32 = 0x0c2833;
struct Stamp(Vec<u8>);
impl Stamp {
    fn fill(&mut self, color: u32, test: impl Fn(Vec2) -> bool) {
        let [_, r, g, b] = color.to_be_bytes();
        for (i, p) in self.0.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let xy = (vec2((i % N) as f32, (i / N) as f32) + 0.5) / 3. - 24.;
            if test(xy) {
                *p = [r, g, b, 255]
            }
        }
    }
    fn stroke(&mut self, color: u32, width: f32, path: &[(i8, i8)]) {
        for pair in path.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|(x, y)| vec2(x as f32, y as f32));
            let ab = b - a;
            self.fill(color, |p| {
                let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0., 1.);
                (a + t * ab).distance_squared(p) < width * width * 0.25
            });
        }
    }
    fn gem(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.fill(c, |p| (p.x - x).abs() / w + (p.y - y).abs() / h <= 1.);
    }
}
pub(super) fn draw(id: usize) -> Image {
    let mut s = Stamp(vec![0; N * N * 4]);
    let ink = [0xf09668, 0x68dbbc, 0x7dc9ed, 0xe2bc73][id / 4];
    s.fill(DARK, |p| p.length_squared() < 22. * 22.);
    s.fill(ink, |p| {
        (p.length() - 20.5).abs() < 0.55 && p.x.abs() > 2. && p.y.abs() > 2.
    });
    for (x, y) in [(0., -21.), (0., 21.), (21., 0.), (-21., 0.)] {
        s.gem(x, y, 1.8, 1.8, GOLD);
    }
    match id {
        0 => {
            // Split peak
            s.stroke(ink, 3., &[(-14, 8), (-5, -5), (0, 6), (6, -4), (14, 8)]);
            s.gem(0., -6., 2.6, 10., WHITE)
        }
        1 => {
            for d in [-6, 1, 8] {
                s.stroke(ink, 3., &[(-10, d - 4), (0, d + 2), (10, d - 4)])
            }
            s.gem(0., -4., 2.5, 12., WHITE);
        }
        2 => {
            s.stroke(ink, 2., &[(-14, 0), (0, -9), (14, 0), (0, 9), (-14, 0)]);
            s.gem(0., 0., 4., 6., WHITE)
        }
        3 => {
            s.stroke(ink, 2., &[(-9, -9), (9, 9)]);
            s.stroke(ink, 2., &[(9, -9), (-9, 9)]);
            s.gem(0., 0., 4., 15., WHITE);
            s.gem(0., 0., 15., 3., GOLD)
        }
        4 => {
            for d in [-1, 1] {
                s.stroke(ink, 3., &[(0, 10), (11 * d, 1), (10 * d, -7), (0, -2)])
            }
            s.gem(0., -4., 3., 10., WHITE)
        }
        5 => {
            s.stroke(
                ink,
                3.,
                &[
                    (-10, -8),
                    (0, -12),
                    (10, -8),
                    (9, 4),
                    (0, 12),
                    (-9, 4),
                    (-10, -8),
                ],
            );
            s.gem(0., -1., 3., 8., WHITE)
        }
        6 => {
            s.stroke(
                ink,
                3.,
                &[(-10, 11), (-1, 1), (2, -8), (12, -10), (9, 0), (-1, 1)],
            );
            s.stroke(
                WHITE,
                2.,
                &[(-5, 6), (-11, 3), (-12, -4), (-6, -1), (-5, 6)],
            )
        }
        7 => {
            s.stroke(ink, 3., &[(-11, 1), (-7, 9), (6, 9), (11, 1), (-11, 1)]);
            s.stroke(WHITE, 3., &[(1, 0), (9, -11)]);
            s.gem(-5., -7., 3., 4., WHITE)
        }
        8 => {
            for d in [-8, 0, 8] {
                s.stroke(ink, 2., &[(-11, d + 2), (-4, d + 2), (6, d - 1)])
            }
            s.gem(9., -2., 3., 9., WHITE)
        }
        9 => {
            for d in [-6, 3] {
                s.stroke(ink, 3., &[(d - 4, -10), (d + 4, 0), (d - 4, 10)])
            }
            s.gem(12., 0., 3., 4., WHITE)
        }
        10 => {
            s.stroke(ink, 3., &[(-14, -6), (-5, -3), (0, 3), (6, -5), (14, -7)]);
            s.stroke(WHITE, 2., &[(-5, 11), (0, 3), (6, 9)]);
            s.gem(0., -2., 2., 7., WHITE)
        }
        11 => {
            s.fill(ink, |p| {
                (p - vec2(4., -2.)).length() < 10. && (p - vec2(7., -6.)).length() > 10.
            });
            s.stroke(WHITE, 2., &[(-12, 10), (-2, 0)]);
            s.gem(1., -4., 4., 5., WHITE)
        }
        12 => {
            s.fill(ink, |p| (p.length() - 12.).abs() < 1.7 && p.y > 0.);
            s.stroke(WHITE, 3., &[(-8, 6), (9, -11)]);
            s.stroke(GOLD, 2., &[(-11, -1), (-2, 8)])
        }
        13 => {
            s.gem(0., -3., 3., 12., WHITE);
            s.stroke(ink, 3., &[(-9, 4), (0, 7), (9, 4)]);
            s.stroke(ink, 3., &[(0, 7), (0, 13)]);
        }
        14 => {
            for d in [-1, 1] {
                s.stroke(ink, 2., &[(0, 3), (7 * d, 0), (9 * d, 4), (14 * d, 3)])
            }
            s.gem(0., -5., 3., 10., WHITE);
            s.gem(0., 9., 9., 2., GOLD)
        }
        _ => {
            for x in [-8., 8.] {
                s.gem(x, 1., 2.5, 10., ink)
            }
            s.gem(0., -2., 3.5, 14., WHITE);
            s.gem(0., 12., 4., 2., GOLD);
        }
    }
    Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            ..default()
        },
        TextureDimension::D2,
        s.0,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
