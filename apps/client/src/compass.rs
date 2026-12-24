//! A north-up local chart. Static roads and live markers share map-local
//! metres, with a single texture instead of one UI entity per enemy.
pub(crate) mod preview;
mod world;
use crate::{
    character::LocalPlayer,
    enemy::Arena,
    movement::Hero,
    panels::Panels,
    progression::Progress,
    quests::{Npc, Quests},
    residents,
    scene::{Arenas, Region, Scene},
    settings::{Menu, Settings},
    town::{self, Visit},
};
use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::FocusPolicy,
};
pub(crate) use world::navigate;

const WIDTH: usize = 216;
const HEIGHT: usize = 120;
const CENTER: Vec2 = vec2(WIDTH as f32 / 2., HEIGHT as f32 / 2.);
const GOLD: Color = Color::srgb_u8(254, 216, 146);
const JADE: Color = Color::srgb_u8(110, 240, 219);
const GREEN: Color = Color::srgb_u8(135, 255, 148);
const PAPER: Color = Color::srgb_u8(240, 238, 212);

/// Both charts present the same simulation state, even when the field has
/// never been instantiated in this session. The atlas freezes game time.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Territory {
    region: Region,
    seconds: u16,
}

impl Territory {
    pub(crate) fn known(
        scene: Scene,
        travel: &crate::waypoints::Travel,
        arenas: &Arenas,
    ) -> Option<Self> {
        let Scene::Field(region) = scene else {
            return None;
        };
        travel.knows_territory(region).then(|| Self {
            region,
            seconds: arenas.leader_wait(region).div_ceil(60),
        })
    }

    pub(crate) fn label(self) -> String {
        let (kind, level) = self.region.leader();
        let name = kind.name();
        match self.seconds {
            0 => format!("{name}  Lv.{level}   存活"),
            n => format!("{name}  Lv.{level}   {}:{:02}", n / 60, n % 60),
        }
    }
}

#[derive(Component)]
struct Compass;
#[derive(Component)]
struct Chart;
#[derive(Component)]
enum Line {
    Region,
    Nearby,
    Task,
    Goal,
}

pub fn install(app: &mut App) {
    world::install(app);
    app.add_systems(
        Update,
        update
            .run_if(not(resource_exists::<crate::loading::Loading>))
            .run_if(not(resource_exists::<crate::login::Login>)),
    );
}

pub fn setup(cmd: &mut ChildSpawnerCommands, font: Handle<Font>) {
    cmd.spawn((
        Compass,
        Node {
            position_type: PositionType::Absolute,
            right: px(14.),
            top: px(12.),
            width: px(WIDTH as f32 + 2.),
            flex_direction: FlexDirection::Column,
            border: UiRect::all(px(1.)),
            padding: UiRect::axes(Val::ZERO, px(4.)),
            ..default()
        },
        Visibility::Hidden,
        BackgroundColor(Color::srgba_u8(6, 29, 37, 237)),
        BorderColor::all(Color::srgba_u8(224, 186, 110, 201)),
        Pickable::IGNORE,
        FocusPolicy::Pass,
    ))
    .with_children(|ui| {
        for (role, size) in [
            (Line::Region, 15.),
            (Line::Nearby, 13.),
            (Line::Task, 15.),
            (Line::Goal, 13.),
        ] {
            let header = matches!(role, Line::Region);
            if matches!(role, Line::Task) {
                ui.spawn((
                    Node {
                        height: px(1.),
                        margin: UiRect::axes(px(8.), px(3.)),
                        ..default()
                    },
                    BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
                        GOLD.into(),
                        Color::srgba_u8(204, 185, 123, 58).into(),
                    ]))]),
                ));
            }
            ui.spawn((
                role,
                Text::default(),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(size),
                    ..default()
                },
                TextColor(PAPER),
                Node {
                    margin: UiRect::axes(px(8.), px(2.)),
                    ..default()
                },
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ));
            if header {
                ui.spawn((
                    Chart,
                    world::Action::Open,
                    bevy::ui::RelativeCursorPosition::default(),
                    ImageNode::default().with_mode(NodeImageMode::Stretch),
                    Node {
                        width: px(WIDTH as f32),
                        height: px(HEIGHT as f32),
                        ..default()
                    },
                    Pickable::IGNORE,
                    FocusPolicy::Pass,
                ));
            }
        }
    });
}

