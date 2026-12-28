//! Non-modal online shortcuts, social requests and player actions.
use super::*;
use crate::scene::Scene;
use bevy::{input::mouse::MouseWheel, ui::FocusPolicy};

#[derive(Component, Clone, Copy)]
pub(super) enum Tile {
    App(usize),
    Member(usize),
    Warp(usize),
    Invite,
    Answer(bool),
    Context(usize),
}
use Tile::*;
const HOST_BINDING: usize = 19;
const MENU: [&str; 7] = [
    "",
    "私聊",
    "邀请组队",
    "添加好友",
    "当面交易",
    "屏蔽切换",
    "传送至身边",
];

pub(super) fn mate_location(
    mate: &PartyMate,
    local_line: u16,
    local_scene: Scene,
    local_pos: Vec2,
) -> String {
    if mate.life <= 0 {
        return "已败北".into();
    }
    if mate.line != local_line {
        return format!("{}线·{}", mate.line, mate.scene.label());
    }
    if mate.scene != local_scene {
        return mate.scene.label().into();
    }
    let delta = mate.pos - local_pos;
    let dist = delta.length();
    if dist <= WARP_RADIUS {
        "身旁".into()
    } else {
        format!("{dist:.0}米{}", cardinal(delta))
    }
}

#[derive(Component)]
pub(super) struct AppIcon {
    normal: Handle<Image>,
    disabled: Option<Handle<Image>>,
}

fn inactive(i: usize, scene: Scene) -> bool {
    // 与 H 的输入门槛一致。秘境里不允许开启托管。
    i == 5 && matches!(scene, Scene::Trial(..))
}

pub(super) fn setup(
    mut cmd: Commands,
    ink: Res<crate::hud::Ink>,
    mut images: ResMut<Assets<Image>>,
) {
    let tiles = (0..6)
        .map(App)
        .chain((0..4).map(Member))
        .chain((0..4).map(Warp))
        .chain([Invite, Answer(true), Answer(false)])
        .chain((0..MENU.len()).map(Context));
    for tile in tiles {
        let (w, h) = match tile {
            App(_) => (layout::TILE, layout::TILE_HEIGHT),
            Member(_) => (216., 32.),
            Warp(_) => (46., 32.),
            Invite => (layout::dock_width(true) - 102., 32.),
            Answer(_) => (48., 32.),
            Context(_) => (148., 31.),
        };
        let mut button = cmd.spawn((
            tile,
            GlobalZIndex(if matches!(tile, Context(_)) { 26 } else { 20 }),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                width: px(w),
                height: px(h),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(Color::srgb_u8(157, 127, 77)),
            BackgroundColor::default(),
        ));
        if matches!(tile, App(5)) {
            button.insert(crate::hud::Rebind(HOST_BINDING));
        }
        button.with_children(|b| {
            if let App(i) = tile {
                let source = crate::hud::online_icon(i);
                let disabled =
                    (i == 5).then(|| images.add(crate::hud::inactive_icon(source.clone())));
                let normal = images.add(source);
                b.spawn((
                    ImageNode::new(normal.clone()),
                    AppIcon { normal, disabled },
                    Node {
                        width: px(32),
                        height: px(32),
                        margin: UiRect::bottom(px(10)),
                        ..default()
                    },
                    FocusPolicy::Pass,
                ));
                b.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: px(1),
                        top: px(1),
                        width: px(7),
                        height: px(7),
                        border_radius: BorderRadius::all(px(4)),
                        border: UiRect::all(px(1)),
                        display: Display::None,
                        ..default()
                    },
                    BorderColor::all(Color::srgb_u8(61, 30, 22)),
                    BackgroundColor(Color::srgb_u8(255, 107, 68)),
                    FocusPolicy::Pass,
                ));
            }
            if let Member(_) = tile {
                b.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        bottom: px(0),
                        height: px(4),
                        ..default()
                    },
                    BackgroundColor(Color::srgb_u8(64, 213, 154)),
                    FocusPolicy::Pass,
                ));
            }
            let label = if matches!(tile, App(_)) {
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(0),
                    ..default()
                }
            } else {
                Node::default()
            };
            b.spawn((
                label,
                Text::default(),
                TextFont::from_font_size(if matches!(tile, Warp(_)) { 12.5 } else { 14. })
                    .with_font(ink.body.clone()),
                TextColor(Color::srgb_u8(255, 226, 164)),
                TextLayout::no_wrap().with_justify(Justify::Center),
                FocusPolicy::Pass,
            ));
        });
    }
}

