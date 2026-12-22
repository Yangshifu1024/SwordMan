//! Boss information and defeat share the HUD's scaled coordinate space,
//! staying below all blocking panels and out of the ground telegraphs.
use super::*;
use crate::{enemy::Demon, scene::Scene};

#[derive(Component, Copy, Clone)]
pub(super) enum Piece {
    Boss,
    Name,
    Life,
    Health,
    Charge,
    Defeat,
    Region,
    Return,
}

pub(super) fn spawn(ui: &mut ChildSpawnerCommands, ink: &Ink) {
    let card = |width: f32, top: f32| Node {
        display: Display::None,
        position_type: PositionType::Absolute,
        top: px(top),
        width: px(width),
        left: percent(50),
        margin: UiRect::left(px(-width / 2.)),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        padding: UiRect::axes(px(17), px(9)),
        row_gap: px(5),
        border: UiRect::all(px(1)),
        ..default()
    };
    let text = |font: &Handle<Font>, size, color| {
        (
            Text::default(),
            TextFont::from_font_size(size).with_font(font.clone()),
            TextColor(color),
        )
    };
    let line = |height| Node {
        width: percent(100),
        height: px(height),
        ..default()
    };
    ui.spawn((
        Piece::Boss,
        card(414., 54.),
        BackgroundColor(INK.with_alpha(1.)),
        BorderColor::all(GOLD),
    ))
    .with_children(|ui| {
        ui.spawn(Node {
            width: percent(100),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|ui| {
            ui.spawn((Piece::Name, text(&ink.serif, 18., GOLD)));
            ui.spawn((Piece::Life, text(&ink.body, 15., PAPER)));
        });
        ui.spawn((line(8.), BackgroundColor(EMPTY)))
            .with_children(|ui| {
                ui.spawn((Piece::Health, line(8.), BackgroundColor(RED)));
                for mark in [30, 65] {
                    ui.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(mark),
                            height: percent(100),
                            width: px(2),
                            ..default()
                        },
                        BackgroundColor(GOLD),
                    ));
                }
            });
        ui.spawn((line(2.), BackgroundColor(EMPTY))).with_child((
            Piece::Charge,
            line(2.),
            BackgroundColor(GOLD),
        ));
    });
    ui.spawn((
        Piece::Defeat,
        card(390., 166.),
        BackgroundColor(INK.with_alpha(1.)),
        BorderColor::all(GOLD),
    ))
    .with_children(|ui| {
        ui.spawn((Piece::Region, text(&ink.serif, 23., GOLD)));
        ui.spawn((line(1.), BackgroundColor(EMPTY)));
        ui.spawn(text(&ink.body, 15., PAPER))
            .insert(Text::new("已获经验与随身物品保留"));
        ui.spawn((Piece::Return, text(&ink.body, 17., JADE)));
    });
}

fn windup(m: &Demon) -> f32 {
    if m.windup == 0 {
        0.
    } else {
        1. - (m.windup - 1) as f32 / f32::from(m.charge().max(1))
    }
}

pub(super) fn sync(
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    arenas: Res<Arenas>,
    settings: Res<Settings>,
    mut parts: Query<(
        &Piece,
        &mut Node,
        Option<&mut Text>,
        Option<&mut BackgroundColor>,
    )>,
) {
    let (h, v) = player.into_inner();
    let region = match v.scene {
        Scene::Field(r) if !v.map => Some(r),
        _ => None,
    };
    let defeated = region.is_some() && h.combat.life == 0;
    let boss = region.filter(|_| !defeated).and_then(|_| {
        arenas.get(v.scene).mobs.iter().find(|m| {
            m.kind == crate::wild::Kind::Boss
                && m.hp > 0
                && m.pos.distance_squared(h.feet(1.)) < 144.
        })
    });
    for (part, mut node, text, bg) in &mut parts {
        let show = match part {
            Piece::Boss => Some(boss.is_some()),
            Piece::Defeat => Some(defeated),
            _ => None,
        };
        if let Some(show) = show {
            let d = if show { Display::Flex } else { Display::None };
            if node.display != d {
                node.display = d;
            }
            continue;
        }
        let label = match (*part, boss) {
            (Piece::Name, Some(m)) => format!(
                "{}   ·   Lv.{}    第 {} 式",
                m.kind.name(),
                m.level,
                m.boss_phase()
            ),
            (Piece::Life, Some(m)) => format!("{} / {}", m.hp, m.max),
            (Piece::Health | Piece::Charge, Some(m)) => {
                let fill = if matches!(part, Piece::Charge) {
                    windup(m)
                } else {
                    if let Some(mut bg) = bg {
                        bg.set_if_neq(BackgroundColor(if m.flash > 0 { PAPER } else { RED }));
                    }
                    m.hp as f32 / m.max.max(1) as f32
                };
                let width = percent(100. * fill.clamp(0., 1.));
                if node.width != width {
                    node.width = width;
                }
                continue;
            }
            (Piece::Region, _) if defeated => format!("败北   ·   {}", region.unwrap().name()),
            (Piece::Return, _) if defeated => format!(
                "[ {} ]    回客栈   ·   恢复全部气血",
                settings.key_label(10)
            ),
            _ => continue,
        };
        if let Some(mut t) = text {
            t.set_if_neq(Text::new(label));
        }
    }
}
#[test]
fn threat_gauge_uses_the_committed_move_even_when_life_crosses_a_phase() {
    let mut m = Demon::new(0., 0., 100, 0);
    m.kind = crate::wild::Kind::Boss;
    m.hp = 61;
    m.plan_boss();
    m.windup = m.charge();
    assert!(windup(&m) > 0. && windup(&m) < 0.05);
    m.hp = 15;
    m.windup = 1;
    assert_eq!(windup(&m), 1.);
    m.windup = 0;
    assert_eq!(windup(&m), 0.);
}
