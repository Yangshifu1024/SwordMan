//! Non-modal online shortcuts, social requests and player actions.
use super::*;
use bevy::{input::mouse::MouseWheel, ui::FocusPolicy};

#[derive(Component, Clone, Copy)]
pub(super) enum Tile {
    App(usize),
    Member(usize),
    Invite,
    Answer(bool),
    Context(usize),
}
use Tile::*;
const MENU: [&str; 6] = ["", "私聊", "邀请组队", "添加好友", "当面交易", "屏蔽切换"];

pub(super) fn setup(
    mut cmd: Commands,
    ink: Res<crate::hud::Ink>,
    mut images: ResMut<Assets<Image>>,
) {
    let tiles = (0..6)
        .map(App)
        .chain((0..4).map(Member))
        .chain([Invite, Answer(true), Answer(false)])
        .chain((0..MENU.len()).map(Context));
    for tile in tiles {
        let (w, h) = match tile {
            App(_) => (46, 62),
            Member(_) => (178, 32),
            Invite => (254, 34),
            Answer(_) => (126, 32),
            Context(_) => (148, 31),
        };
        cmd.spawn((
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
        ))
        .with_children(|b| {
            if let App(i) = tile {
                b.spawn((
                    ImageNode::new(images.add(crate::hud::online_icon(i))),
                    Node {
                        width: px(36),
                        height: px(36),
                        ..default()
                    },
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
            b.spawn((
                Text::default(),
                TextFont::from_font_size(14.).with_font(ink.body.clone()),
                TextColor(Color::srgb_u8(255, 226, 164)),
                TextLayout::no_wrap(),
                FocusPolicy::Pass,
            ));
        });
    }
}

fn context(h: &mut Hall, n: &mut Network, i: usize, name: String) {
    h.select(0);
    h.preedit.clear();
    h.open = false;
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
        _ => {}
    }
}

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
    v: Single<&Visit, With<LocalPlayer>>,
) {
    let scroll = wheel.read().map(|m| m.y.signum() as i32).sum::<i32>();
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
            visible_rows(&hall, &layout, net.social.party.len()),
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
                let count = visible_rows(&hall, &layout, net.social.party.len());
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
                    let close = hall.open && !hall.chat() && hall.tab == i;
                    if close {
                        hall.open = false;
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
                        context(&mut hall, &mut net, i, name)
                    }
                }
                Member(i) => {
                    if let Some((_, name)) = net.social.party.get(i) {
                        hall.context = Some((name.clone(), cursor));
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
                    (visible_rows(&hall, &layout, net.social.party.len()) as i32 + scroll * 2)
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
    mut text: Query<&mut Text>,
    mut bars: Query<&mut Node, Without<Tile>>,
    local: Single<(&Visit, &Hero, &Progress, &Character), With<LocalPlayer>>,
    peers: Query<&Other>,
    menu: Res<crate::settings::Menu>,
    panels: Res<crate::panels::Panels>,
) {
    let (v, hero, progress, actor) = *local;
    let s = &net.social;
    let size = window.resolution.size();
    let layout = hall.layout(size);
    let k = layout.unit;
    let view = (size / k.max(0.001)).max(vec2(150., 194.));
    let invite = if hall.open && hall.team && hall.hub.mode == 0 {
        None
    } else if let Some((_, trial, ready)) = s.proposal {
        (!ready).then(|| format!("{} · 确认准备？", trial.name()))
    } else {
        s.invite
            .as_ref()
            .map(|(_, name)| format!("{name} 邀请你组队"))
    };
    for (tile, mut node, mut transform, mut bg, rel, kids) in &mut tiles {
        node.display = Display::None;
        if net.epoch == 0
            || s.line == 0
            || menu.blocks_game()
            || panels.blocks()
            || v.map
            || v.reading
        {
            continue;
        }
        let mut active = rel.cursor_over;
        let mut notify = false;
        let (x, y, label) = match *tile {
            App(i) => {
                active |= hall.open && !hall.chat() && hall.tab == i;
                notify = match i {
                    0 => invite.is_some(),
                    1 => s.roster.contacts.iter().any(|r| r.1 == "待确认"),
                    2 => s.roster.members.iter().any(|r| r.1 == "申请入会"),
                    5 => s.hosting,
                    _ => false,
                };
                let (x, y) = layout.tile(i);
                (x, y, TABS[i].to_owned())
            }
            Member(i) => {
                let Some((id, name)) = s.party.get(i) else {
                    continue;
                };
                let data = if *id == actor.id.0 {
                    Some((hero, progress))
                } else {
                    peers
                        .iter()
                        .find(|p| p.id.0 == *id)
                        .map(|p| (&p.hero, &p.progress))
                };
                let ratio = data.map_or(0., |(h, p)| {
                    h.combat.life as f32 / p.stats().max_life.max(1) as f32
                });
                if let Ok(mut bar) = bars.get_mut(kids[0]) {
                    bar.width = percent(100. * ratio.clamp(0., 1.));
                }
                let tag = if i == 0 { "队长" } else { "队员" };
                let level = data.map_or("远处".to_string(), |(_, p)| format!("Lv.{}", p.level));
                (
                    14.,
                    PARTY_TOP + PARTY_STEP * i as f32,
                    format!("{tag}  {name}  {level}"),
                )
            }
            Invite => {
                let Some(msg) = &invite else { continue };
                (view.x - 269., view.y - 223., msg.clone())
            }
            Answer(yes) if invite.is_some() => (
                view.x - if yes { 269. } else { 141. },
                view.y - 188.,
                if yes { "接受" } else { "拒绝" }.into(),
            ),
            Context(i) => {
                let Some((name, point)) = &hall.context else {
                    continue;
                };
                let pos = (*point / k).clamp(Vec2::ZERO, view - vec2(150., 194.));
                (
                    pos.x,
                    pos.y + 32. * i as f32,
                    if i == 0 { name.clone() } else { MENU[i].into() },
                )
            }
            _ => continue,
        };
        node.display = Display::Flex;
        transform.scale = Vec2::splat(k);
        let (Val::Px(w), Val::Px(h)) = (node.width, node.height) else {
            continue;
        };
        node.left = px(x * k - w * (1. - k) * 0.5);
        node.top = px(y * k - h * (1. - k) * 0.5);
        bg.0 = if active {
            Color::srgb_u8(18, 106, 106)
        } else if notify {
            Color::srgb_u8(141, 55, 44)
        } else {
            Color::srgba_u8(6, 29, 37, 235)
        };
        if let Ok(mut t) = text.get_mut(*kids.last().unwrap())
            && t.0 != label
        {
            t.0 = label;
        }
    }
}

#[test]
fn player_actions_use_selected_name_and_trade_requires_confirmation() {
    let mut h = Hall::default();
    let mut n = Network::default();
    context(&mut h, &mut n, 1, "听澜".into());
    assert!(h.open && h.chat() && h.channel == 3 && !h.editing_target);
    h.text = "准备好了吗".into();
    h.act(14, &mut n);
    context(&mut h, &mut n, 2, "听澜".into());
    context(&mut h, &mut n, 4, "听澜".into());
    assert!(matches!(&n.operations[..], [
        Operation::Social(Social::Say(Channel::Direct(to),_)),
        Operation::Social(Social::Invite(who)),
        Operation::Social(Social::Browse(0))
    ] if to=="听澜" && who=="听澜"));
    assert_eq!(h.target, "听澜");
    assert!(h.open && h.tab == 4 && h.hub.confirm.is_none());
}
