//! Hand-placed ridges, waterways and roads on a single immutable chart texture.
//! UI labels and roads share the same anchors. The map is illustrative and
//! deliberately independent of scene coordinates, collision meshes and LOD.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

pub(super) const TOWNS: [Vec2; 4] = [
    vec2(431., 257.),
    vec2(143., 254.),
    vec2(147., 95.),
    vec2(432., 89.),
];
const BRANCHES: [[Vec2; 5]; 4] = [
    [
        vec2(431., 322.),
        vec2(335., 270.),
        vec2(527., 263.),
        vec2(433., 192.),
        vec2(345., 202.),
    ],
    [
        vec2(49., 294.),
        vec2(237., 294.),
        vec2(143., 189.),
        vec2(47., 218.),
        vec2(239., 218.),
    ],
    [
        vec2(49., 128.),
        vec2(243., 130.),
        vec2(50., 52.),
        vec2(146., 26.),
        vec2(243., 47.),
    ],
    [
        vec2(335., 125.),
        vec2(527., 128.),
        vec2(335., 43.),
        vec2(432., 24.),
        vec2(526., 47.),
    ],
];

pub(super) fn anchor(point: &Point) -> Vec2 {
    let i = usize::from(point.chapter) - 1;
    if let Scene::Field(r) = point.scene {
        let slot = r
            .city()
            .gates()
            .position(|gate| gate == r)
            .expect("field has city gate");
        BRANCHES[i][slot]
    } else {
        TOWNS[i]
    }
}

const WIDTH: usize = 1152;
const HEIGHT: usize = 696;

struct Painting(Vec<[u8; 4]>);
impl Painting {
    fn ink(&mut self, x: i32, y: i32, rgb: u32) {
        if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
            self.0[y as usize * WIDTH + x as usize] = (rgb << 8 | 255).to_be_bytes();
        }
    }

    fn path(&mut self, path: &[Vec2], radius: i32, color: u32) {
        for pair in path.windows(2) {
            let (a, b) = (pair[0] * 2., pair[1] * 2.);
            let steps = a.distance(b).ceil() as i32;
            for n in 0..=steps {
                let p = a.lerp(b, n as f32 / steps as f32).round().as_ivec2();
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        if dx * dx + dy * dy <= radius * radius {
                            self.ink(p.x + dx, p.y + dy, color);
                        }
                    }
                }
            }
        }
    }

    fn ridge(&mut self, x: i32, y: i32, h: i32, rock: u32, shade: u32, cap: u32) {
        for dy in 0..h {
            let fold = (2 * dy - h).abs() / 7 - h / 10;
            for dx in -dy..=dy * 4 / 5 {
                let color = if dy < h / 5 + (dx * 2 + dy / 3).abs() % 9 {
                    cap
                } else if dx < fold {
                    rock
                } else {
                    shade
                };
                self.ink(2 * x + dx, 2 * y + dy, color);
            }
        }
    }
}

pub(super) fn paint() -> Image {
    let mut art = Painting(vec![[0; 4]; WIDTH * HEIGHT]);
    for (i, px) in art.0.iter_mut().enumerate() {
        let (x, y) = ((i % WIDTH) as f32, (i / WIDTH) as f32);
        // Fine registration lines over a gently mottled wash.
        let grain = ((i as u32).wrapping_mul(2654435761) >> 30) as u8;
        let v = grain + if x % 96. < 1. || y % 96. < 1. { 8 } else { 0 };
        let north = (1. - y / HEIGHT as f32) * 12.;
        *px = [
            14 + v,
            44 + v + north as u8,
            46 + v + (north * 1.7) as u8,
            255,
        ];
    }
    let river = [
        vec2(327., -3.),
        vec2(314., 47.),
        vec2(271., 94.),
        vec2(313., 159.),
        vec2(286., 221.),
        vec2(279., 278.),
        vec2(327., 310.),
        vec2(345., 352.),
    ];
    art.path(&river, 14, 0x315958);
    art.path(&river, 12, 0x123c4a);
    art.path(&river, 6, 0x194659);
    art.path(
        &[
            vec2(309., 159.),
            vec2(391., 130.),
            vec2(431., 147.),
            vec2(505., 147.),
            vec2(581., 115.),
        ],
        5,
        0x204e58,
    );
    for (x, y, h) in [
        (7, 24, 98),
        (41, 17, 83),
        (92, 4, 110),
        (137, 27, 80),
        (192, 25, 115),
        (211, 15, 86),
        (252, 37, 66),
        (64, 99, 72),
        (109, 117, 48),
    ] {
        art.ridge(x, y, h, 0x436977, 0x203b4c, 0x739897);
    }
    for (x, y, h) in [
        (327, 56, 99),
        (385, 14, 104),
        (483, 24, 83),
        (523, 9, 105),
        (567, 26, 100),
        (465, 52, 80),
        (534, 81, 58),
    ] {
        art.ridge(x, y, h, 0x356666, 0x244957, 0x638787);
    }
    for (x, y, h) in [
        (6, 187, 105),
        (64, 164, 88),
        (112, 177, 71),
        (222, 168, 90),
        (248, 186, 80),
        (1, 287, 94),
        (74, 315, 71),
        (190, 310, 99),
    ] {
        art.ridge(x, y, h, 0x74523f, 0x493e3a, 0xac8050);
    }
    for (x, y, h) in [
        (368, 160, 84),
        (398, 171, 75),
        (464, 154, 107),
        (487, 183, 82),
        (569, 150, 95),
        (547, 192, 69),
        (516, 280, 84),
        (555, 279, 80),
        (370, 326, 66),
    ] {
        art.ridge(x, y, h, 0x336659, 0x153d42, 0x5a8f76);
    }
    let mut hubs = Vec::new();
    for p in Point::all() {
        let end = anchor(&p);
        if p.scene.is_city() {
            hubs.push(end);
        } else {
            let from = TOWNS[usize::from(p.chapter) - 1];
            let bend = from.lerp(end, 0.5) + (end - from).normalize().perp() * 10.;
            art.path(&[from, bend, end], 3, 0x092c32);
            art.path(&[from, bend, end], 1, 0xa2986f);
        }
    }
    for edge in hubs.windows(2) {
        let path = [
            edge[0],
            edge[0].lerp(edge[1], 0.5) + (edge[1] - edge[0]).normalize().perp() * 65.,
            edge[1],
        ];
        art.path(&path, 5, 0x172a30);
        art.path(&path, 3, 0xc59255);
        art.path(&path, 1, 0x605339);
    }
    Image::new(
        Extent3d {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            ..default()
        },
        TextureDimension::D2,
        art.0.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[test]
fn labels_do_not_overlap_and_future_chapters_have_no_handles() {
    let mut regions = vec![];
    for point in Point::all() {
        let rect = Rect::from_center_size(
            anchor(&point),
            if point.scene.is_city() {
                vec2(98., 54.)
            } else {
                vec2(88., 30.)
            },
        );
        assert!(rect.min.cmpge(Vec2::ZERO).all() && rect.max.cmple(vec2(576., 348.)).all());
        assert!(
            regions
                .iter()
                .all(|other| rect.intersect(*other).is_empty())
        );
        regions.push(rect);
    }
    assert_eq!(
        regions.len(),
        crate::scene::City::ALL.len() + Region::ALL.len()
    );
}
