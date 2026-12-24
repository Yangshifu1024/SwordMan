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

type StemFilter = (With<Stem>, Without<Stop>, Without<Border>);

pub(super) fn landscape(
    player: Single<(&Hero, &Visit, &Character), With<LocalPlayer>>,
    mut layout: Local<FieldLabels>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    (panels, travel, arenas): (
        Res<crate::panels::Panels>,
        Res<crate::waypoints::Travel>,
        Res<crate::scene::Arenas>,
    ),
    mut labels: Query<(&Stop, &mut Text, &mut Node, &mut BackgroundColor)>,
    mut sides: Query<(&Border, &mut Node), Without<Stop>>,
    mut stems: Query<(&mut Node, &mut UiTransform), StemFilter>,
) {
    let (cam, tr) = *camera;
    let (hero, player, actor) = player.into_inner();
    let region = match player.scene {
        Scene::Field(r) if player.map => Some(r),
        _ => None,
    };
    let screen = cam.logical_viewport_size().unwrap_or_default();
    if region.is_some() {
        let anchor = cam.world_to_viewport(tr, hero.feet(1.)).unwrap_or_default();
        layout.begin(screen, player_tag(anchor, screen, &actor.name));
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
            (
                format!("首领   {}", t.label()),
                crate::wild::sites::leader(r),
            )
        })
    });
    for (Stop(i, stem), mut label, mut node, mut background) in &mut labels {
        let (mut stem, mut rotation) = stems.get_mut(*stem).unwrap();
        if stem.display != Display::None {
            stem.display = Display::None;
        }
        let dest = if let Some(r) = region {
            let field = match *i {
                0 => crate::waypoints::Point::at(player.scene).map(|p| (p.name, p.pos)),
                1 => den.as_ref().map(|(label, pos)| (label.as_str(), *pos)),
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
                background.set_if_neq(BackgroundColor(if region.is_some() {
                    Color::srgb_u8(103, 42, 27)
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

#[test]
fn map_labels_follow_the_authored_stops_without_spilling_into_another_map() {
    for region in Region::ALL {
        let stops = crate::terrain::stops(region);
        if !stops.is_empty() {
            let labels: Vec<_> = (0..label_count()).filter_map(|i| stop(region, i)).collect();
            assert_eq!(labels, stops);
        }
    }
    assert_eq!(stop(Region::Chama, CHAMA.len()), None);
    assert_eq!(stop(Region::Pine, 1), Some(("松烟窑场", vec2(-6., 38.))));
    assert!(crate::terrain::stops(Region::Pine).contains(&("云松栈道", vec2(56., 113.))));
}

#[test]
fn elite_and_boss_markers_match_their_actual_encounters() {
    use crate::wild::Kind::{AxeChief, Boss, Claw, Warden};
    for region in [Region::Pine, Region::Reed, Region::Gorge] {
        let stops = crate::terrain::stops(region);
        assert!(!stops.is_empty(), "no map labels for {region:?}");
        let arena = crate::enemy::Arena::wild(region);
        let mut elites = 0;
        let mut boss_found = false;
        // These are the authored story pins. New deputies have no static pin,
        // and a leader territory appears only as the dynamic label above.
        for enemy in arena
            .mobs
            .iter()
            .filter(|m| matches!(m.kind, AxeChief | Claw | Warden | Boss))
        {
            assert!(enemy.elite());
            elites += 1;
            let point = (enemy.pos - region.origin()).xz();
            assert!(
                stops
                    .iter()
                    .any(|&(name, p)| name == enemy.kind.name() && p.distance(point) < 0.1)
            );
            if enemy.kind == crate::wild::Kind::Boss {
                boss_found = true;
                assert!(point.distance(crate::wild::BOSS_HOME) < 0.1);
            }
        }
        assert_eq!(elites, if region == Region::Gorge { 4 } else { 1 });
        assert_eq!(boss_found, region == Region::Gorge);
    }
}

#[test]
fn field_names_avoid_long_player_tags_and_the_map_controls() {
    for screen in [vec2(960., 540.), vec2(1152., 648.), vec2(1920., 1080.)] {
        let mut labels = FieldLabels::default();
        let center = screen * 0.5;
        let tag = player_tag(center, screen, "青墨听澜破晓长风");
        labels.begin(screen, tag);
        for anchor in [center, center + vec2(12., 7.), screen * vec2(0.5, 0.86)] {
            let size = vec2(64., 22.);
            let at = labels.pin(screen, anchor, size);
            let rect = Rect::from_corners(at, at + size);
            assert!(
                labels.0[..labels.0.len() - 1]
                    .iter()
                    .all(|r| r.intersect(rect).is_empty())
            );
            assert!(rect.min.cmpge(Vec2::ZERO).all() && rect.max.cmple(screen).all());
        }
    }
}

#[test]
fn a_crowded_court_keeps_the_boss_marker_above_the_action_bar() {
    for screen in [vec2(960., 540.), vec2(1152., 648.), vec2(1920., 1080.)] {
        let mut layout = FieldLabels::default();
        let gate = screen * vec2(0.5, 0.83);
        layout.begin(screen, player_tag(gate, screen, "临渊"));
        for size in [
            vec2(183., 22.),
            vec2(38., 22.),
            vec2(64., 22.),
            vec2(64., 22.),
        ] {
            let pos = layout.pin(screen, gate, size);
            let rect = Rect::from_corners(pos, pos + size);
            assert!(
                layout.0[..layout.0.len() - 1]
                    .iter()
                    .all(|r| r.intersect(rect).is_empty())
            );
        }
    }
}

#[test]
fn map_camera_and_sun_ignore_the_character_preview() {
    use bevy::camera::ScalingMode;
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_systems(Update, (crate::view::follow, lens));
    let world = app.world_mut();
    world.spawn((
        LocalPlayer,
        Visit {
            map: true,
            ..Visit::start()
        },
        Hero::in_town(SPAWN),
    ));
    let ortho = || Projection::Orthographic(OrthographicProjection::default_3d());
    let studio = Transform::from_xyz(3., 1., 4.);
    let preview = world.spawn((Camera3d::default(), ortho(), studio)).id();
    let light = world.spawn(DirectionalLight::default()).id();
    let camera = world
        .spawn((WorldCamera, Camera3d::default(), ortho()))
        .id();
    let sun = world.spawn((WorldSun, DirectionalLight::default())).id();

    app.update();
    let world = app.world();
    assert_eq!(*world.get::<Transform>(preview).unwrap(), studio);
    assert_ne!(
        world.get::<Transform>(camera).unwrap().translation,
        Vec3::ZERO
    );
    let map_view = |entity| {
        let Projection::Orthographic(p) = world.get::<Projection>(entity).unwrap() else {
            panic!("orthographic camera required")
        };
        matches!(p.scaling_mode, ScalingMode::AutoMin { .. })
    };
    assert!(map_view(camera));
    assert!(!map_view(preview));
    let near = |entity| {
        world
            .get::<CascadeShadowConfig>(entity)
            .unwrap()
            .minimum_distance
    };
    assert_eq!(near(sun), 80.);
    assert_eq!(near(light), CascadeShadowConfig::default().minimum_distance);
}

#[test]
fn fields_keep_town_framing_across_travel_and_map_toggles() {
    use crate::view::follow;
    use bevy::{camera::ScalingMode, light::CascadeShadowConfigBuilder};
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_systems(Update, (follow, lens));
    let world = app.world_mut();
    let actor = world
        .spawn((LocalPlayer, Visit::start(), Hero::in_town(SPAWN)))
        .id();
    let camera = world
        .spawn((
            WorldCamera,
            Camera3d::default(),
            Projection::Orthographic(OrthographicProjection::default_3d()),
        ))
        .id();
    world.spawn((WorldSun, CascadeShadowConfigBuilder::default().build()));

    // Exercise the actual follow and cached lens systems in the same frame.
    let mut check = |scene: Scene, map: bool, size: (f32, f32), degrees: f32| {
        let mut player = app.world_mut().entity_mut(actor);
        player.insert(Visit {
            scene,
            map,
            ..default()
        });
        player.get_mut::<Hero>().unwrap().reset_to(match scene {
            Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
                Hero::in_city(scene, SPAWN)
            }
            Scene::Field(r) => Hero::field(r, r.entry()),
            Scene::Court(_) | Scene::Trial(..) => Hero::default(),
        });
        app.update();
        let world = app.world();
        let projection = world.get::<Projection>(camera).unwrap();
        let Projection::Orthographic(ortho) = projection else {
            panic!("orthographic camera required")
        };
        let ScalingMode::AutoMin {
            min_width,
            min_height,
        } = ortho.scaling_mode
        else {
            panic!("minimum viewport required")
        };
        assert_eq!((min_width, min_height), size);
        let pose = world.get::<Transform>(camera).unwrap();
        assert!(
            pose.rotation
                .abs_diff_eq(Quat::from_rotation_x(-degrees.to_radians()), 1e-5)
        );
        if !map {
            let feet = world.get::<Hero>(actor).unwrap().feet(1.);
            let focus = pose.translation + *pose.forward() * 25.;
            assert!(
                focus.abs_diff_eq(feet.with_y(1.34 + feet.y * 0.2), 1e-4),
                "{scene:?} feet={feet:?} focus={focus:?}"
            );
        }
    };
    check(Scene::Town, false, (15., 16.2), 47.);
    for r in Region::ALL {
        check(Scene::Field(r), false, (15., 16.2), 47.);
        check(Scene::Field(r), true, (245., 254.), 64.);
        check(Scene::Field(r), false, (15., 16.2), 47.);
        check(Scene::Town, false, (15., 16.2), 47.);
    }
    for city in crate::scene::City::ALL {
        check(city.scene(), false, (15., 16.2), 47.);
        check(city.scene(), true, (188., 144.), 64.);
    }
    check(Scene::Town, false, (15., 16.2), 47.);
    check(Scene::Court(1), false, (10., 10.3), 39.);
    check(Scene::Field(Region::Chama), false, (15., 16.2), 47.);
}
