//! The map uses the same camera, meshes and landmarks as the walkable town.
use super::*;
use crate::{character::LocalPlayer, hud::PlayerName};
use bevy::{camera::ScalingMode, light::CascadeShadowConfig};

pub(super) fn lens(
    visit: Single<&Visit, With<LocalPlayer>>,
    mut camera: Single<&mut Projection, With<Camera3d>>,
    mut shadows: Single<&mut CascadeShadowConfig>,
    mut prior: Local<Option<(bool, bool)>>,
) {
    let mode = (visit.in_town(), visit.map);
    if *prior == Some(mode) {
        return;
    }
    *prior = Some(mode);
    let (min_width, min_height) = if visit.map {
        (188., 144.)
    } else if visit.in_town() {
        (15., 16.2)
    } else {
        (10., 10.3)
    };
    if let Projection::Orthographic(p) = &mut **camera {
        p.scaling_mode = ScalingMode::AutoMin {
            min_width,
            min_height,
        };
    }
    shadows.minimum_distance = if visit.map { 80. } else { 5. };
    shadows.bounds[0] = if visit.map { 280. } else { 43. };
}

#[derive(Component)]
pub(super) struct Key(Option<usize>);

pub(crate) fn setup(cmd: &mut Commands, font: Option<Handle<Font>>) {
    for i in (0..12).map(Some).chain([None]) {
        let bridge = i.is_some_and(|n| n >= 9);
        let label = if let Some(n) = i {
            let site = &SITES[n];
            if font.is_some() { site.name } else { site.en }
        } else if font.is_some() {
            ""
        } else {
            "YOU"
        };
        let mut marker = cmd.spawn((
            Key(i),
            Text::new(label),
            TextFont::from_font_size(if bridge {
                13.
            } else if i.is_some() {
                15.
            } else {
                17.
            })
            .with_font(font.clone().unwrap_or_default()),
            TextColor(Color::srgb_u8(255, 239, 182)),
            TextLayout::no_wrap(),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                padding: UiRect::axes(px(8), px(3)),
                ..default()
            },
            BackgroundColor(if bridge {
                Color::srgba_u8(12, 87, 87, 226)
            } else if i.is_some() {
                Color::srgba_u8(15, 39, 47, 229)
            } else {
                Color::srgb_u8(176, 55, 23)
            }),
        ));
        if i.is_none() {
            marker.insert(PlayerName("◆ "));
        }
    }
}
pub(super) fn labels(
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut query: Query<(&Key, &mut Node)>,
) {
    let (hero, visit) = player.into_inner();
    let (cam, tr) = *camera;
    for (key, mut node) in &mut query {
        if !visit.map {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        }
        let (target, offset) = if let Some(i) = key.0 {
            let p = SITES[i].p;
            (
                ORIGIN + at(p.x, p.y),
                vec2(
                    if SITES[i].name.chars().count() == 4 {
                        -38.
                    } else {
                        -31.
                    },
                    if i >= 9 {
                        -34.
                    } else if i == 1 {
                        7.
                    } else {
                        -11.
                    },
                ),
            )
        } else {
            (hero.feet(1.), vec2(-10., -30.))
        };
        if let Ok(p) = cam.world_to_viewport(tr, target) {
            node.display = Display::Flex;
            node.left = px(p.x + offset.x);
            node.top = px(p.y + offset.y);
        }
    }
}
