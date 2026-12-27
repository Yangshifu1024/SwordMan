//! Non-modal hunting controls in the strip between life/FPS and loot history.
//! All start/stop requests still pass through the normal local input adapter.
use super::{Halt, Pilot, recommend};
use crate::{
    character::LocalPlayer,
    hud::{self, Ink},
    input::Controls,
    inventory::Bag,
    movement::Hero,
    panels::Panels,
    progression::Progress,
    quests::Quests,
    scene::{Arenas, Scene},
    settings::{Menu, Settings},
    town::Visit,
};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
};

const INK: Color = Color::srgba_u8(6, 27, 35, 244);
const DEEP: Color = Color::srgb_u8(14, 49, 57);
const RIVER: Color = Color::srgb_u8(25, 94, 90);
const JADE: Color = Color::srgb_u8(110, 238, 207);
const PAPER: Color = Color::srgb_u8(244, 237, 216);
const BRASS: Color = Color::srgb_u8(153, 130, 88);
const GOLD: Color = Color::srgb_u8(255, 212, 132);
const RED: Color = Color::srgb_u8(255, 149, 122);
const MUTED: Color = Color::srgb_u8(157, 190, 188);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Toggle,
    Details,
    Radius(u8),
    Limit(u32),
}
#[derive(Component)]
enum Part {
    Root,
    Card,
    Body,
    Status,
}
#[derive(Component, Copy, Clone)]
enum Caption {
    Toggle,
    Details,
    Status,
    Quarry,
    Range,
    Allowance,
    Medicine,
    Threshold,
    Duration,
    Loot,
    Revenue,
    Cost,
    Lifetime,
}

#[derive(Default, Resource)]
struct State {
    expanded: bool,
    running: bool,
    suggestion: Option<(u16, bool, String)>,
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<State>()
        .add_systems(PostStartup, spawn.run_if(resource_exists::<Ink>))
        .add_systems(
            PreUpdate,
            click
                .after(bevy::ui::UiSystems::Focus)
                .after(crate::panels::input)
                .run_if(not(resource_exists::<crate::loading::Loading>))
                .run_if(not(resource_exists::<crate::login::Login>))
                .run_if(resource_exists::<Ink>),
        )
        .add_systems(Update, draw.run_if(resource_exists::<Ink>));
}

fn available(v: &Visit, pilot: &Pilot, halt: bool, life: i32) -> bool {
    !v.map
        && !matches!(v.scene, Scene::Court(_) | Scene::Trial(..))
        && (matches!(v.scene, Scene::Field(_)) && life > 0
            || halt
            || pilot.enabled()
            || pilot.status() != "尚未开启")
}

pub(crate) fn top_for_party(party_len: usize) -> f32 {
    if party_len == 0 {
        116.
    } else {
        crate::multiplayer::hall::PARTY_TOP
            + party_len.min(4) as f32 * crate::multiplayer::hall::PARTY_STEP
            + 6.
    }
}

pub(crate) fn collapsed_height(v: &Visit, pilot: &Pilot, halt: bool, life: i32) -> f32 {
    if !available(v, pilot, halt, life) {
        return 0.;
    }
    let has_status = halt || pilot.enabled() || pilot.status() != "尚未开启";
    if has_status { 76. } else { 54. }
}

#[derive(bevy::ecs::system::SystemParam)]
struct OverlayContext<'w, 's> {
    window: Single<'w, 's, &'static Window>,
    panels: Res<'w, Panels>,
    menu: Res<'w, Menu>,
    halt: Res<'w, Halt>,
    arenas: Res<'w, Arenas>,
    hall: Option<Res<'w, crate::multiplayer::hall::Hall>>,
    network: Option<Res<'w, crate::multiplayer::Network>>,
    loading: Option<Res<'w, crate::loading::Loading>>,
    login: Option<Res<'w, crate::login::Login>>,
}

impl OverlayContext<'_, '_> {
    fn blocked(&self) -> bool {
        self.login.is_some()
            || self.loading.is_some()
            || self.panels.blocks()
            || self.menu.blocks_game()
            || self.hall.as_deref().is_some_and(|h| h.captures_input())
    }
}

