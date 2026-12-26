//! Screen-edge directional arrows for same-scene teammates outside the viewport.
use super::*;
use bevy::{
    camera::{CameraUpdateSystems, visibility::VisibilitySystems},
    ui::{FocusPolicy, UiSystems},
};

const ARROW_SIZE: usize = 16;
const BADGE_HEIGHT: f32 = 24.;
// The interaction prompt sits above the skill bar at the bottom of the HUD.
const BOTTOM_CLEAR: f32 = 180.;
const LEFT_CLEAR: f32 = 286.;
const RIGHT_CLEAR: f32 = 242.;
const MAP_BOTTOM: f32 = 260.;
const TEAM_COLOR: Color = Color::srgb_u8(94, 214, 255);
const LEADER_COLOR: Color = Color::srgb_u8(255, 214, 132);
const DOWN_COLOR: Color = Color::srgb_u8(255, 114, 96);
const BG_COLOR: Color = Color::srgba_u8(6, 29, 37, 226);

#[derive(Component)]
struct EdgeIndicator(usize);

#[derive(Component)]
struct ArrowIcon;

#[derive(Component)]
struct BadgeText;

pub(super) fn install(app: &mut App) {
    app.add_systems(PostStartup, setup).add_systems(
        PostUpdate,
        update
            .after(TransformSystems::Propagate)
            .after(CameraUpdateSystems)
            .after(VisibilitySystems::VisibilityPropagate)
            .before(UiSystems::Stack)
            .before(UiSystems::Content),
    );
}

fn paint_arrow() -> Image {
    let mut pixels = vec![0u8; ARROW_SIZE * ARROW_SIZE * 4];
    for y in 0..ARROW_SIZE {
        for x in 0..ARROW_SIZE {
            let px = x as f32 + 0.5 - ARROW_SIZE as f32 * 0.5;
            let py = (y as f32 + 0.5 - ARROW_SIZE as f32 * 0.5).abs();
            // Right-pointing chevron arrow with crisp outline and bright core.
            let tip = px - 6.5;
            let slope = py * 1.45 + px - 6.5;
            let notch = px + 4.5 - py * 0.55;
            let inside = tip <= 0. && slope <= 0. && notch >= 0.;
            let border = tip <= 1.2 && slope <= 1.2 && notch >= -1.2 && !inside;
            let i = (y * ARROW_SIZE + x) * 4;
            if inside {
                let shade = if py < 1.2 { 255 } else { 226 };
                pixels[i..i + 4].copy_from_slice(&[shade, shade, shade, 255]);
            } else if border {
                pixels[i..i + 4].copy_from_slice(&[8, 28, 36, 235]);
            }
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d {
            width: ARROW_SIZE as u32,
            height: ARROW_SIZE as u32,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        pixels,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
}

fn setup(mut cmd: Commands, ink: Res<crate::hud::Ink>, mut images: ResMut<Assets<Image>>) {
    let arrow = images.add(paint_arrow());
    let root = cmd
        .spawn((
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.),
                height: percent(100.),
                ..default()
            },
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ))
        .id();
    for slot in 0..3 {
        cmd.spawn((
            ChildOf(root),
            EdgeIndicator(slot),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                height: px(BADGE_HEIGHT),
                padding: UiRect::axes(px(7.), px(2.)),
                column_gap: px(4.),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(12.)),
                ..default()
            },
            BackgroundColor(BG_COLOR),
            BorderColor::all(TEAM_COLOR),
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ))
        .with_children(|ui| {
            ui.spawn((
                ArrowIcon,
                ImageNode::new(arrow.clone()).with_color(TEAM_COLOR),
                Node {
                    width: px(14.),
                    height: px(14.),
                    flex_shrink: 0.,
                    ..default()
                },
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ));
            ui.spawn((
                BadgeText,
                Text::default(),
                TextFont::from_font_size(12.5).with_font(ink.body.clone()),
                TextColor(Color::srgb_u8(232, 249, 255)),
                TextLayout::no_wrap(),
                Pickable::IGNORE,
                FocusPolicy::Pass,
            ));
        });
    }
}

