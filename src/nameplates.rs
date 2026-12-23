//! The 3D actors, their world-space health bars and these labels all follow the
//! same interpolated pose. No simulated state or save data lives on a label.
use crate::{
    character::LocalPlayer,
    demon::Guard,
    enemy::Demon,
    loot::Journal,
    movement::Hero,
    panels::Panels,
    residents::Resident,
    scene::Arenas,
    settings::Menu,
    town::{Townsperson, Visit},
    view::WorldCamera,
    wild::Kind,
};
use bevy::{
    camera::CameraUpdateSystems,
    ecs::system::SystemParam,
    prelude::*,
    ui::{FocusPolicy, UiSystems},
};

#[cfg(test)]
mod layout_tests;

pub fn install(app: &mut App) {
    app.add_systems(
        PostUpdate,
        project
            .after(TransformSystems::Propagate)
            .after(CameraUpdateSystems)
            .before(UiSystems::Content),
    );
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
enum Rank {
    Boss,
    Service,
    Elite,
    Enemy,
    Citizen,
}

impl Rank {
    fn colors(self) -> (Color, Color) {
        let ivory = Color::srgb_u8(255, 244, 219);
        let gold = Color::srgb_u8(255, 214, 136);
        match self {
            Self::Boss => (gold, Color::srgb_u8(255, 144, 109)),
            Self::Elite => (Color::srgb_u8(255, 191, 210), gold),
            Self::Enemy => (ivory, Color::srgb_u8(255, 159, 133)),
            Self::Service => (Color::srgb_u8(120, 249, 216), gold),
            Self::Citizen => (Color::srgb_u8(190, 230, 225), Color::srgb_u8(169, 197, 208)),
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Label {
    name: &'static str,
    level: u16,
    rank: Rank,
}

impl Label {
    fn enemy(m: &Demon) -> Option<Self> {
        if m.hp <= 0 {
            return None;
        }
        Some(Self {
            name: if m.kind == Kind::Guard && m.elite() {
                "精英守卫"
            } else {
                m.kind.name()
            },
            level: m.level,
            rank: if m.kind.is_boss() {
                Rank::Boss
            } else if m.elite() {
                Rank::Elite
            } else {
                Rank::Enemy
            },
        })
    }
}

#[derive(Component, Default)]
struct Plate(Option<(Label, f32)>);
#[derive(Component)]
struct Stem;

pub fn setup(cmd: &mut Commands, font: Handle<Font>) {
    // Keep a place for the field NPC alongside the prewarmed monster pool.
    let ink = Color::srgba_u8(6, 24, 32, 227);
    let edge = Color::srgba_u8(6, 24, 32, 64);
    let wash = BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
        ColorStop::percent(edge, 0.),
        ColorStop::percent(ink, 10.),
        ColorStop::percent(ink, 90.),
        ColorStop::percent(edge, 100.),
    ]))]);
    let ignore = || (Pickable::IGNORE, FocusPolicy::Pass);
    let parent = crate::hud::overhead_layer(cmd, -2);
    for _ in 0..=crate::demon::pool_size() {
        cmd.spawn((
            Plate::default(),
            ChildOf(parent),
            FixedNode,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            wash.clone(),
            ignore(),
        ))
        .with_children(|ui| {
            for _ in 0..2 {
                ui.spawn((
                    Text::default(),
                    TextFont::from_font_size(13.).with_font(font.clone()),
                    TextColor::default(),
                    TextLayout::no_wrap(),
                    ignore(),
                ));
            }
            ui.spawn((
                Stem,
                Node {
                    position_type: PositionType::Absolute,
                    top: percent(100.),
                    ..default()
                },
                BackgroundColor::default(),
                ignore(),
            ));
        });
    }
}

#[derive(Clone, Copy)]
struct Candidate {
    anchor: Vec2,
    label: Label,
}

// A broad phase only. Index the inflated rectangle in every Y band it
// touches. The original half-open edge tests still decide the final fit.
const BANDS: usize = 32;

#[derive(Default)]
struct Layout {
    candidates: Vec<Candidate>,
    occupied: [Vec<Rect>; BANDS],
    bands_per_pixel: f32,
}

