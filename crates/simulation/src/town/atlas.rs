//! The map uses the same camera, meshes and landmarks as the walkable town.
use super::*;
use crate::{
    character::{Character, LocalPlayer},
    hud::PlayerName,
    view::{WorldCamera, WorldSun},
};
use bevy::light::CascadeShadowConfig;

pub(super) fn lens(
    visit: Single<&Visit, With<LocalPlayer>>,
    mut camera: Single<&mut Projection, With<WorldCamera>>,
    mut shadows: Single<&mut CascadeShadowConfig, With<WorldSun>>,
    mut prior: Local<Option<crate::view::CameraMode>>,
) {
    let mode = visit.camera_mode();
    if *prior == Some(mode) {
        return;
    }
    *prior = Some(mode);
    if let Projection::Orthographic(p) = &mut **camera {
        p.scaling_mode = mode.scale();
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
    // One road marker, one dynamic leader territory and the authored stops.
    for i in 0..label_count() + 2 {
        let stem = cmd
            .spawn((
                Stem,
                GlobalZIndex(-10),
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    width: px(2.),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(255, 224, 146, 221)),
                Pickable::IGNORE,
            ))
            .id();
        cmd.spawn((
            Stop(i, stem),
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
    for i in 0..3 {
        let stem = cmd
            .spawn((
                MateStem,
                GlobalZIndex(-9),
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    width: px(2.),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(94, 214, 255, 224)),
                Pickable::IGNORE,
                bevy::ui::FocusPolicy::Pass,
            ))
            .id();
        cmd.spawn((
            Mate(i, stem),
            GlobalZIndex(1),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                padding: UiRect::axes(px(7), px(2)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(16, 86, 120, 238)),
            BorderColor::all(Color::srgb_u8(94, 214, 255)),
            Text::default(),
            TextLayout::no_wrap(),
            TextColor(Color::srgb_u8(232, 249, 255)),
            TextFont::from_font_size(13.5).with_font(font.clone().unwrap_or_default()),
            Pickable::IGNORE,
            bevy::ui::FocusPolicy::Pass,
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
    player: Single<(&Hero, &Visit, &Character), With<LocalPlayer>>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut query: Query<(&Key, &mut Node, &mut Text)>,
) {
    let (hero, visit, actor) = player.into_inner();
    let (cam, tr) = *camera;
    for (key, mut node, mut label) in &mut query {
        if !visit.map || !visit.in_town() && key.0.is_some() {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        }
        let (target, offset) = if let Some(i) = key.0 {
            let sites = super::sites(visit.scene);
            let p = sites[i].p;
            let name = if i == 1 {
                format!("◆ {}", sites[i].name)
            } else {
                sites[i].name.to_owned()
            };
            label.set_if_neq(Text::new(name));
            (
                visit.scene.origin() + at(p.x, p.y),
                vec2(
                    if sites[i].name.chars().count() == 4 {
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
            let mut pos = p + offset;
            if matches!(visit.scene, Scene::Field(_))
                && let Some(screen) = cam.logical_viewport_size()
            {
                pos = player_tag(p, screen, &actor.name).min;
            }
            node.display = Display::Flex;
            node.left = px(pos.x);
            node.top = px(pos.y);
        }
    }
}

#[derive(Component)]
pub(super) struct Border(bool);
#[derive(Component)]
pub(super) struct Stop(usize, Entity);
#[derive(Component)]
pub(super) struct Stem;
#[derive(Component)]
pub(super) struct Mate(usize, Entity);
#[derive(Component)]
pub(super) struct MateStem;
pub(crate) const CHAMA: [(&str, Vec2); 10] = [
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

fn label_count() -> usize {
    Region::ALL
        .into_iter()
        .map(|r| crate::terrain::stops(r).len())
        .fold(CHAMA.len(), usize::max)
}

fn stop(r: Region, i: usize) -> Option<(&'static str, Vec2)> {
    match r {
        Region::Chama => CHAMA.get(i).copied(),
        _ => crate::terrain::stops(r).get(i).copied(),
    }
}

// Atlas tags are unscaled logical pixels. The HUD scales relative to its
// design viewport, so keep its bands clear even on a narrow window.
fn player_tag(anchor: Vec2, screen: Vec2, name: &str) -> Rect {
    let unit = crate::hud::scale(screen);
    let size = vec2(44. + 17. * name.chars().count() as f32, 29.);
    let top = 50. * unit;
    let bottom = (screen.y - 126. * unit - size.y).max(top);
    let pos = vec2(
        (anchor.x - 10.).clamp(0., (screen.x - size.x).max(0.)),
        (anchor.y - 33.).clamp(top, bottom),
    );
    Rect::from_corners(pos, pos + size)
}

#[derive(Default)]
pub(super) struct FieldLabels(Vec<Rect>);

impl FieldLabels {
    fn begin(&mut self, screen: Vec2, player: Rect) {
        let unit = crate::hud::scale(screen);
        let (x, y) = (screen.x * 0.5, screen.y);
        self.0.clear();
        self.0.extend([
            player.inflate(2.),
            Rect::new(0., 0., 286. * unit, 112. * unit),
            Rect::new(x - 202. * unit, 0., x + 202. * unit, 49. * unit),
            Rect::new(screen.x - 350. * unit, 0., screen.x, 121. * unit),
            Rect::new(x - 165. * unit, y - 126. * unit, x + 165. * unit, y),
            Rect::new(0., y - 90. * unit, screen.x, y),
        ]);
    }

    fn pin(&mut self, screen: Vec2, anchor: Vec2, size: Vec2) -> Vec2 {
        let base = anchor - size * 0.5;
        let bounds = (screen - size).max(Vec2::ZERO);
        let mut pos = base.clamp(Vec2::ZERO, bounds);
        // At the sealed courts several labels lie on a single north/south
        // axis just above the hotbar. Allow a second column on either side.
        let mut cost = f32::INFINITY;
        for col in [0., 1., -1., 2., -2.] {
            for row in [0., 1., -1., 2., -2., 3., -3., 4., -4., 5., -5., 6., -6.] {
                let p = (base + vec2(col * (size.x + 5.), row * 25.)).clamp(Vec2::ZERO, bounds);
                let distance = p.distance_squared(base);
                if distance >= cost {
                    continue;
                }
                let rect = Rect::from_corners(p, p + size);
                if self.0.iter().all(|other| other.intersect(rect).is_empty()) {
                    pos = p;
                    cost = distance;
                    break;
                }
            }
            if cost == 0. {
                break;
            }
        }
        self.0.push(Rect::from_corners(pos, pos + size).inflate(2.));
        pos
    }
}

type StemFilter = (
    With<Stem>,
    Without<Stop>,
    Without<Border>,
    Without<Mate>,
    Without<MateStem>,
);
type MateStemFilter = (
    With<MateStem>,
    Without<Stop>,
    Without<Border>,
    Without<Mate>,
    Without<Stem>,
);
type MateFilter = (
    Without<Stop>,
    Without<Border>,
    Without<Stem>,
    Without<MateStem>,
);
type StopFilter = (
    Without<Border>,
    Without<Stem>,
    Without<Mate>,
    Without<MateStem>,
);
type BorderFilter = (
    Without<Stop>,
    Without<Stem>,
    Without<Mate>,
    Without<MateStem>,
);

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn landscape(
    player: Single<(&Hero, &Visit, &Character, &crate::progression::Progress), With<LocalPlayer>>,
    mut layout: Local<FieldLabels>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    (panels, travel, arenas): (
        Res<crate::panels::Panels>,
        Res<crate::waypoints::Travel>,
        Res<crate::scene::Arenas>,
    ),
    net: Option<Res<crate::multiplayer::Network>>,
    mut labels: Query<
        (
            &Stop,
            &mut Text,
            &mut TextColor,
            &mut Node,
            &mut BackgroundColor,
        ),
        StopFilter,
    >,
    mut mates: Query<(&Mate, &mut Text, &mut Node, &mut BorderColor), MateFilter>,
    mut sides: Query<(&Border, &mut Node), BorderFilter>,
    mut stems: Query<(&mut Node, &mut UiTransform), StemFilter>,
    mut mate_stems: Query<(&mut Node, &mut UiTransform), MateStemFilter>,
) {
    let (cam, tr) = *camera;
    let (hero, player, actor, progress) = player.into_inner();
    let region = match player.scene {
        Scene::Field(r) if player.map => Some(r),
        _ => None,
    };
    let screen = cam.logical_viewport_size().unwrap_or_default();
    if player.map {
        let anchor = cam.world_to_viewport(tr, hero.feet(1.)).unwrap_or_default();
        layout.begin(screen, player_tag(anchor, screen, &actor.name));
    }
    let party_entries = net
        .as_deref()
        .filter(|_| player.map)
        .into_iter()
        .flat_map(|net| {
            net.party_mates()
                .iter()
                .filter(|m| m.line == net.line() && m.scene == player.scene)
        });
    for (Mate(i, stem), mut label, mut node, mut border) in &mut mates {
        let (mut stem, mut rotation) = mate_stems.get_mut(*stem).unwrap();
        if stem.display != Display::None {
            stem.display = Display::None;
        }
        let Some(mate) = party_entries.clone().nth(*i) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let Some(world_feet) = mate.world_feet else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let Ok(p) = cam.world_to_viewport(tr, world_feet) else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let text = format!("{}{}", if mate.leader { "★ " } else { "◆ " }, mate.name);
        let size = vec2(
            18. + text
                .chars()
                .map(|c| if c.is_ascii() { 8. } else { 13.5 })
                .sum::<f32>(),
            24.,
        );
        let pos = layout.pin(screen, p + vec2(0., -18.), size);
        node.display = Display::Flex;
        node.left = px(pos.x);
        node.top = px(pos.y);
        border.set_if_neq(BorderColor::all(if mate.leader {
            Color::srgb_u8(255, 214, 132)
        } else {
            Color::srgb_u8(94, 214, 255)
        }));
        let edge = p.clamp(pos, pos + size);
        let delta = edge - p;
        let length = delta.length();
        if length > 1. {
            let middle = p.midpoint(edge);
            stem.display = Display::Flex;
            stem.left = px(middle.x.round() - 1.);
            stem.top = px(middle.y - length * 0.5);
            stem.height = px(length);
            rotation.set_if_neq(UiTransform::from_rotation(Rot2::radians(
                (-delta.x).atan2(delta.y),
            )));
        }
        if label.0 != text {
            label.0 = text;
        }
    }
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
    let den = region.and_then(|r| {
        crate::compass::Territory::known(player.scene, &travel, &arenas).map(|t| {
            let (name, level, state) = t.label();
            (
                format!("首领   {name}  Lv.{level}   {state}"),
                crate::wild::sites::leader(r),
                crate::hud::enemy_level_color(progress.level, level),
            )
        })
    });
    for (Stop(i, stem), mut label, mut color, mut node, mut background) in &mut labels {
        let (mut stem, mut rotation) = stems.get_mut(*stem).unwrap();
        if stem.display != Display::None {
            stem.display = Display::None;
        }
        let dest = if let Some(r) = region {
            let field = match *i {
                0 => crate::waypoints::Point::at(player.scene).map(|p| (p.name, p.pos)),
                1 => den.as_ref().map(|(label, pos, _)| (label.as_str(), *pos)),
                n => stop(r, n - 2),
            };
            field.map(|(n, p)| (n, r.origin() + at(p.x, p.y), *i == 0))
        } else if player.map
            && player.in_town()
            && let Some(r) = player.scene.gates().nth(*i)
        {
            let p = r.gate();
            Some((
                r.name(),
                player.scene.origin() + at(p.x, p.y),
                panels.mark == Some(r),
            ))
        } else {
            None
        };
        if let Some((name, pos, mark)) = dest
            && let Ok(p) = cam.world_to_viewport(tr, pos)
        {
            node.display = Display::Flex;
            if *i == 1 {
                color.set_if_neq(TextColor(
                    den.as_ref().map_or(Color::srgb_u8(245, 212, 134), |d| d.2),
                ));
                background.set_if_neq(BackgroundColor(if region.is_some() {
                    Color::srgb_u8(48, 24, 22)
                } else {
                    Color::srgba_u8(8, 29, 32, 221)
                }));
            }
            let size = vec2(
                12. + name
                    .chars()
                    .map(|c| match c {
                        ' ' | '.' | ':' => 4.,
                        c if c.is_ascii() => 8.,
                        _ => 13.,
                    })
                    .sum::<f32>()
                    + if mark { 18. } else { 0. },
                22.,
            );
            let pos = if region.is_some() {
                layout.pin(screen, p, size)
            } else {
                p - size * 0.5
            };
            node.left = px(pos.x);
            node.top = px(pos.y);
            // A label displaced around another tag or the HUD still points
            // to its true location. Keep these lines behind the HUD.
            let edge = p.clamp(pos, pos + size);
            let delta = edge - p;
            let length = delta.length();
            if length > 1. {
                let middle = p.midpoint(edge);
                stem.display = Display::Flex;
                stem.left = px(middle.x.round() - 1.);
                stem.top = px(middle.y - length * 0.5);
                stem.height = px(length);
                rotation.set_if_neq(UiTransform::from_rotation(Rot2::radians(
                    (-delta.x).atan2(delta.y),
                )));
            }
            if mark {
                label.set_if_neq(Text::new(format!("◆ {name}")));
            } else if label.0 != name {
                label.0 = name.into();
            }
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
}

#[cfg(test)]
mod tests;