fn context(h: &mut Hall, n: &mut Network, i: usize, name: String) {
    h.select(0);
    h.preedit.clear();
    h.close();
    match i {
        1 => {
            h.address(3, name);
            h.open = true;
        }
        2 => n.operations.push(Operation::Social(Social::Invite(name))),
        3 => n.operations.push(Operation::Social(Social::Directory(
            game_core::community::Action::Request,
            name,
        ))),
        4 => {
            h.open_panel(4, n);
            h.hub.mode = 2;
            h.hub.name = name;
            h.open = true;
        }
        5 => n.operations.push(Operation::Social(Social::Block(name))),
        6 => {
            if let Some((id, _)) = n
                .social
                .party
                .iter()
                .find(|(_, who)| who == &name && who != &n.social.name)
            {
                n.operations.push(Operation::Social(Social::Warp(*id)));
            }
        }
        _ => {}
    }
}

type DockLocal<'a> = (
    &'a Character,
    &'a Visit,
    &'a Hero,
    &'a Progress,
    &'a Quests,
    &'a mut crate::auto::Pilot,
);

#[allow(clippy::too_many_arguments)]
pub(super) fn pointer(
    mut hall: ResMut<Hall>,
    mut net: ResMut<Network>,
    window: Single<&Window>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    frame: Query<&RelativeCursorPosition, With<hub::Frame>>,
    tiles: Query<(&Tile, &RelativeCursorPosition, &Node)>,
    labels: Query<(&Text, &RelativeCursorPosition, &Node), With<Label>>,
    parts: Query<(&Part, &RelativeCursorPosition)>,
    mut wheel: MessageReader<MouseWheel>,
    time: Res<Time<Real>>,
    menu: Res<crate::settings::Menu>,
    panels: Res<crate::panels::Panels>,
    (halt, travel, arenas): (
        Res<crate::auto::Halt>,
        Res<crate::waypoints::Travel>,
        Res<crate::scene::Arenas>,
    ),
    local: Single<DockLocal, With<LocalPlayer>>,
) {
    let scroll = wheel.read().map(|m| m.y.signum() as i32).sum::<i32>();
    let (actor, v, hero, progress, quests, mut pilot) = local.into_inner();
    if net.epoch == 0
        || net.social.line == 0
        || menu.blocks_game()
        || panels.blocks()
        || v.map
        || v.reading
    {
        hall.context = None;
        hall.drag = None;
        hall.resizing = None;
        return;
    }
    let Some(cursor) = window.cursor_position() else {
        hall.drag = None;
        hall.resizing = None;
        return;
    };
    let left = mouse.just_pressed(MouseButton::Left);
    let right = mouse.just_pressed(MouseButton::Right);
    let view = window.resolution.size();
    let layout = hall.layout(view);
    let auto_h = hall.overlay_height(v, &pilot, halt.0, hero.combat.life);
    if !mouse.pressed(MouseButton::Left) || hall.open && !hall.chat() {
        hall.resizing = None;
    }
    if left
        && (!hall.open || hall.chat())
        && parts.iter().any(|(p, r)| *p == Part::Grip && r.cursor_over)
    {
        hall.resizing = Some((
            cursor,
            layout.chat,
            visible_rows(&hall, &layout, net.social.party.len(), auto_h),
        ));
        mouse.clear_just_pressed(MouseButton::Left);
    }
    if hall.resizing.is_some() {
        hall.resize(view, cursor);
        hall.idle = 0.;
        return;
    }
    hall.idle += time.delta_secs();
    if hall.open || left || right {
        hall.idle = 0.;
    }
    if keys.just_pressed(KeyCode::Escape) || right {
        hall.context = None;
    }
    if hall.open
        && !hall.chat()
        && (right || hall.hub.confirm.is_some() || frame.iter().any(|r| r.cursor_over))
    {
        return;
    }
    if right && (!hall.open || hall.chat()) && hall.channel != 5 {
        for (part, rel) in &parts {
            if *part == Part::Log
                && rel.cursor_over
                && let Some(point) = rel.normalized
            {
                let count = visible_rows(&hall, &layout, net.social.party.len(), auto_h);
                let row = ((point.y + 0.5) * count as f32) as usize;
                let lines = logged_lines(
                    &net.logs[hall.channel],
                    hall.history,
                    count,
                    columns(layout.chat),
                );
                let blank = count.saturating_sub(lines.len());
                if let Some((_, msg)) = row.checked_sub(blank).and_then(|i| lines.get(i))
                    && let Some((_, body)) = msg.split_once('〕')
                    && let Some((name, _)) = body.split_once("  ")
                {
                    hall.context = Some((name.into(), cursor));
                }
                return;
            }
        }
    }
    if right {
        for (name, rel, node) in &labels {
            if rel.cursor_over && node.display != Display::None {
                hall.context = Some((name.0.clone(), cursor));
                return;
            }
        }
    }
    if left {
        let caller = WarpCaller {
            line: net.line(),
            scene: v.scene,
            pos: v.position(hero),
            hero,
            level: progress.level,
            north_open: quests.north_open(),
            combat: travel.combat,
            in_boss_fight: crate::recall::in_boss_fight(hero, arenas.get(v.scene)),
        };
        let menu = hall.context.take();
        for (tile, rel, node) in &tiles {
            if !rel.cursor_over || node.display == Display::None {
                continue;
            }
            if menu.is_some() && !matches!(tile, Context(_)) {
                continue;
            }
            mouse.clear_just_pressed(MouseButton::Left);
            match *tile {
                App(i) => {
                    if inactive(i, v.scene) {
                        return;
                    }
                    let close = hall.open && !hall.chat() && hall.tab == i;
                    if close {
                        hall.close();
                    } else {
                        hall.open_panel(i, &mut net);
                    }
                }
                Answer(yes) => {
                    let op = match net.social.proposal {
                        Some((token, _, _)) => Social::Ready(token, yes),
                        None if net.social.invite.is_none() => return,
                        None if yes => Social::Accept,
                        None => Social::Reject,
                    };
                    net.operations.push(Operation::Social(op));
                }
                Context(i) => {
                    if let Some((name, _)) = menu {
                        if i == 6 {
                            hall.select(0);
                            hall.preedit.clear();
                            hall.close();
                            if let Some(id) = net
                                .party_mates()
                                .iter()
                                .find(|m| m.name.as_ref() == name && m.can_warp_from(caller))
                                .map(|m| m.id)
                            {
                                net.warp_to(id, &mut pilot);
                            }
                        } else {
                            context(&mut hall, &mut net, i, name);
                        }
                    }
                }
                Member(i) => {
                    if let Some((_, name)) = net.social.party.get(i) {
                        hall.context = Some((name.clone(), cursor));
                    }
                }
                Warp(i) => {
                    if let Some(&(id, _)) = net.social.party.get(i)
                        && id != actor.id.0
                        && net
                            .party_mates()
                            .iter()
                            .any(|m| m.id == id && m.can_warp_from(caller))
                    {
                        net.warp_to(id, &mut pilot);
                    }
                }
                Invite => {}
            }
            return;
        }
    }
    if hall.open && !hall.chat() {
        return;
    }
    if !mouse.pressed(MouseButton::Middle) {
        hall.drag = None;
    }
    if let Some(from) = hall.drag {
        let delta = cursor - from;
        hall.shift += vec2(delta.x, -delta.y) / layout.unit;
        hall.drag = Some(cursor);
    }
    for (p, rel) in &parts {
        if !rel.cursor_over {
            continue;
        }
        hall.idle = 0.;
        if mouse.just_pressed(MouseButton::Middle) {
            hall.drag = Some(cursor);
        }
        if right && *p == Part::Title {
            hall.opacity = (hall.opacity + 1) % 3;
        }
        if scroll != 0 {
            if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight) {
                hall.lines = Some(
                    (visible_rows(&hall, &layout, net.social.party.len(), auto_h) as i32
                        + scroll * 2)
                        .clamp(2, 12) as usize,
                );
            } else {
                hall.history = hall
                    .history
                    .saturating_add_signed(scroll as isize)
                    .min(net.logs[hall.channel].len().saturating_sub(1));
            }
        }
    }
}