fn click(
    actor: Single<(&Visit, &Hero, &mut Pilot), With<LocalPlayer>>,
    mouse: Res<ButtonInput<MouseButton>>,
    context: OverlayContext,
    mut state: ResMut<State>,
    mut controls: ResMut<Controls>,
    buttons: Query<(&Action, &RelativeCursorPosition)>,
) {
    if !mouse.just_pressed(MouseButton::Left) || !context.window.focused || context.blocked() {
        return;
    }
    let (v, h, mut pilot) = actor.into_inner();
    if !available(v, &pilot, context.halt.0, h.combat.life) {
        return;
    }
    for (&action, cursor) in &buttons {
        if !cursor.cursor_over {
            continue;
        }
        match action {
            Action::Toggle
                if context.halt.0
                    || pilot.enabled()
                    || matches!(v.scene, Scene::Field(_)) && h.combat.life > 0 =>
            {
                controls.toggle()
            }
            Action::Details => state.expanded = !state.expanded,
            Action::Radius(m) if state.expanded && !pilot.enabled() => pilot.radius = m,
            Action::Limit(n) if state.expanded && !pilot.enabled() => pilot.limit = n,
            _ => continue,
        }
        return;
    }
}

fn row(w: f32, h: f32) -> Node {
    Node {
        width: px(w),
        height: px(h),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    }
}

fn text(ink: &Ink, label: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(label),
        TextLayout::no_wrap(),
        TextColor(color),
        TextFont::from_font_size(size).with_font(ink.body.clone()),
        FocusPolicy::Pass,
    )
}

fn button(ui: &mut ChildSpawnerCommands, ink: &Ink, a: Action, w: f32, h: f32) {
    ui.spawn((
        a,
        RelativeCursorPosition::default(),
        Node {
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(3)),
            ..row(w, h)
        },
        BackgroundColor(DEEP),
        BorderColor::all(BRASS),
    ))
    .with_children(|ui| match a {
        Action::Toggle => {
            ui.spawn((Caption::Toggle, text(ink, "", 15., JADE)));
        }
        Action::Details => {
            ui.spawn((Caption::Details, text(ink, "", 14., GOLD)));
        }
        Action::Radius(m) => {
            ui.spawn(text(ink, &format!("{m} 米"), 13., PAPER));
        }
        Action::Limit(n) => {
            ui.spawn(text(ink, &format!("{n} 份"), 13., PAPER));
        }
    });
}

fn spawn(mut cmd: Commands, ink: Res<Ink>) {
    cmd.spawn((
        GlobalZIndex(19),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
        FocusPolicy::Pass,
    ))
    .with_children(|root| {
        root.spawn((
            Part::Root,
            Node {
                display: Display::None,
                flex_shrink: 0.,
                ..default()
            },
            Pickable::IGNORE,
            FocusPolicy::Pass,
        ))
        .with_children(|ui| {
            ui.spawn((
                Part::Card,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(14),
                    top: px(116),
                    width: px(266),
                    padding: UiRect::all(px(9)),
                    border: UiRect::all(px(1)),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                },
                BorderColor::all(BRASS),
                BackgroundColor(INK),
            ))
            .with_children(|ui| {
                ui.spawn(row(246., 30.)).with_children(|ui| {
                    button(ui, &ink, Action::Toggle, 176., 30.);
                    button(ui, &ink, Action::Details, 64., 30.);
                });
                ui.spawn((Part::Status, Caption::Status, text(&ink, "", 13., GOLD)));
                ui.spawn((
                    Part::Body,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(3),
                        ..default()
                    },
                ))
                .with_children(|ui| {
                    ui.spawn((Caption::Quarry, text(&ink, "", 13., JADE)));
                    let choices = [
                        (Caption::Range, [10, 16, 24, 32].map(Action::Radius)),
                        (Caption::Allowance, [5, 10, 20, 50].map(Action::Limit)),
                    ];
                    for (title, actions) in choices {
                        ui.spawn((title, text(&ink, "", 13., GOLD)));
                        ui.spawn(row(246., 26.)).with_children(|ui| {
                            for a in actions {
                                button(ui, &ink, a, 57., 26.);
                            }
                        });
                    }
                    ui.spawn((Caption::Medicine, text(&ink, "", 13., PAPER)));
                    ui.spawn((Caption::Threshold, text(&ink, "", 13., MUTED)));
                    ui.spawn((row(246., 1.), BackgroundColor(BRASS)));
                    for (cap, tint) in [
                        (Caption::Duration, GOLD),
                        (Caption::Loot, PAPER),
                        (Caption::Revenue, JADE),
                        (Caption::Cost, MUTED),
                        (Caption::Lifetime, GOLD),
                    ] {
                        ui.spawn((cap, text(&ink, "", 13., tint)));
                    }
                });
            });
        });
    });
}

