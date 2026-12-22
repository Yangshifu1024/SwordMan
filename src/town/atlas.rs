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
        if visit.in_town() {
            (188., 144.)
        } else {
            (245., 254.)
        }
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
    for side in [false, true] {
        cmd.spawn((
            Border(side),
            GlobalZIndex(-20),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(12, 32, 39)),
        ));
    }
    for i in 0..CHAMA.len() {
        cmd.spawn((
            Stop(i),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                padding: UiRect::axes(px(6), px(2)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(8, 29, 32, 221)),
            Text::default(),
            TextLayout::no_wrap(),
            TextColor(Color::srgb_u8(245, 212, 134)),
            TextFont::from_font_size(13.).with_font(font.clone().unwrap_or_default()),
        ));
    }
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
        if !visit.map || !visit.in_town() && key.0.is_some() {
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

#[derive(Component)]
pub(super) struct Border(bool);
#[derive(Component)]
pub(super) struct Stop(usize);
const CHAMA: [(&str, Vec2); 10] = [
    ("青墨镇", vec2(0., 9.)),
    ("断辕坡", vec2(-19., 47.)),
    ("云脚茶田", vec2(-70., 64.)),
    ("歇马棚", vec2(8., 89.)),
    ("古道松林", vec2(50., 80.)),
    ("响石桥", vec2(-25., 146.)),
    ("芦花浅滩", vec2(65., 146.)),
    ("驿外营地", vec2(19., 176.)),
    ("落铃驿", vec2(3., 201.)),
    ("马夫", vec2(6., 223.)),
];

fn stop(r: Region, i: usize) -> Option<(&'static str, Vec2)> {
    if r == Region::Chama {
        return Some(CHAMA[i]);
    }
    match i {
        0 => Some(CHAMA[0]),
        1 => Some((r.name(), vec2(-6., 38.))),
        2 if r == Region::Reed => Some(("码头", vec2(15., 19.))),
        3 => Some(("山道", vec2(-32., 84.))),
        4 => Some(("营地", vec2(38., 163.))),
        5 => Some((
            match r {
                Region::Gorge => "沉砚妖王",
                Region::Reed => "重甲水匪",
                _ => "山匪头目",
            },
            vec2(6., 220.),
        )),
        _ => None,
    }
}
pub(super) fn landscape(
    player: Single<&Visit, With<LocalPlayer>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    panels: Res<crate::panels::Panels>,
    mut labels: Query<(&Stop, &mut Text, &mut Node)>,
    mut sides: Query<(&Border, &mut Node), Without<Stop>>,
) {
    let (cam, tr) = *camera;
    let region = match player.scene {
        Scene::Field(r) if player.map => Some(r),
        _ => None,
    };
    for (side, mut node) in &mut sides {
        if region.is_some()
            && let Some(view) = cam.logical_viewport_size()
        {
            let width = (view.x * 0.5 - 0.417 * view.y).max(0.);
            node.width = px(width);
            if side.0 {
                node.left = px(0.)
            } else {
                node.right = px(0.)
            }
            node.display = Display::Flex;
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
    for (Stop(i), mut label, mut node) in &mut labels {
        let dest = if let Some(r) = region {
            stop(r, *i).map(|(n, p)| (n, r.origin() + at(p.x, p.y)))
        } else if player.map && player.in_town() && *i < 4 {
            let r = Region::ALL[*i];
            let p = r.gate();
            let name = if panels.mark == Some(r) {
                match r {
                    Region::Chama => "◆ 茶马古道",
                    Region::Pine => "◆ 松烟岭",
                    Region::Reed => "◆ 白芦渡",
                    Region::Gorge => "◆ 沉砚峡",
                }
            } else {
                r.name()
            };
            Some((name, ORIGIN + at(p.x, p.y)))
        } else {
            None
        };
        if let Some((name, pos)) = dest
            && let Ok(p) = cam.world_to_viewport(tr, pos)
        {
            node.display = Display::Flex;
            node.left = px(p.x - 23.);
            node.top = px(p.y - 11.);
            if label.0 != name {
                label.0 = name.into();
            }
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
}