#[derive(Default)]
struct Refresh {
    scene: Option<Scene>,
    next: f64,
    image: Option<Handle<Image>>,
    pixels: Vec<u8>,
    ground: Vec<u8>,
    centre: Option<(Scene, Vec2)>,
}

impl Refresh {
    // Terrain and roads depend only on this exact view. Enemies, gates,
    // quest targets and the player's heading are always painted on top.
    fn chart(&mut self, scene: Scene, focus: Vec2) -> Map<'_> {
        if self.centre != Some((scene, focus)) {
            self.ground.resize(WIDTH * HEIGHT * 4, 0);
            Map::new(&mut self.ground, scene, focus).ground();
            self.centre = Some((scene, focus));
        }
        self.pixels.clone_from(&self.ground);
        Map::new(&mut self.pixels, scene, focus)
    }
}

fn update(
    player: Single<(&Hero, &Visit, &Progress, &Quests), With<LocalPlayer>>,
    (arenas, travel): (Res<Arenas>, Res<crate::waypoints::Travel>),
    (panels, menu, settings): (Res<Panels>, Res<Menu>, Res<Settings>),
    (time, mut refresh): (Res<Time<Real>>, Local<Refresh>),
    mut visible: Single<&mut Visibility, With<Compass>>,
    (mut image_node, mut images): (Single<&mut ImageNode, With<Chart>>, ResMut<Assets<Image>>),
    mut labels: Query<(&Line, &mut Text, &mut TextColor)>,
) {
    let (hero, visit, progress, quests) = player.into_inner();
    if visit.map || menu.blocks_game() || panels.blocks() {
        visible.set_if_neq(Visibility::Hidden);
        refresh.scene = None;
        return;
    }
    visible.set_if_neq(Visibility::Inherited);
    let scene = visit.scene;
    let now = time.elapsed_secs_f64();
    if refresh.scene == Some(scene) && now < refresh.next && !settings.is_changed() {
        return;
    }
    refresh.scene = Some(scene);
    refresh.next = now + 1. / 20.;
    let arena = arenas.get(scene);
    let focus = hero.feet(1.).xz() - origin(scene);
    let destination = quests.destination_at(visit.home());
    let (quest, goal) = quests
        .tracker_at(visit.home(), progress.level)
        .unwrap_or(("任务列表", String::new()));
    let quest_color = if destination.is_some() { GREEN } else { GOLD };
    let map = match scene {
        Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => scene.home().name(),
        Scene::Field(r) => r.name(),
        Scene::Trial(_, t) => t.name(),
        Scene::Court(_) => crate::quests::Npc::Coach.at(visit.home()).1,
    };

    for (role, mut text, mut color) in &mut labels {
        let (content, tint) = match role {
            Line::Region
                if matches!(scene, Scene::Court(_) | Scene::Trial(..)) && !travel.is_tour() =>
            {
                (format!("{map}     ·     ↑ 北"), GOLD)
            }
            Line::Region => (
                format!("{map}    ↑ 北      [ {} ] 地图", settings.key_label(17)),
                GOLD,
            ),
            Line::Task if matches!(scene, Scene::Trial(..)) => (
                format!(
                    "{}  交互     {}  回镇",
                    settings.key_label(10),
                    settings.key_label(12)
                ),
                GOLD,
            ),
            Line::Goal if matches!(scene, Scene::Trial(..)) => ("金标为机关或营地".into(), PAPER),
            Line::Nearby => (
                annotation(
                    scene,
                    focus,
                    panels.mark.filter(|r| r.city().home() == scene.home()),
                    destination,
                    arena,
                ),
                JADE,
            ),
            Line::Task => (
                format!("◆  {quest}    [ {} ]", settings.key_label(16)),
                quest_color,
            ),
            Line::Goal => (
                goal.replace("级   ", "级\n"),
                if destination.is_some() { GREEN } else { PAPER },
            ),
        };
        text.set_if_neq(Text::new(content));
        color.set_if_neq(TextColor(tint));
    }

    let mut map = refresh.chart(scene, focus);
    map.markers(
        arena,
        hero.combat.face,
        panels.mark.filter(|r| r.city().home() == scene.home()),
        destination,
        quests.north_open(),
    );
    if let Some(p) = crate::waypoints::Point::at(scene) {
        let pos = map.point(p.pos);
        map.diamond(pos, 7, DARK);
        map.diamond(pos, 6, if travel.known(scene) { 0x60f4e9 } else { BRASS });
        map.diamond(pos, 4, DARK);
        if travel.known(scene) {
            map.diamond(pos, 2, 0x60f4e9);
        }
        map.player(hero.combat.face);
    }
    if let Some(handle) = &refresh.image {
        if images.get(handle).and_then(|i| i.data.as_ref()) != Some(&refresh.pixels)
            && let Some(mut image) = images.get_mut(handle)
        {
            image
                .data
                .as_mut()
                .unwrap()
                .copy_from_slice(&refresh.pixels);
        }
    } else {
        let handle = images.add(Image::new(
            Extent3d {
                width: WIDTH as u32,
                height: HEIGHT as u32,
                ..default()
            },
            TextureDimension::D2,
            refresh.pixels.clone(),
            TextureFormat::Rgba8UnormSrgb,
            default(),
        ));
        image_node.image = handle.clone();
        refresh.image = Some(handle);
    }
}