impl Layout {
    fn bands(&self, r: Rect) -> std::ops::RangeInclusive<usize> {
        let index = |y: f32| ((y * self.bands_per_pixel) as usize).min(BANDS - 1);
        index(r.min.y)..=index(r.max.y)
    }

    fn reserve(&mut self, r: Rect) {
        let bands = self.bands(r);
        for band in &mut self.occupied[bands] {
            band.push(r);
        }
    }

    fn place(&mut self, c: Candidate, screen: Vec2, unit: f32) -> Option<Rect> {
        let rect = Self::slot(c, screen, unit, |r| {
            self.occupied[self.bands(r)]
                .iter()
                .all(|band| free(r, band))
        })?;
        self.reserve(rect.inflate(2. * unit));
        Some(rect)
    }

    // Keep the text attached to its actor. If both rows are full, the health
    // bar remains visible instead of sending a label across the battlefield.
    fn slot(c: Candidate, screen: Vec2, unit: f32, fits: impl Fn(Rect) -> bool) -> Option<Rect> {
        let width =
            44. + 13. * c.label.name.chars().count() as f32 + 7. * c.label.level.ilog10() as f32;
        let size = vec2(width, 20.) * unit;
        if !c.anchor.cmpge(Vec2::ZERO).all() || !c.anchor.cmplt(screen).all() {
            return None;
        }
        let side = size.x * 0.5 + unit * 28.;
        let row = size.y + 3. * unit;
        // When the player is between a close attacker and its caption, slide
        // just outside the silhouette with a short horizontal leader.
        for shift in [
            Vec2::ZERO,
            vec2(0.36 * size.x, 0.),
            vec2(-0.36 * size.x, 0.),
            vec2(0., -row),
            vec2(0.36 * size.x, -row),
            vec2(-0.36 * size.x, -row),
            vec2(side, 0.5 * size.y),
            vec2(-side, 0.5 * size.y),
        ] {
            let min = (c.anchor - size * vec2(0.5, 1.) + shift).round();
            let r = Rect::from_corners(min, min + size);
            if r.min.cmpge(Vec2::ZERO).all() && r.max.cmple(screen).all() && fits(r) {
                return Some(r);
            }
        }
        None
    }

    fn reserve_hud(&mut self, screen: Vec2, unit: f32, journal: bool) {
        for band in &mut self.occupied {
            band.clear();
        }
        self.bands_per_pixel = BANDS as f32 / screen.y.max(1.);
        for r in hud_regions(screen, unit, journal) {
            self.reserve(r);
        }
    }
}

fn free(r: Rect, occupied: &[Rect]) -> bool {
    occupied.iter().all(|other| {
        r.max.y <= other.min.y
            || r.min.y >= other.max.y
            || r.max.x <= other.min.x
            || r.min.x >= other.max.x
    })
}

fn hud_regions(screen: Vec2, unit: f32, journal: bool) -> impl Iterator<Item = Rect> {
    let (w, h) = (screen.x, screen.y);
    [
        Rect::new(0., 0., 286. * unit, 88. * unit),
        Rect::new(0., 88. * unit, 155. * unit, 110. * unit),
        Rect::new(w - 240. * unit, 0., w, 250. * unit),
        Rect::new(w * 0.5 - 122. * unit, 0., w * 0.5 + 122. * unit, 54. * unit),
        Rect::new(
            w * 0.5 - 350. * unit,
            h - 112. * unit,
            w * 0.5 + 350. * unit,
            h,
        ),
    ]
    .into_iter()
    .chain(journal.then(|| Rect::new(0., h - 210. * unit, 210. * unit, h - 110. * unit)))
}

// Mirror Camera::world_to_viewport in Bevy 0.20. Keep the affine and clip
// transforms separate: pre-multiplying can move a rounded label by a pixel.
fn projector(cam: &Camera, transform: &GlobalTransform) -> impl Fn(Vec3) -> Option<Vec2> {
    let viewport = cam.logical_viewport_rect();
    let view = transform.affine().inverse();
    let clip = cam.clip_from_view();
    move |world| {
        let rect = viewport?;
        let point = view.transform_point3a(world.into());
        let ndc = clip.project_point3a(point);
        if ndc.is_nan() || !(0. ..=1.).contains(&ndc.z) {
            return None;
        }
        Some((vec2(ndc.x, -ndc.y) + Vec2::ONE) / 2. * rect.size() + rect.min)
    }
}

