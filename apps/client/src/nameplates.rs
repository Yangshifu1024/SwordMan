//! The 3D actors, their world-space health bars and these labels all follow the
//! same interpolated pose. No simulated state or save data lives on a label.
use crate::{
    character::LocalPlayer,
    demon::Guard,
    enemy::Demon,
    panels::Panels,
    residents::Resident,
    scene::Arenas,
    settings::Menu,
    town::{Townsperson, Visit},
    view::WorldCamera,
    wild::Kind,
};
use bevy::{
    camera::{CameraUpdateSystems, visibility::VisibilitySystems},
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
            .after(VisibilitySystems::VisibilityPropagate)
            .before(UiSystems::Stack)
            .before(UiSystems::Content),
    );
}

// Higher priority names draw last, without moving the actors beneath them.
#[derive(Clone, Copy, Eq, PartialEq)]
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
    fn size(self, unit: f32) -> Vec2 {
        let width = 44. + 13. * self.name.chars().count() as f32 + 7. * self.level.ilog10() as f32;
        vec2(width, 20.) * unit
    }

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
            rank: if m.kind.is_boss() || m.kind.is_leader() {
                Rank::Boss
            } else if m.elite() {
                Rank::Elite
            } else {
                Rank::Enemy
            },
        })
    }
}

#[derive(Component)]
struct Plate {
    slot: usize,
    shown: Option<(Label, f32)>,
}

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
    for slot in 0..=crate::demon::pool_size() {
        cmd.spawn((
            Plate { slot, shown: None },
            ZIndex::default(),
            ChildOf(parent),
            FixedNode,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: px(0.),
                top: px(0.),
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
        });
    }
}

// The bottom centre stays over the actor, even when another plate or the HUD
// overlaps it. Snap once in physical pixels and let the viewport clip the edges.
fn plate_rect(label: Label, anchor: Vec2, screen: Vec2, unit: f32, dpi: f32) -> Option<Rect> {
    let size = (label.size(unit) * dpi).round();
    let min = (anchor * dpi - size * vec2(0.5, 1.)).round();
    let rect = Rect::from_corners(min / dpi, (min + size) / dpi);
    (rect.max.cmpgt(Vec2::ZERO).all() && rect.min.cmplt(screen).all()).then_some(rect)
}

