//! The 3D actors, their world-space health bars and these labels all follow the
//! same interpolated pose. No simulated state or save data lives on a label.
use crate::{
    character::LocalPlayer,
    demon::Guard,
    enemy::Demon,
    panels::Panels,
    progression::Progress,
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
    fn colors(self, hero: u16, level: u16) -> (Color, Color) {
        let ivory = Color::srgb_u8(255, 244, 219);
        let gold = Color::srgb_u8(255, 214, 136);
        let threat = crate::hud::enemy_level_color(hero, level);
        match self {
            Self::Boss => (gold, threat),
            Self::Elite => (Color::srgb_u8(255, 191, 210), threat),
            Self::Enemy => (ivory, threat),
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
    shown: Option<(Label, f32, Color)>,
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
    player: Single<(&Visit, &Progress), With<LocalPlayer>>,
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
    let (visit, progress) = *player;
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
        let (name_color, level_color) = label.rank.colors(progress.level, label.level);
        let shown = (label, unit, level_color);
        if plate.shown != Some(shown) {
            let last = plate.shown.replace(shown).map(|old| old.0);
            let size = label.size(unit);
            if (node.width, node.height, node.column_gap) != (px(size.x), px(size.y), px(5. * unit))
            {
                node.width = px(size.x);
                node.height = px(size.y);
                node.column_gap = px(5. * unit);
            }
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
mod tests;