fn origin(scene: Scene) -> Vec2 {
    match scene {
        Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => scene.origin().xz(),
        Scene::Field(r) => r.origin().xz(),
        Scene::Trial(_, t) => t.origin().xz(),
        Scene::Court(_) => Vec2::ZERO,
    }
}

fn annotation(
    scene: Scene,
    focus: Vec2,
    mark: Option<Region>,
    destination: Option<Npc>,
    arena: &Arena,
) -> String {
    let distance = |name: &str, p: Vec2| format!("◆  {name}    {:.0} 米", p.distance(focus));
    match scene {
        Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
            if let Some(npc) = destination {
                return distance(npc.at(scene.home()).0, npc.position());
            }
            if let Some(r) = mark {
                return distance(r.name(), r.gate());
            }
            if let Some(npc) = Npc::ALL
                .into_iter()
                .filter(|n| n.position().distance(focus) <= 14.)
                .min_by(|a, b| {
                    a.position()
                        .distance_squared(focus)
                        .total_cmp(&b.position().distance_squared(focus))
                })
            {
                return distance(npc.at(scene.home()).0, npc.position());
            }
            if let Some(r) = scene.gate_at(focus) {
                return format!("城门  ·  通往{}", r.name());
            }
            town::nearest_in(scene, focus).name.into()
        }
        Scene::Field(r) => {
            if destination.is_some() || mark.is_some_and(|m| m != r) {
                return distance(&format!("回{}", r.city().home().name()), r.entry());
            }
            if r == Region::Chama && focus.distance(residents::DRIVER) < 21. {
                return distance("落铃驿马夫", residents::DRIVER);
            }
            if r == Region::Reed && focus.distance(residents::FERRY) < 16. {
                return distance("渡船", residents::FERRY);
            }
            let count = arena
                .mobs
                .iter()
                .filter(|m| {
                    m.hp > 0 && (m.pos.xz() - origin(scene)).distance_squared(focus) <= 20. * 20.
                })
                .count();
            // Keep delivery, transport and return-to-town guidance above
            // nearby landmarks. Use the same local metres as the atlas.
            if let Some(&(name, _)) = crate::terrain::stops(r)
                .iter()
                .filter(|(_, point)| point.distance_squared(focus) <= 20. * 20.)
                .min_by(|(_, a), (_, b)| {
                    a.distance_squared(focus)
                        .total_cmp(&b.distance_squared(focus))
                })
            {
                return format!("{name}  ·  20 米内敌人 {count}");
            }
            format!("方圆 20 米    敌人 {count}")
        }
        Scene::Trial(..) => format!("场上敌人   {}", arena.remaining()),
        Scene::Court(_) => format!("演武场    守卫 {}", arena.remaining()),
    }
}

const LANDMARK: u32 = 0xc8daa7;
const BRASS: u32 = 0xffcf76;
const DONE: u32 = 0x86ff8c;
const WATER: u32 = 0x15415b;
const DARK: u32 = 0x08202b;
const ROAD: u32 = 0x557063;
const DECK: u32 = 0xad8550;

struct Map<'a> {
    pixels: &'a mut [u8],
    scene: Scene,
    focus: Vec2,
    scale: f32,
}