#[derive(SystemParam)]
struct WorldActors<'w, 's> {
    residents: Query<'w, 's, (&'static Resident, &'static GlobalTransform)>,
    citizens: Query<'w, 's, (&'static Townsperson, &'static GlobalTransform)>,
    enemies: Query<
        'w,
        's,
        (
            &'static Guard,
            &'static GlobalTransform,
            &'static Visibility,
        ),
    >,
    arenas: Res<'w, Arenas>,
    menu: Res<'w, Menu>,
    panels: Res<'w, Panels>,
    loading: Option<Res<'w, crate::loading::Loading>>,
    login: Option<Res<'w, crate::login::Login>>,
}

fn project(
    player: Single<(&Hero, &Visit, &Journal), With<LocalPlayer>>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    actors: WorldActors,
    mut layout: Local<Layout>,
    mut plates: Query<(&mut Plate, &mut Node, &mut UiTransform, &Children), Without<Stem>>,
    mut stems: Query<(&mut Node, &mut BackgroundColor), With<Stem>>,
    mut texts: Query<(&mut Text, &mut TextColor, &mut TextFont)>,
) {
    let (hero, visit, journal) = player.into_inner();
    let (cam, transform) = *camera;
    let screen = cam.logical_viewport_size().unwrap_or_default();
    // Layout positions are rounded to whole logical pixels by place(). At
    // integral DPI moving the root via UiTransform lands on the same physical
    // pixels without invalidating the text layout. Retain Taffy's original
    // rounding of edges on fractional-scale monitors.
    let translate = cam.target_scaling_factor().is_some_and(|s| s.fract() == 0.);
    let hud_scale = crate::hud::scale(screen);
    let unit = hud_scale.max(0.82);
    layout.candidates.clear();
    if screen.min_element() > 0.
        && !visit.map
        && !actors.menu.blocks_game()
        && !actors.panels.blocks()
        && actors.loading.is_none()
        && actors.login.is_none()
    {
        let view = projector(cam, transform);
        layout.reserve_hud(screen, hud_scale, !journal.lines.is_empty());
        if let Some(p) = view(hero.feet(1.) + Vec3::Y) {
            layout.reserve(Rect::from_center_size(p, vec2(34., 65.) * unit));
        }
        let up = *transform.up();
        let mut add = |label: Label, feet: Vec3, top: f32, clearance: f32| {
            let Some(center) = view(feet + Vec3::Y) else {
                return;
            };
            if !center.cmpge(Vec2::ZERO).all() || !center.cmplt(screen).all() {
                return;
            }
            if let Some(anchor) = view(feet + Vec3::Y * top + up * clearance) {
                layout.candidates.push(Candidate { anchor, label });
            }
        };
        for (resident, tr) in &actors.residents {
            if resident.scene == visit.scene {
                add(
                    Label {
                        name: resident.npc.at(resident.scene.home()).0,
                        level: resident.npc.level_at(resident.scene.home()),
                        rank: Rank::Service,
                    },
                    tr.translation(),
                    2.78,
                    0.33,
                );
            }
        }
        if visit.in_town() {
            for (person, tr) in &actors.citizens {
                add(
                    Label {
                        name: person.name,
                        level: person.level,
                        rank: Rank::Citizen,
                    },
                    tr.translation(),
                    1.82,
                    0.10,
                );
            }
        } else {
            let arena = actors.arenas.get(visit.scene);
            for (Guard(index), tr, visibility) in &actors.enemies {
                if *visibility != Visibility::Hidden
                    && let Some(mob) = arena.mobs.get(*index)
                    && let Some(label) = Label::enemy(mob)
                {
                    add(label, tr.translation(), mob.bar_height(), 0.26);
                }
            }
        }
    }
    layout.candidates.sort_by_key(|c| c.label.rank);
    let mut index = 0;
    for (mut plate, mut node, mut offset, children) in &mut plates {
        let next = loop {
            let Some(&c) = layout.candidates.get(index) else {
                break None;
            };
            index += 1;
            if let Some(rect) = layout.place(c, screen, unit) {
                break Some((c, rect));
            }
        };
        let Some((Candidate { label, anchor }, rect)) = next else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        if plate.0 != Some((label, unit)) {
            let previous = plate.0.replace((label, unit));
            let last = previous.map(|(label, _)| label);
            if (node.width, node.height, node.column_gap)
                != (px(rect.width()), px(rect.height()), px(5. * unit))
            {
                node.width = px(rect.width());
                node.height = px(rect.height());
                node.column_gap = px(5. * unit);
            }
            let (name_color, level_color) = label.rank.colors();
            for (i, color, size) in [(0, name_color, 13.), (1, level_color, 11.)] {
                let (mut text, mut tint, mut font) = texts.get_mut(children[i]).unwrap();
                if i == 0 && last.is_none_or(|old| old.name != label.name) {
                    label.name.clone_into(&mut text.0);
                }
                if i == 1 && last.is_none_or(|old| old.level != label.level) {
                    text.0 = format!("Lv.{}", label.level);
                }
                tint.set_if_neq(TextColor(color));
                let size = FontSize::Px((size * unit).round());
                if font.font_size != size {
                    font.font_size = size;
                }
            }
            let (_, mut tint) = stems.get_mut(children[2]).unwrap();
            tint.set_if_neq(BackgroundColor(name_color.with_alpha(0.8)));
        }
        let (base, shift) = if translate {
            (Vec2::ZERO, rect.min)
        } else {
            (rect.min, Vec2::ZERO)
        };
        offset.set_if_neq(UiTransform::from_xy(px(shift.x), px(shift.y)));
        if node.display == Display::None || node.left != px(base.x) || node.top != px(base.y) {
            node.display = Display::Flex;
            node.left = px(base.x);
            node.top = px(base.y);
        }
        let (mut stem, _) = stems.get_mut(children[2]).unwrap();
        let thickness = (1.5 * unit).round();
        let (x, y, w, h) = if anchor.x < rect.min.x {
            let length = (rect.min.x - anchor.x - 4. * unit).round();
            (
                -length,
                0.5 * (rect.height() - thickness),
                length,
                thickness,
            )
        } else if anchor.x > rect.max.x {
            let length = (anchor.x - rect.max.x - 4. * unit).round();
            (
                rect.width(),
                0.5 * (rect.height() - thickness),
                length,
                thickness,
            )
        } else {
            (
                (anchor.x - rect.min.x - unit).round(),
                rect.height(),
                thickness,
                (anchor.y - rect.max.y).round().max(0.),
            )
        };
        if (stem.left, stem.top, stem.width, stem.height) != (px(x), px(y), px(w), px(h)) {
            stem.left = px(x);
            stem.top = px(y);
            stem.width = px(w);
            stem.height = px(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{enemy::Arena, quests::Npc, scene::Region};

    #[test]
    fn names_match_the_live_enemy_including_elites_and_hide_on_death() {
        let court = Arena::battle();
        assert_eq!(Label::enemy(&court.mobs[0]).unwrap().name, "演武守卫");
        assert_eq!(Label::enemy(&court.mobs[1]).unwrap().name, "精英守卫");
        for region in Region::ALL {
            for mut mob in Arena::wild(region).mobs {
                let label = Label::enemy(&mob).unwrap();
                assert_eq!((label.name, label.level), (mob.kind.name(), mob.level));
                assert!(matches!(label.rank, Rank::Boss | Rank::Elite) == mob.elite());
                mob.hp = 0;
                assert!(Label::enemy(&mob).is_none());
            }
        }
        for npc in Npc::ALL.into_iter().chain([Npc::Driver]) {
            assert!(!npc.name().is_empty());
            assert!((1..=50).contains(&npc.display_level()));
        }
    }

    #[test]
    fn moving_an_integer_pixel_label_keeps_its_layout_and_text_clean() {
        use crate::{scene::Scene, wild};
        use bevy::camera::RenderTargetInfo;

        #[derive(Resource, Default)]
        struct Writes(usize, usize);
        let mut app = App::new();
        app.init_resource::<Arenas>()
            .init_resource::<Menu>()
            .init_resource::<Panels>()
            .init_resource::<Writes>()
            .add_systems(Startup, |mut cmd: Commands| setup(&mut cmd, default()))
            .add_systems(Update, project)
            .add_systems(
                Last,
                |nodes: Query<(), (With<Plate>, Changed<Node>)>,
                 texts: Query<(), Changed<Text>>,
                 mut writes: ResMut<Writes>| {
                    *writes = Writes(nodes.iter().count(), texts.iter().count());
                },
            );
        let scene = Scene::Field(Region::Chama);
        *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = wild::capacity(1);
        app.world_mut().spawn((
            LocalPlayer,
            Hero::field(Region::Chama, wild::STATION),
            Visit { scene, ..default() },
            Journal::default(),
        ));
        let guard = app
            .world_mut()
            .spawn((
                Guard(0),
                GlobalTransform::from_translation(vec3(0., 0., 0.5)),
                Visibility::Visible,
            ))
            .id();
        let camera = |scale: f32| {
            let mut cam = Camera::default();
            cam.computed.clip_from_view = Mat4::from_scale(vec3(0.1, 0.1, 1.));
            cam.computed.target_info = Some(RenderTargetInfo {
                physical_size: (vec2(1152., 648.) * scale).as_uvec2(),
                scale_factor: scale,
            });
            cam
        };
        let view = app
            .world_mut()
            .spawn((WorldCamera, camera(2.), GlobalTransform::IDENTITY))
            .id();
        app.update();
        let world = app.world_mut();
        let id = world
            .query_filtered::<(Entity, &Node), With<Plate>>()
            .iter(world)
            .find(|(_, n)| n.display == Display::Flex)
            .unwrap()
            .0;
        world
            .entity_mut(guard)
            .insert(GlobalTransform::from_translation(vec3(0.5, 0., 0.5)));
        app.update();
        let Writes(nodes, texts) = *app.world().resource::<Writes>();
        assert_eq!((nodes, texts), (0, 0));
        let shift = app.world().get::<UiTransform>(id).unwrap().translation;
        assert_ne!(shift.x, px(0.));
        app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[0].level += 1;
        app.update();
        assert_eq!(app.world().resource::<Writes>().1, 1);
        app.world_mut().entity_mut(view).insert(camera(1.25));
        app.update();
        let node = app.world().get::<Node>(id).unwrap();
        assert_eq!((node.left, node.top), (shift.x, shift.y));
        assert_eq!(
            app.world().get::<UiTransform>(id).unwrap().translation.x,
            px(0.)
        );
    }

    #[test]
    fn crowded_labels_stay_attached_and_clear_the_hud() {
        let mut layout = Layout::default();
        let screen = vec2(1152., 648.);
        layout.reserve_hud(screen, 1., true);
        let candidate = |anchor| Candidate {
            anchor,
            label: Label {
                name: "灰脊狼",
                level: 1,
                rank: Rank::Enemy,
            },
        };
        for p in [
            vec2(100., 70.),
            vec2(1040., 70.),
            vec2(560., 40.),
            vec2(600., 630.),
            vec2(100., 500.),
            vec2(-1., 360.),
        ] {
            assert!(layout.place(candidate(p), screen, 1.).is_none());
        }
        let hero = Rect::from_center_size(vec2(580., 310.), vec2(34., 65.));
        layout.reserve(hero);
        let side = layout
            .place(candidate(vec2(580., 330.)), screen, 1.)
            .unwrap();
        assert!(side.intersect(hero).is_empty());
        let mut labels = Vec::new();
        for i in 0..93 {
            let p = vec2(400. + (i % 10) as f32 * 12., 270. + (i / 10) as f32 * 12.);
            if let Some(rect) = layout.place(candidate(p), screen, 1.) {
                assert!(p.distance(p.clamp(rect.min, rect.max)) <= 29.);
                assert!(
                    labels
                        .iter()
                        .all(|&occupied| rect.intersect(occupied).is_empty())
                );
                labels.push(rect);
            }
        }
        assert!(labels.len() > 2);
    }
}