pub(crate) fn edge_anchor(
    screen: Vec2,
    unit: f32,
    dir: Vec2,
    badge: Vec2,
    party_len: usize,
    auto_height: f32,
) -> Vec2 {
    let dir = dir.normalize_or(Vec2::X);
    let pad = 12. * unit;
    let center = screen * 0.5;
    let half = (center - badge * 0.5 - Vec2::splat(pad)).max(Vec2::ONE);
    let tx = if dir.x.abs() > 1e-4 {
        half.x / dir.x.abs()
    } else {
        f32::INFINITY
    };
    let ty = if dir.y.abs() > 1e-4 {
        half.y / dir.y.abs()
    } else {
        f32::INFINITY
    };
    let t = tx.min(ty);
    let mut pos = center + dir * t - badge * 0.5;

    // Keep badges clear of top title band, bottom action bar, top-left party/auto stack,
    // and top-right minimap.
    let top_min = 52. * unit;
    let bottom_max = (screen.y - BOTTOM_CLEAR * unit - badge.y).max(top_min);
    pos.x = pos.x.clamp(pad, (screen.x - badge.x - pad).max(pad));
    pos.y = pos.y.clamp(top_min, bottom_max);

    let left_clear = LEFT_CLEAR * unit;
    let left_bottom = (crate::auto::overlay::top_for_party(party_len) + auto_height + 10.) * unit;
    if pos.x < left_clear && pos.y < left_bottom {
        if dir.x < -0.5 && left_bottom <= bottom_max {
            pos.y = left_bottom;
        } else {
            pos.x = left_clear.min((screen.x - badge.x - pad).max(pad));
        }
    }

    let right_clear = screen.x - RIGHT_CLEAR * unit;
    let right_bottom = MAP_BOTTOM * unit;
    if pos.x + badge.x > right_clear && pos.y < right_bottom {
        if dir.x > 0.5 && right_bottom <= bottom_max {
            pos.y = right_bottom;
        } else {
            pos.x = (right_clear - badge.x).max(pad);
        }
    }

    pos
}

fn estimate_badge_width(label: &str, unit: f32) -> f32 {
    let text_w: f32 = label
        .chars()
        .map(|c| if c.is_ascii() { 7.2 } else { 12.6 })
        .sum();
    (16. + 14. + 4. + text_w + 4.) * unit
}