impl<'a> Map<'a> {
    fn new(pixels: &'a mut [u8], scene: Scene, focus: Vec2) -> Self {
        let scale = match scene {
            Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => 2.6,
            Scene::Field(_) => 3.,
            Scene::Court(_) => 6.,
            Scene::Trial(_, t) => 70. / t.radius(),
        };
        Self {
            pixels,
            scene,
            focus,
            scale,
        }
    }

    fn point(&self, p: Vec2) -> Vec2 {
        CENTER + (p - self.focus) * self.scale
    }

    /// Keep off-screen directions at the chart's rim with the correct bearing.
    fn bearing(&self, p: Vec2) -> Vec2 {
        let offset = self.point(p) - CENTER;
        let ratio = (offset.abs() / (CENTER - Vec2::splat(9.))).max_element();
        CENTER + offset / ratio.max(1.)
    }

    fn put(&mut self, x: i32, y: i32, color: u32) {
        if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
            let index = (y as usize * WIDTH + x as usize) * 4;
            self.pixels[index..index + 4].copy_from_slice(&((color << 8) | 255).to_be_bytes());
        }
    }

    fn diamond(&mut self, point: Vec2, radius: i32, color: u32) {
        let p = point.round().as_ivec2();
        if !(p - CENTER.as_ivec2())
            .abs()
            .cmple(CENTER.as_ivec2() + IVec2::splat(radius))
            .all()
        {
            return;
        }
        for y in -radius..=radius {
            let w = radius - y.abs();
            for x in -w..=w {
                self.put(p.x + x, p.y + y, color);
            }
        }
    }

    fn npc(&mut self, local: Vec2) {
        let p = self.point(local);
        self.diamond(p, 6, DARK);
        self.diamond(p, 5, BRASS);
        self.diamond(p, 3, 0x37dcc4);
        self.diamond(p, 1, DARK);
    }

    fn gate(&mut self, p: Vec2, color: u32) {
        let p = p.round().as_ivec2();
        for x in -6_i32..=6 {
            for y in -4..=4 {
                if y <= -3 || (3..=4).contains(&x.abs()) || y == -1 && x.abs() < 4 {
                    self.put(p.x + x, p.y + y, color);
                }
            }
        }
    }

    fn target(&mut self, p: Vec2, color: u32) {
        let p = self.bearing(p);
        self.diamond(p, 8, DARK);
        self.diamond(p, 7, color);
        self.diamond(p, 4, DARK);
        self.diamond(p, 2, color);
    }

    fn player(&mut self, face: Vec2) {
        for y in -10..=10 {
            for x in -10..=10 {
                let d = vec2(x as f32, y as f32);
                let z = d.dot(face);
                let side = d.perp_dot(face).abs();
                let edge = (side * 1.9 + z - 8.).max(-z - 3. - side * 0.55);
                if edge <= 1.5 {
                    let color = if edge > 0. {
                        DARK
                    } else if side < 2. {
                        0xfff7de
                    } else {
                        0x60f4e9
                    };
                    self.put(x + CENTER.x as i32, y + CENTER.y as i32, color);
                }
            }
        }
    }

    fn road(&mut self, a: Vec2, b: Vec2, width: f32, color: u32) {
        let (a, b) = (self.point(a), self.point(b));
        let d = b - a;
        let radius = width * self.scale * 0.32;
        let min = (a.min(b) - Vec2::splat(radius)).as_ivec2().max(IVec2::ZERO);
        let max = (a.max(b) + Vec2::splat(radius))
            .as_ivec2()
            .min((CENTER * 2.).as_ivec2() - IVec2::ONE);
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                let p = vec2(x as f32, y as f32) - a;
                let t = (p.dot(d) / d.length_squared()).clamp(0., 1.);
                if (p - d * t).length_squared() <= radius * radius {
                    // Rounded trail ends must not extend the walkable bank.
                    let i = (y as usize * WIDTH + x as usize) * 4;
                    if self.pixels[i..i + 4] != ((WATER << 8) | 255).to_be_bytes() {
                        self.put(x, y, color);
                    }
                }
            }
        }
    }

    fn ground(&mut self) {
        for y in 0..HEIGHT as i32 {
            for x in 0..WIDTH as i32 {
                let local = self.focus + (vec2(x as f32, y as f32) - CENTER) / self.scale;
                self.put(x, y, surface(self.scene, local));
            }
        }
        if let Scene::Field(r) = self.scene {
            for &(track, width) in crate::terrain::routes(r) {
                for edge in track.windows(2) {
                    self.road(edge[0], edge[1], width, ROAD);
                }
            }
            if let Some((track, width)) = crate::terrain::raised_route(r) {
                for edge in track.windows(2) {
                    self.road(edge[0], edge[1], width, DECK);
                }
            }
            // Place landmarks below live enemy and NPC markers. The first
            // stop is the town gate, already drawn with an off-screen bearing.
            for &(_, local) in crate::terrain::stops(r).iter().skip(1) {
                let p = self.point(local);
                self.diamond(p, 5, DARK);
                self.diamond(p, 4, LANDMARK);
                self.diamond(p, 2, DARK);
            }
        }
    }

    fn markers(
        &mut self,
        arena: &Arena,
        face: Vec2,
        mark: Option<Region>,
        destination: Option<Npc>,
        north_open: bool,
    ) {
        for mob in &arena.mobs {
            if mob.hp <= 0 {
                continue;
            }
            let p = self.point(mob.pos.xz() - origin(self.scene));
            if mob.kind.is_leader() {
                self.diamond(p, 8, DARK);
                self.diamond(p, 7, BRASS);
                self.diamond(p, 5, DARK);
                self.diamond(p, 3, 0xff4a54);
            } else if mob.elite() {
                self.diamond(p, 6, DARK);
                self.diamond(p, 5, BRASS);
                self.diamond(p, 3, 0xff4a54);
            } else {
                self.diamond(p, 3, DARK);
                self.diamond(p, 2, 0xff7760);
            }
        }
        match self.scene {
            Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
                for r in self.scene.gates() {
                    self.gate(
                        self.point(r.gate()),
                        if r == Region::Gorge && !north_open {
                            0xa08c82
                        } else {
                            BRASS
                        },
                    );
                }
                for npc in Npc::ALL {
                    self.npc(npc.position());
                }
                if let Some(r) = mark {
                    self.target(r.gate(), BRASS);
                }
                if let Some(npc) = destination {
                    self.target(npc.position(), DONE);
                }
            }
            Scene::Field(r) => {
                if r == Region::Chama {
                    self.npc(residents::DRIVER);
                }
                if r == Region::Reed {
                    self.npc(residents::FERRY);
                }
                self.gate(self.bearing(r.entry()), BRASS);
                if destination.is_some() {
                    self.target(r.entry(), DONE);
                }
            }
            Scene::Trial(_, t) => {
                for p in t.markers() {
                    self.gate(self.bearing(p), BRASS);
                }
            }
            Scene::Court(_) => {}
        }
        self.player(face);
    }
}