// Mirror Camera::world_to_viewport in Bevy 0.20. Keep the affine and clip
// transforms separate: pre-multiplying can move a rounded label by a pixel.
pub(crate) fn projector(
    cam: &Camera,
    transform: &GlobalTransform,
) -> impl Fn(Vec3) -> Option<Vec2> {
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
    citizens: Query<
        'w,
        's,
        (
            &'static Townsperson,
            &'static GlobalTransform,
            &'static InheritedVisibility,
        ),
    >,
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
    visit: Single<&Visit, With<LocalPlayer>>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    actors: WorldActors,
    mut slots: Local<Vec<Option<(Label, Vec2)>>>,
    mut plates: Query<(
        &mut Plate,
        &mut Node,
        &mut UiTransform,
        &mut ZIndex,
        &Children,
    )>,
    mut texts: Query<(&mut Text, &mut TextColor, &mut TextFont)>,
) {
    let (cam, transform) = *camera;
    let viewport = cam.logical_viewport_rect().unwrap_or_default();
    let screen = viewport.size();
    let dpi = cam.target_scaling_factor().unwrap_or(1.);
    let unit = crate::hud::scale(screen).max(0.82);
    slots.clear();
    slots.resize(plates.iter().len(), None);
    if screen.min_element() > 0.
        && !visit.map
        && !actors.menu.blocks_game()
        && !actors.panels.blocks()
        && actors.loading.is_none()
        && actors.login.is_none()
    {
        let view = projector(cam, transform);
        let up = *transform.up();
        let mut add = |slot: usize, label: Label, feet: Vec3, top: f32, clearance: f32| {
            if let Some(anchor) = view(feet + Vec3::Y * top + up * clearance)
                && let Some(rect) = plate_rect(label, anchor - viewport.min, screen, unit, dpi)
            {
                slots[slot] = Some((label, rect.min));
            }
        };
        // Allocate by actor, never by which names happen to be on screen.
        // Each field has at most one service NPC alongside the full guard pool.
        let mut service_count = 0;
        for (resident, tr) in &actors.residents {
            if resident.scene == visit.scene {
                add(
                    service_count,
                    Label {
                        name: resident.npc.at(resident.scene.home()).0,
                        level: resident.npc.level_at(resident.scene.home()),
                        rank: Rank::Service,
                    },
                    tr.translation(),
                    2.78,
                    0.33,
                );
                service_count += 1;
            }
        }
        if visit.in_town() {
            for (i, (person, tr, visible)) in actors.citizens.iter().enumerate() {
                if visible.get() {
                    add(
                        service_count + i,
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
            }
        } else {
            let arena = actors.arenas.get(visit.scene);
            for (Guard(index), tr, visibility) in &actors.enemies {
                if *visibility != Visibility::Hidden
                    && let Some(mob) = arena.mobs.get(*index)
                    && let Some(label) = Label::enemy(mob)
                {
                    add(
                        service_count + index,
                        label,
                        tr.translation(),
                        mob.bar_height(),
                        0.26,
                    );
                }
            }
        }
    }
    for (mut plate, mut node, mut offset, mut z, children) in &mut plates {
        let Some((label, position)) = slots[plate.slot] else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        if plate.shown != Some((label, unit)) {
            let previous = plate.shown.replace((label, unit));
            let last = previous.map(|(label, _)| label);
            let size = label.size(unit);
            if (node.width, node.height, node.column_gap) != (px(size.x), px(size.y), px(5. * unit))
            {
                node.width = px(size.x);
                node.height = px(size.y);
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
            z.set_if_neq(ZIndex(-(label.rank as i32)));
        }
        offset.set_if_neq(UiTransform::from_xy(px(position.x), px(position.y)));
        if node.display == Display::None {
            node.display = Display::Flex;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        enemy::Arena,
        quests::Npc,
        scene::{Region, Scene},
        wild,
    };

    #[test]
    fn names_match_the_live_enemy_including_elites_and_hide_on_death() {
        let court = Arena::battle();
        assert_eq!(Label::enemy(&court.mobs[0]).unwrap().name, "演武守卫");
        assert_eq!(Label::enemy(&court.mobs[1]).unwrap().name, "精英守卫");
        for region in Region::ALL {
            for mut mob in Arena::wild(region).mobs {
                let label = Label::enemy(&mob).unwrap();
                assert_eq!((label.name, label.level), (mob.kind.name(), mob.level));
                assert_eq!(
                    matches!(label.rank, Rank::Boss),
                    mob.kind.is_boss() || mob.kind.is_leader()
                );
                assert_eq!(matches!(label.rank, Rank::Boss | Rank::Elite), mob.elite());
                mob.hp = 0;
                assert!(Label::enemy(&mob).is_none());
            }
        }
        for npc in Npc::ALL.into_iter().chain([Npc::Driver]) {
            assert!(!npc.name().is_empty());
            assert!((1..=50).contains(&npc.display_level()));
        }
    }

    fn camera(scale: f32) -> Camera {
        use bevy::camera::RenderTargetInfo;
        let mut cam = Camera::default();
        cam.computed.clip_from_view = Mat4::from_scale(vec3(0.1, 0.1, 1.));
        cam.computed.target_info = Some(RenderTargetInfo {
            physical_size: (vec2(1152., 648.) * scale).as_uvec2(),
            scale_factor: scale,
        });
        cam
    }

    fn label_app() -> App {
        let mut app = App::new();
        app.init_resource::<Arenas>()
            .init_resource::<Menu>()
            .init_resource::<Panels>()
            .add_systems(Startup, |mut cmd: Commands| setup(&mut cmd, default()))
            .add_systems(Update, project);
        app
    }

    #[test]
    fn crossing_death_and_scene_changes_do_not_shuffle_visible_names() {
        let mut app = label_app();
        let world = app.world_mut();
        let scene = Scene::default();
        *world.resource_mut::<Arenas>().get_mut(scene) = Arena::battle();
        let player = world.spawn((LocalPlayer, Visit::default())).id();
        world.spawn((WorldCamera, camera(2.), GlobalTransform::IDENTITY));
        let centre = GlobalTransform::from_translation(vec3(0., 0., 0.5));
        let normal = world.spawn((Guard(0), centre, Visibility::Visible)).id();
        world.spawn((Guard(1), centre, Visibility::Visible));
        for (name, visible) in [
            ("阿牛", InheritedVisibility::VISIBLE),
            ("阿策", InheritedVisibility::HIDDEN),
        ] {
            world.spawn((Townsperson { name, level: 3 }, centre, visible));
        }
        let find = |app: &mut App, name: &str| {
            let w = app.world_mut();
            w.query::<(Entity, &Plate, &Node, &UiTransform)>()
                .iter(w)
                .find(|(_, p, node, _)| {
                    node.display == Display::Flex && p.shown.unwrap().0.name == name
                })
                .map(|(id, _, _, tr)| (id, tr.translation))
        };

        app.update();
        let elite = find(&mut app, "精英守卫").unwrap();
        let guard = find(&mut app, "演武守卫").unwrap();
        assert_ne!(elite.0, guard.0);
        let outside = GlobalTransform::from_translation(vec3(-25., 0., 0.5));
        for pos in [outside, centre] {
            app.world_mut().entity_mut(normal).insert(pos);
            app.update();
            assert_eq!(find(&mut app, "精英守卫"), Some(elite));
        }
        app.world_mut().resource_mut::<Arenas>().get_mut(scene).mobs[1].hp = 0;
        app.update();
        assert!(find(&mut app, "精英守卫").is_none());
        assert_eq!(find(&mut app, "演武守卫"), Some(guard));

        app.world_mut().entity_mut(player).insert(Visit::start());
        app.update();
        assert!(find(&mut app, "演武守卫").is_none());
        let citizen = find(&mut app, "阿牛").unwrap();
        assert!(find(&mut app, "阿策").is_none());
        for map in [true, false] {
            app.world_mut().get_mut::<Visit>(player).unwrap().map = map;
            app.update();
            assert_eq!(find(&mut app, "阿牛"), (!map).then_some(citizen));
        }
    }

    #[test]
    fn moving_a_label_keeps_its_layout_and_text_clean_at_any_dpi() {
        #[derive(Resource, Default)]
        struct Writes(usize, usize);
        let mut app = label_app();
        app.init_resource::<Writes>().add_systems(
            Last,
            |nodes: Query<(), (With<Plate>, Changed<Node>)>,
             texts: Query<(), Changed<Text>>,
             mut writes: ResMut<Writes>| {
                *writes = Writes(nodes.iter().count(), texts.iter().count());
            },
        );
        let scene = Scene::Field(Region::Chama);
        *app.world_mut().resource_mut::<Arenas>().get_mut(scene) = wild::capacity(1);
        app.world_mut()
            .spawn((LocalPlayer, Visit { scene, ..default() }));
        let guard = app
            .world_mut()
            .spawn((
                Guard(0),
                GlobalTransform::from_translation(vec3(0., 0., 0.5)),
                Visibility::Visible,
            ))
            .id();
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
        assert_eq!((node.left, node.top), (px(0.), px(0.)));
        assert_eq!(app.world().resource::<Writes>().0, 0);
        let offset = app.world().get::<UiTransform>(id).unwrap().translation;
        assert_ne!(offset.x, px(0.));
    }
}