fn duration(ticks: u64) -> String {
    let secs = ticks / 60;
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

fn net(gold: u64, spent: u64) -> i128 {
    i128::from(gold) - i128::from(spent)
}

type Hunter<'a> = (
    &'a Hero,
    &'a Visit,
    &'a Bag,
    &'a Pilot,
    &'a Progress,
    &'a Quests,
);

#[allow(clippy::too_many_arguments)]
fn draw(
    actor: Single<Hunter<'_>, With<LocalPlayer>>,
    context: OverlayContext,
    settings: Res<Settings>,
    mut state: ResMut<State>,
    mut parts: Query<(&Part, &mut Node, &mut UiTransform)>,
    mut labels: Query<(&Caption, &mut Text, &mut TextFont, &mut TextColor)>,
    mut buttons: Query<(
        &Action,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let (h, v, bag, pilot, progress, quests) = *actor;
    let view = context.window.resolution.size();
    let scale = hud::scale(view);
    let show =
        scale > 0. && !context.blocked() && available(v, pilot, context.halt.0, h.combat.life);
    if state.running != pilot.active {
        state.running = pilot.active;
        state.expanded = false;
    }
    if pilot.status() != recommend::RELOCATE {
        state.suggestion = None;
    } else if let Some(camp) = pilot.camp
        && state.suggestion.as_ref().is_none_or(|(level, north, _)| {
            (*level, *north) != (progress.level, quests.north_open())
        })
    {
        let north = quests.north_open();
        let mobs = &context.arenas.get(Scene::Field(camp.region)).mobs;
        state.suggestion = Some((
            progress.level,
            north,
            recommend::hint(camp, progress.level, north, mobs),
        ));
    }
    let has_status = context.halt.0 || pilot.enabled() || pilot.status() != "尚未开启";
    let card_top = px(top_for_party(
        context.network.as_deref().map_or(0, |n| n.party_len()),
    ));
    for (part, mut node, mut transform) in &mut parts {
        let visible = match part {
            Part::Root => {
                if show {
                    let size = view / scale;
                    if (node.width, node.height) != (px(size.x), px(size.y)) {
                        node.width = px(size.x);
                        node.height = px(size.y);
                    }
                    transform.set_if_neq(UiTransform::from_scale(Vec2::splat(scale)));
                }
                show
            }
            Part::Card => {
                if show && node.top != card_top {
                    node.top = card_top;
                }
                show
            }
            Part::Body => state.expanded,
            Part::Status => has_status,
        };
        let target = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != target {
            node.display = target;
        }
    }
    if !show {
        return;
    }
    let hosting = context.network.as_ref().is_some_and(|net| net.hosting());
    for (&a, cursor, mut background, mut outline) in &mut buttons {
        let (selected, locked) = match a {
            Action::Radius(m) => (pilot.radius == m, pilot.enabled()),
            Action::Limit(n) => (pilot.limit == n, pilot.enabled()),
            Action::Details => (state.expanded, false),
            Action::Toggle => (
                hosting || pilot.enabled(),
                !context.halt.0
                    && !pilot.enabled()
                    && (h.combat.life == 0 || !matches!(v.scene, Scene::Field(_))),
            ),
        };
        let hover = cursor.cursor_over && !locked;
        background.set_if_neq(BackgroundColor(if selected {
            RIVER
        } else if hover {
            INK
        } else {
            DEEP
        }));
        outline.set_if_neq(BorderColor::all(if hover {
            GOLD
        } else if selected {
            JADE
        } else if locked {
            DEEP
        } else {
            BRASS
        }));
    }
    let stats = &pilot.stats;
    for (&cap, mut label, mut font, mut tint) in &mut labels {
        let (size, width, value) = match cap {
            Caption::Toggle => {
                let (caption, color) = if hosting {
                    ("托管中", PAPER)
                } else if context.halt.0 {
                    ("解除暂停", RED)
                } else if pilot.enabled() {
                    ("停止挂机", PAPER)
                } else if h.combat.life == 0 || !matches!(v.scene, Scene::Field(_)) {
                    ("野外开启", MUTED)
                } else if context.network.is_some() {
                    ("开启托管", JADE)
                } else {
                    ("开启挂机", JADE)
                };
                tint.set_if_neq(TextColor(color));
                (
                    15.,
                    160.,
                    format!("[ {} ]   {caption}", settings.key_label(19)),
                )
            }
            Caption::Details => (
                14.,
                58.,
                if state.expanded {
                    "收起"
                } else if pilot.enabled() {
                    "详情"
                } else {
                    "设置"
                }
                .to_owned(),
            ),
            Caption::Status if has_status => {
                tint.set_if_neq(TextColor(if pilot.enabled() { GOLD } else { RED }));
                let value = if let Some((_, _, suggestion)) = &state.suggestion {
                    suggestion.clone()
                } else if pilot.enabled() {
                    format!(
                        "{}    ·    {}    ·    {} 斩",
                        pilot.status(),
                        duration(stats.ticks),
                        stats.kills
                    )
                } else {
                    pilot.status().to_owned()
                };
                (13., 243., value)
            }
            _ if !state.expanded => continue,
            Caption::Status => continue,
            Caption::Quarry => {
                let (value, color) = match pilot.quarry {
                    Some((name, level)) => (
                        format!("巡猎目标    {}  Lv.{}", name, level),
                        hud::enemy_level_color(progress.level, level),
                    ),
                    None => (
                        format!(
                            "普通怪   ·   最多低 {} 级",
                            crate::balance::FIELD_REWARD_CUTOFF - 1
                        ),
                        JADE,
                    ),
                };
                tint.set_if_neq(TextColor(color));
                (13., 243., value)
            }
            Caption::Lifetime => (
                13.,
                243.,
                format!(
                    "累计挂机  {}     败北  {} 次",
                    duration(pilot.history().total.ticks),
                    pilot.history().total.deaths
                ),
            ),
            Caption::Range => (
                13.,
                243.,
                if pilot.enabled() {
                    "巡猎半径   ·   停机后可调整"
                } else {
                    "巡猎半径   ·   以起点为中心"
                }
                .to_owned(),
            ),
            Caption::Allowance => (13., 243., "每次回城限购".to_owned()),
            Caption::Medicine => (
                13.,
                243.,
                format!(
                    "快捷药    {} × {}     [ {} ] 行囊",
                    bag.quick.name(),
                    bag.count(bag.quick),
                    settings.key_label(13)
                ),
            ),
            Caption::Threshold => (
                13.,
                243.,
                if bag.auto == 0 {
                    "自动服药    已关闭".to_owned()
                } else {
                    format!("自动服药    气血低于 {}%", bag.auto)
                },
            ),
            Caption::Duration => (
                13.,
                243.,
                format!("时长   {}     击杀  {}", duration(stats.ticks), stats.kills),
            ),
            Caption::Loot => (
                13.,
                243.,
                format!("经验  +{}     淬锋砂  +{}", stats.xp, stats.sand),
            ),
            Caption::Revenue => (
                13.,
                243.,
                format!(
                    "净金币  {:+}     补给支出  {}",
                    net(stats.gold, stats.spent),
                    stats.spent
                ),
            ),
            Caption::Cost => (
                13.,
                243.,
                format!(
                    "服药   {} 份      回城补给   {} 次",
                    stats.doses, stats.trips
                ),
            ),
        };
        let units: f32 = value
            .chars()
            .map(|c| if c.is_ascii() { 0.59 } else { 1. })
            .sum();
        let px = bevy::text::FontSize::Px((width / units.max(1.)).clamp(9., size));
        if font.font_size != px {
            font.font_size = px;
        }
        if label.0 != value {
            label.0 = value;
        }
    }
}

#[cfg(test)]
mod tests;