/// Simplified plan of the street grid, river bend, bridges and field crossings.
fn surface(scene: Scene, p: Vec2) -> u32 {
    let Vec2 { x, y } = p;
    match scene {
        Scene::Trial(_, t) => return t.surface(p),
        Scene::Court(_) => {
            if x.abs() > 9. || !(-6.2..=7.8).contains(&y) {
                return DARK;
            }
            if crate::court::height(p) > 0. {
                return ROAD;
            }
        }
        Scene::Town | Scene::Chixia | Scene::Beiming | Scene::Tianque => {
            if !(-76.0..=84.).contains(&x) || !(-55.0..=61.).contains(&y) {
                return DARK;
            }
            if scene == Scene::Tianque {
                return if town::tianque::on_lane(p) {
                    0xb0aa86
                } else {
                    0x363850
                };
            }
            if scene == Scene::Beiming {
                return if town::beiming::on_lane(p) {
                    0x7392a4
                } else if x.rem_euclid(10.) < 0.35 || y.rem_euclid(10.) < 0.35 {
                    0x375766
                } else {
                    0x213e4c
                };
            }
            if x.abs() < 3.4
                || y.abs() < 3.4
                || (y + 21.).abs() < 2.3
                || (y - 24.).abs() < 2.3
                || (x + 24.).abs() < 1.9 && (-55.0..34.).contains(&y)
                || (x - 39.).abs() < 2. && (-52.0..38.).contains(&y)
                || (y - 49.).abs() < 1.9 && (-25.0..0.).contains(&x)
            {
                return ROAD;
            }
            let river = if scene == Scene::Chixia {
                town::chixia::water(p)
            } else if y <= 32. {
                (22.0..=34.).contains(&x)
            } else if x >= 45. {
                (43.0..=55.).contains(&y)
            } else {
                (121.0..=529.).contains(&p.distance_squared(vec2(45., 32.)))
            };
            if river {
                return WATER;
            }
        }
        Scene::Field(region) => {
            if x.abs() > 105. || !(0.0..=240.).contains(&y) {
                return DARK;
            }
            if crate::terrain::water(region, p) {
                return WATER;
            }
            if crate::terrain::crossing(region, p) {
                return ROAD;
            }
        }
    }
    if x.rem_euclid(10.) < 0.35 || y.rem_euclid(10.) < 0.35 {
        0x294d4f
    } else {
        0x193a40
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_cache_clears_overlays_and_tracks_view_changes() {
        let mut cache = Refresh::default();
        for (scene, focus) in [
            (Scene::Town, Vec2::ZERO),
            (Scene::Town, Vec2::ZERO),
            (Scene::Town, Vec2::X),
            (Scene::Field(Region::Chama), Vec2::X),
        ] {
            let mut expected = vec![0; WIDTH * HEIGHT * 4];
            Map::new(&mut expected, scene, focus).ground();
            let mut map = cache.chart(scene, focus);
            assert_eq!(map.pixels, expected);
            map.player(Vec2::X);
        }
    }

    #[test]
    fn leader_chart_hides_unexplored_dens_and_rounds_the_last_tick_up() {
        use crate::{
            save::Profile,
            waypoints::{Discovery, Travel},
        };
        let mut travel = Travel::for_tour();
        travel.restore(&Profile {
            discovery: Discovery::tour(),
            ..default()
        });
        let mut arenas = Arenas::default();
        for r in Region::ALL {
            let scene = Scene::Field(r);
            assert!(Territory::known(scene, &Travel::default(), &arenas).is_none());
            let (kind, level) = r.leader();
            for (ticks, state) in [(18000, "5:00"), (61, "0:02"), (1, "0:01"), (0, "存活")] {
                let waits = if ticks > 0 {
                    crate::scene::LeaderWaits::from([(r, ticks)])
                } else {
                    default()
                };
                arenas.restore_leaders(&waits);
                let label = Territory::known(scene, &travel, &arenas).unwrap().label();
                assert!(label.contains(kind.name()) && label.contains(&format!("Lv.{level}")));
                assert!(label.ends_with(state));
            }
        }
    }

    #[test]
    fn bearing_is_north_up_at_the_edge_and_at_full_range() {
        let mut data = vec![];
        let chart = Map::new(&mut data, Scene::Town, town::SPAWN);
        assert_eq!(chart.point(town::SPAWN), CENTER);
        let west = chart.bearing(Region::Pine.gate());
        assert!(west.x < CENTER.x && west.y < CENTER.y);
        assert!(west.y >= 8.);
        let delta = Region::Pine.gate() - town::SPAWN;
        assert!((west - CENTER).normalize().dot(delta.normalize()) > 0.9999);
        assert_eq!(
            chart.bearing(Npc::Inn.position()),
            chart.point(Npc::Inn.position())
        );
        assert!(chart.bearing(Region::Chama.gate()).y > CENTER.y);
    }

    #[test]
    fn northern_gates_follow_the_paved_axes_without_the_qingmo_river() {
        let city = Scene::Beiming;
        let packed = surface(city, Vec2::ZERO);
        for gate in city.gates() {
            assert_eq!(surface(city, gate.gate()), packed);
        }
        for p in [
            vec2(-55., -15.),
            vec2(26., 12.),
            vec2(12., -40.),
            vec2(16., 41.),
        ] {
            assert_eq!(surface(city, p), packed);
        }
        for p in [vec2(31., 12.), vec2(69., 45.), vec2(39., 12.)] {
            assert_ne!(surface(city, p), WATER);
            assert_ne!(surface(city, p), packed);
        }
    }

    #[test]
    fn crossings_and_ferry_banks_remain_visible() {
        for y in [-21., 0., 24.] {
            assert_eq!(surface(Scene::Town, vec2(28., y)), ROAD);
        }
        assert_eq!(surface(Scene::Town, vec2(28., 12.)), WATER);
        let chama = Scene::Field(Region::Chama);
        assert_eq!(surface(chama, vec2(-25., 150.)), ROAD);
        assert_eq!(surface(chama, vec2(65., 150.)), ROAD);
        assert_eq!(surface(chama, vec2(0., 150.)), WATER);
        let pier = Scene::Field(Region::Reed);
        assert_ne!(surface(pier, residents::FERRY), WATER);
        assert_eq!(surface(pier, residents::FERRY + Vec2::X * 6.), WATER);
    }

    #[test]
    fn reed_channel_pixels_match_collisions_even_under_road_caps() {
        let scene = Scene::Field(Region::Reed);
        let mut data = vec![0; WIDTH * HEIGHT * 4];
        let mut chart = Map::new(&mut data, scene, vec2(-6., 104.));
        // A deliberately overlong road tests the water mask independently
        // from the generated chart routes. Do not paint live icons over it.
        for x in 0..WIDTH {
            let point = chart.focus + vec2(x as f32 - CENTER.x, 0.) / chart.scale;
            chart.put(x as i32, CENTER.y as i32, surface(scene, point));
        }
        chart.road(vec2(-43., 104.), vec2(31., 104.), 7., ROAD);
        for x in [-40, -31, -20, 0, 19, 28] {
            let point = vec2(x as f32, 104.);
            let open = matches!(x, -31 | 19);
            assert_eq!(Region::Reed.walkable(point), open);
            assert_eq!(surface(scene, point), if open { ROAD } else { WATER });
            let p = chart.point(point).as_uvec2();
            let pixel = (p.y as usize * WIDTH + p.x as usize) * 4;
            let expected = if open { ROAD } else { WATER };
            assert_eq!(
                &chart.pixels[pixel..pixel + 4],
                &((expected << 8) | 255).to_be_bytes()
            );
        }
    }

    fn has_color(pixels: &[u8], color: u32) -> bool {
        pixels
            .as_chunks::<4>()
            .0
            .contains(&((color << 8) | 255).to_be_bytes())
    }

    #[test]
    fn ridge_landmarks_share_atlas_coordinates_and_yield_to_quest_guidance() {
        let scene = Scene::Field(Region::Pine);
        let arena = Arena::default();
        let (name, at) = crate::terrain::stops(Region::Pine)[1];
        let focus = at + vec2(7., 0.);
        let note = annotation(scene, focus, None, None, &arena);
        assert!(note.contains(name) && note.contains("20 米内敌人 0"));
        for (mark, destination) in [(Some(Region::Reed), None), (None, Some(Npc::Ink))] {
            let note = annotation(scene, focus, mark, destination, &arena);
            assert!(note.contains("回青墨镇"));
        }
        let mut data = vec![0; WIDTH * HEIGHT * 4];
        let mut chart = Map::new(&mut data, scene, focus);
        chart.ground();
        chart.markers(&arena, Vec2::Y, None, None, false);
        let point = chart.point(at).as_uvec2();
        let pixel = (point.y as usize * WIDTH + point.x as usize + 4) * 4;
        assert_eq!(
            &data[pixel..pixel + 4],
            &((LANDMARK << 8) | 255).to_be_bytes()
        );
        assert!(!has_color(&data, DECK));
        let mut bridge = Map::new(&mut data, scene, vec2(56., 112.));
        bridge.ground();
        bridge.markers(&arena, Vec2::Y, None, None, false);
        assert!(has_color(&data, DECK));
    }

    #[test]
    fn map_redraw_drops_old_battle_and_delivery_markers() {
        let mut data = vec![0; WIDTH * HEIGHT * 4];
        let mut arena = Arena::battle();
        for mob in &mut arena.mobs {
            if mob.elite() {
                mob.hp = 0;
            }
        }
        let mut court = Map::new(&mut data, Scene::Court(1), Vec2::ZERO);
        court.ground();
        court.markers(&arena, Vec2::X, None, None, false);
        assert!(has_color(&data, 0xff7760));
        assert!(!has_color(&data, 0xff4a54));
        let mut town = Map::new(&mut data, Scene::Town, town::SPAWN);
        town.ground();
        town.markers(&Arena::default(), -Vec2::Y, None, Some(Npc::Ink), false);
        assert!(!has_color(&data, 0xff7760));
        assert!(has_color(&data, DONE));
        let mut field = Map::new(&mut data, Scene::Field(Region::Chama), vec2(0., 30.));
        field.ground();
        field.markers(&Arena::default(), Vec2::Y, None, None, false);
        assert!(!has_color(&data, DONE));
        assert!(has_color(&data, BRASS));
    }
}