struct Badge {
    rect: Rect,
    dir: Vec2,
    label: String,
    leader: bool,
    down: bool,
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut entries: Local<Vec<Badge>>,
    net: Res<Network>,
    local: Single<(&Visit, &Hero), With<LocalPlayer>>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::view::WorldCamera>>,
    (menu, panels, halt): (
        Res<crate::settings::Menu>,
        Res<crate::panels::Panels>,
        Res<crate::auto::Halt>,
    ),
    pilot: Single<&crate::auto::Pilot, With<LocalPlayer>>,
    mut badges: Query<(&EdgeIndicator, &mut Node, &mut BorderColor, &Children)>,
    mut arrows: Query<(&mut ImageNode, &mut UiTransform), With<ArrowIcon>>,
    mut texts: Query<(&mut Text, &mut TextColor), With<BadgeText>>,
) {
    let (visit, hero) = *local;
    let hidden = net.party_mates().is_empty()
        || net.epoch == 0
        || net.social.line == 0
        || visit.map
        || menu.blocks_game()
        || panels.blocks();
    if hidden {
        for (_, mut node, _, _) in &mut badges {
            if node.display != Display::None {
                node.display = Display::None;
            }
        }
        return;
    }
    let (cam, tr) = *camera;
    let Some(rect) = cam.logical_viewport_rect() else {
        for (_, mut node, _, _) in &mut badges {
            if node.display != Display::None {
                node.display = Display::None;
            }
        }
        return;
    };
    let screen = rect.size();
    let unit = crate::hud::scale(screen).max(0.8);
    let view = tr.affine().inverse();
    let clip = cam.clip_from_view();
    let local_pos = visit.position(hero);
    let auto_h = crate::auto::overlay::collapsed_height(visit, &pilot, halt.0, hero.combat.life);
    let party_len = net.party_len();
    let inner = Rect::from_corners(rect.min + Vec2::splat(12.), rect.max - Vec2::splat(12.));

    entries.clear();
    for mate in net.party_mates() {
        if mate.line != net.line() || mate.scene != visit.scene {
            continue;
        }
        let Some(feet) = mate.world_feet else {
            continue;
        };
        // Keep distant same-scene teammates by skipping the orthographic z clip test.
        let world_pos = feet + Vec3::Y * 1.1;
        let ndc = clip.project_point3a(view.transform_point3a(world_pos.into()));
        if ndc.is_nan() {
            continue;
        }
        let screen_pos = (vec2(ndc.x, -ndc.y) + Vec2::ONE) * 0.5 * screen + rect.min;
        if inner.contains(screen_pos) {
            continue;
        }
        let delta = mate.pos - local_pos;
        let dir = (screen_pos - rect.center())
            .try_normalize()
            .unwrap_or_else(|| delta.normalize_or(Vec2::X));
        let dist = delta.length();
        let down = mate.life <= 0;
        let prefix = if mate.leader { "★" } else { "" };
        let label = if down {
            format!("{prefix}{} 败北", mate.name)
        } else {
            format!("{prefix}{} {:.0}m", mate.name, dist)
        };
        let badge = vec2(estimate_badge_width(&label, unit), BADGE_HEIGHT * unit);
        let mut pos = edge_anchor(screen, unit, dir, badge, party_len, auto_h);
        let bottom_max = (screen.y - BOTTOM_CLEAR * unit - badge.y).max(52. * unit);
        // Search from the original anchor. At the bottom, moving a
        // previously shifted candidate back down would revisit the same slot.
        let step = badge.y + 4. * unit;
        let min_y = if pos.x < LEFT_CLEAR * unit {
            (crate::auto::overlay::top_for_party(party_len) + auto_h + 10.) * unit
        } else if pos.x + badge.x > screen.x - RIGHT_CLEAR * unit {
            MAP_BOTTOM * unit
        } else {
            52. * unit
        };
        for offset in [0., 1., -1., 2., -2., 3., -3., 4., -4.] {
            let candidate = pos + Vec2::Y * (offset * step);
            if !(min_y..=bottom_max).contains(&candidate.y) {
                continue;
            }
            let rect = Rect::from_corners(candidate, candidate + badge);
            if entries.iter().all(|b| b.rect.intersect(rect).is_empty()) {
                pos = candidate;
                break;
            }
        }
        entries.push(Badge {
            rect: Rect::from_corners(pos, pos + badge),
            dir,
            label,
            leader: mate.leader,
            down,
        });
    }

    for (EdgeIndicator(slot), mut node, mut border, kids) in &mut badges {
        let Some(Badge {
            rect: bounds,
            dir,
            label,
            leader,
            down,
        }) = entries.get(*slot)
        else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let pos = bounds.min + rect.min;
        let (frame_color, arrow_color, text_color) = if *down {
            (DOWN_COLOR, DOWN_COLOR, DOWN_COLOR)
        } else if *leader {
            (LEADER_COLOR, TEAM_COLOR, LEADER_COLOR)
        } else {
            (TEAM_COLOR, TEAM_COLOR, Color::srgb_u8(232, 249, 255))
        };
        node.display = Display::Flex;
        node.left = px(pos.x);
        node.top = px(pos.y);
        node.height = px(BADGE_HEIGHT * unit);
        border.set_if_neq(BorderColor::all(frame_color));
        if let Ok((mut img, mut transform)) = arrows.get_mut(kids[0]) {
            img.color = arrow_color;
            transform.set_if_neq(UiTransform::from_rotation(Rot2::radians(
                dir.y.atan2(dir.x),
            )));
        }
        if let Ok((mut text, mut tint)) = texts.get_mut(kids[1]) {
            if text.0 != *label {
                text.0.clone_from(label);
            }
            tint.set_if_neq(TextColor(text_color));
        }
    }
}

#[cfg(test)]
#[path = "indicator/tests.rs"]
mod tests;