type TileView<'a> = (
    &'a Tile,
    &'a mut Node,
    &'a mut UiTransform,
    &'a mut BackgroundColor,
    &'a RelativeCursorPosition,
    &'a Children,
);
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    hall: Res<Hall>,
    net: Res<Network>,
    window: Single<&Window>,
    mut tiles: Query<TileView>,
    mut text: Query<(&mut Text, &mut TextFont, &mut TextColor)>,
    mut icons: Query<(&AppIcon, &mut ImageNode)>,
    mut bars: Query<&mut Node, Without<Tile>>,
    local: Single<(&Visit, &Hero, &Progress, &Quests, &Character), With<LocalPlayer>>,
    (menu, settings): (Res<crate::settings::Menu>, Res<crate::settings::Settings>),
    (panels, travel, arenas): (
        Res<crate::panels::Panels>,
        Res<crate::waypoints::Travel>,
        Res<crate::scene::Arenas>,
    ),
) {
    let (v, hero, progress, quests, actor) = *local;
    let s = &net.social;
    let size = window.resolution.size();
    let layout = hall.layout(size);
    let invite_top = layout.height - layout::BASE - layout::dock_height(true) - 40.;
    let k = layout.unit;
    let view = (size / k.max(0.001)).max(vec2(150., 226.));
    let local_pos = v.position(hero);
    let mates = net.party_mates();
    let caller = WarpCaller {
        line: net.line(),
        scene: v.scene,
        pos: local_pos,
        hero,
        level: progress.level,
        north_open: quests.north_open(),
        combat: travel.combat,
        in_boss_fight: crate::recall::in_boss_fight(hero, arenas.get(v.scene)),
    };
    let invite = if hall.open && hall.team && hall.hub.mode == 0 {
        None
    } else if let Some((_, trial, ready)) = s.proposal {
        (!ready).then(|| format!("{} · 确认准备？", trial.name()))
    } else {
        s.invite
            .as_ref()
            .map(|(_, name)| format!("{name} 邀请你组队"))
    };
    let hide = |node: &mut Node| {
        if node.display != Display::None {
            node.display = Display::None;
        }
    };
    for (tile, mut node, mut transform, mut bg, rel, kids) in &mut tiles {
        if net.epoch == 0
            || s.line == 0
            || menu.blocks_game()
            || panels.blocks()
            || v.map
            || v.reading
        {
            hide(&mut node);
            continue;
        }
        let mut active = rel.cursor_over;
        let mut muted = false;
        let (x, y, label) = match *tile {
            App(i) => {
                active |= hall.open && !hall.chat() && hall.tab == i;
                let notify = match i {
                    0 => invite.is_some(),
                    1 => s.roster.contacts.iter().any(|r| r.1 == "待确认"),
                    2 => s.roster.members.iter().any(|r| r.1 == "申请入会"),
                    5 => s.hosting,
                    _ => false,
                };
                muted = inactive(i, v.scene);
                active &= !muted;
                if let Ok((art, mut icon)) = icons.get_mut(kids[0]) {
                    let next = if muted {
                        art.disabled.as_ref().unwrap_or(&art.normal)
                    } else {
                        &art.normal
                    };
                    if icon.image != *next {
                        icon.image = next.clone();
                    }
                }
                if let Ok(mut dot) = bars.get_mut(kids[1]) {
                    dot.display = if notify && !muted {
                        Display::Flex
                    } else {
                        Display::None
                    };
                }
                let (x, y) = layout.tile(i);
                let name = if i == 5 {
                    let key = settings.key_label(HOST_BINDING);
                    let sep = if key.chars().count() > 3 { "\n" } else { " " };
                    format!("{}{sep}{key}", TABS[i])
                } else {
                    TABS[i].to_owned()
                };
                (x, y, name)
            }
            Member(i) => {
                let Some((id, name)) = s.party.get(i) else {
                    hide(&mut node);
                    continue;
                };
                let is_self = *id == actor.id.0;
                let width = px(if is_self { 266. } else { 216. });
                if node.width != width {
                    node.width = width;
                }
                let tag = if i == 0 { "队长" } else { "队员" };
                let (ratio, detail) = if is_self {
                    (
                        hero.combat.life as f32 / progress.stats().max_life.max(1) as f32,
                        format!("Lv.{}", progress.level),
                    )
                } else if let Some(mate) = mates.iter().find(|m| m.id == *id) {
                    (
                        mate.life as f32 / mate.max_life.max(1) as f32,
                        mate_location(mate, net.line(), v.scene, local_pos),
                    )
                } else {
                    (0., "远处".to_owned())
                };
                if let Ok(mut bar) = bars.get_mut(kids[0]) {
                    let bar_w = percent(100. * ratio.clamp(0., 1.));
                    if bar.width != bar_w {
                        bar.width = bar_w;
                    }
                }
                (
                    14.,
                    PARTY_TOP + PARTY_STEP * i as f32,
                    format!("{tag} {name}  {detail}"),
                )
            }
            Warp(i) => {
                let Some((id, _)) = s.party.get(i) else {
                    hide(&mut node);
                    continue;
                };
                if *id == actor.id.0 {
                    hide(&mut node);
                    continue;
                }
                let Some(mate) = mates.iter().find(|m| m.id == *id) else {
                    hide(&mut node);
                    continue;
                };
                let (text_label, enabled) = match mate.warp_block_label(caller) {
                    Some(reason) => (reason, false),
                    None => ("传送", true),
                };
                active &= enabled;
                muted = !enabled;
                (234., PARTY_TOP + PARTY_STEP * i as f32, text_label.into())
            }
            Invite => {
                let Some(msg) = &invite else {
                    hide(&mut node);
                    continue;
                };
                (
                    view.x - layout::MARGIN - layout::dock_width(true),
                    invite_top,
                    msg.clone(),
                )
            }
            Answer(yes) if invite.is_some() => (
                view.x - layout::MARGIN - if yes { 98. } else { 48. },
                invite_top,
                if yes { "接受" } else { "拒绝" }.into(),
            ),
            Context(i) => {
                let Some((name, point)) = &hall.context else {
                    hide(&mut node);
                    continue;
                };
                if i == 6
                    && !mates
                        .iter()
                        .any(|m| m.name.as_ref() == name && m.can_warp_from(caller))
                {
                    hide(&mut node);
                    continue;
                }
                let pos = (*point / k).clamp(Vec2::ZERO, view - vec2(150., 226.));
                (
                    pos.x,
                    pos.y + 32. * i as f32,
                    if i == 0 { name.clone() } else { MENU[i].into() },
                )
            }
            _ => {
                hide(&mut node);
                continue;
            }
        };
        if node.display != Display::Flex {
            node.display = Display::Flex;
        }
        let next_scale = Vec2::splat(k);
        if transform.scale != next_scale {
            transform.scale = next_scale;
        }
        let (Val::Px(w), Val::Px(h)) = (node.width, node.height) else {
            continue;
        };
        let left = px(x * k - w * (1. - k) * 0.5);
        let top = px(y * k - h * (1. - k) * 0.5);
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
        bg.set_if_neq(BackgroundColor(if active {
            Color::srgb_u8(18, 106, 106)
        } else if matches!(tile, Answer(true)) {
            Color::srgb_u8(16, 100, 94)
        } else if muted {
            Color::srgba_u8(12, 34, 42, 220)
        } else {
            Color::srgba_u8(6, 29, 37, 235)
        }));
        if let Ok((mut t, mut font, mut color)) = text.get_mut(*kids.last().unwrap()) {
            if matches!(tile, App(_)) {
                let units = label
                    .lines()
                    .map(|line| {
                        line.chars()
                            .map(|c| if c.is_ascii() { 0.6 } else { 1. })
                            .sum::<f32>()
                    })
                    .fold(1., f32::max);
                let size = bevy::text::FontSize::Px((38. / units).clamp(7., 11.));
                if font.font_size != size {
                    font.font_size = size;
                }
                color.set_if_neq(TextColor(if muted {
                    Color::srgb_u8(152, 162, 165)
                } else {
                    Color::srgb_u8(255, 226, 164)
                }));
            }
            if matches!(tile, Member(_)) {
                let units: f32 = label
                    .chars()
                    .map(|c| if c.is_ascii() { 0.58 } else { 1. })
                    .sum();
                let avail = (w - 12.).max(60.);
                let px_size = bevy::text::FontSize::Px((avail / units.max(1.)).clamp(10., 13.5));
                if font.font_size != px_size {
                    font.font_size = px_size;
                }
            }
            if t.0 != label {
                t.0 = label;
            }
        }
    }
}

#[cfg(test)]
#[path = "dock/tests.rs"]
mod tests;
