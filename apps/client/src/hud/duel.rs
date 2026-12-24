//! Boss information and defeat share the HUD's scaled coordinate space,
//! staying below all blocking panels and out of the ground telegraphs.
use super::*;
use crate::{
    enemy::Demon,
    scene::{Region, Scene},
};

#[derive(Component, Copy, Clone)]
pub(super) enum Piece {
    Boss,
    Name,
    Life,
    Health,
    Charge,
    Rail,
    Notch(u8),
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
            TextLayout::no_wrap(),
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
        ui.spawn((Piece::Rail, line(8.), BackgroundColor(EMPTY)))
            .with_children(|ui| {
                ui.spawn((Piece::Health, line(8.), BackgroundColor(RED)));
                for mark in [30, 50, 65] {
                    ui.spawn((
                        Piece::Notch(mark),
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
        ui.spawn((Piece::Rail, line(2.), BackgroundColor(EMPTY)))
            .with_child((Piece::Charge, line(2.), BackgroundColor(GOLD)));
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

struct Gauge {
    title: String,
    hp: i32,
    max: i32,
    charge: f32,
    flash: bool,
    leader: bool,
}

impl Gauge {
    fn read(m: &Demon) -> Self {
        let title = if m.kind.is_leader() {
            let status = if m.shielding() {
                "玄冰减伤"
            } else {
                "野外首领"
            };
            format!("{status}   ·   {}   Lv.{}", m.kind.name(), m.level)
        } else {
            format!(
                "{}   ·   Lv.{}    第 {} 式",
                m.kind.name(),
                m.level,
                m.boss_phase()
            )
        };
        Self {
            title,
            hp: m.hp,
            max: m.max,
            charge: windup(m),
            flash: m.flash > 0,
            leader: m.kind.is_leader(),
        }
    }
}

#[derive(Default)]
pub(super) struct Duel {
    region: Option<Region>,
    gauge: Option<Gauge>,
    alpha: f32,
    probes: u8,
}

impl Duel {
    fn update(&mut self, region: Option<Region>, enemy: Option<&Demon>, dt: f32) {
        if let Some(m) = enemy {
            self.gauge = Some(Gauge::read(m));
            self.alpha = 1.;
        } else if region.is_some()
            && self.region == region
            && let Some(old) = &mut self.gauge
            && old.leader
            && self.alpha > dt / 0.35
        {
            // Fade the last engaged reading, not the newly healed life on reset.
            self.alpha -= dt / 0.35;
            old.charge = 0.;
            old.flash = false;
        } else {
            self.gauge = None;
        }
        self.region = region;
    }

    fn warm(&mut self) {
        // Draw the same frame, ink, glyphs and notches under the chapter cover.
        // Clear before the cover can come down, even at the earliest readiness.
        self.probes += 1;
        self.gauge = Some(Gauge {
            title: Region::ALL
                .into_iter()
                .map(|r| r.leader().0.name())
                .chain(["野外首领玄冰减伤   ·   Lv.0123456789"])
                .collect(),
            hp: 56789,
            max: 123490,
            charge: 0.5,
            flash: false,
            leader: true,
        });
        self.alpha = 1.;
    }
}

type Parts<'a> = (
    &'a Piece,
    &'a mut Node,
    Option<&'a mut Text>,
    Option<&'a mut TextColor>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
);

fn set_display(node: &mut Mut<Node>, show: bool) {
    let value = if show { Display::Flex } else { Display::None };
    if node.display != value {
        node.display = value;
    }
}

pub(super) fn engaged(arena: &crate::enemy::Arena, feet: Vec3) -> Option<&Demon> {
    arena.mobs.iter().rev().find(|m| {
        m.hp > 0
            && (m.kind.is_boss() && m.pos.distance_squared(feet) < 144.
                || m.kind.is_leader() && m.home.is_some_and(|home| home.chase))
    })
}

pub(super) fn sync(
    player: Single<(&Hero, &Visit), With<LocalPlayer>>,
    arenas: Res<Arenas>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    boot: Option<Res<crate::loading::Loading>>,
    mut duel: Local<Duel>,
    mut parts: Query<Parts>,
) {
    let (h, v) = player.into_inner();
    let region = match v.scene {
        Scene::Field(r) if !v.map => Some(r),
        _ => None,
    };
    let defeated = region.is_some() && h.combat.life == 0;
    let live = region.filter(|_| !defeated);
    let enemy = (live.is_some() || matches!(v.scene, Scene::Trial(..)) && h.combat.life > 0)
        .then(|| engaged(arenas.get(v.scene), h.feet(1.)))
        .flatten();
    if boot.is_some() && duel.probes < 3 {
        duel.warm();
    } else {
        duel.update(live, enemy, time.delta_secs());
    }
    for (&part, mut node, text, tint, mut bg, mut border) in &mut parts {
        match part {
            Piece::Defeat => {
                set_display(&mut node, defeated);
                continue;
            }
            Piece::Region | Piece::Return => {
                if let Some(r) = region
                    && defeated
                    && let Some(mut text) = text
                {
                    let title = if matches!(part, Piece::Region) {
                        format!("败北   ·   {}", r.name())
                    } else {
                        format!(
                            "[ {} ]    回客栈   ·   恢复全部气血",
                            settings.key_label(10)
                        )
                    };
                    text.set_if_neq(Text::new(title));
                }
                continue;
            }
            Piece::Boss => set_display(&mut node, duel.gauge.is_some()),
            _ => {}
        }
        let Some(bar) = &duel.gauge else { continue };
        if matches!(part, Piece::Boss) {
            border.set_if_neq(BorderColor::all(GOLD.with_alpha(duel.alpha)));
        }
        if !matches!(part, Piece::Name | Piece::Life) {
            let color = match part {
                Piece::Boss => INK,
                Piece::Rail => EMPTY,
                Piece::Health if bar.flash => PAPER,
                Piece::Health => RED,
                _ => GOLD,
            };
            bg.set_if_neq(BackgroundColor(color.with_alpha(duel.alpha)));
        }
        match part {
            Piece::Notch(mark) => set_display(&mut node, (mark == 50) == bar.leader),
            Piece::Name | Piece::Life => {
                let name = matches!(part, Piece::Name);
                if let Some(mut tint) = tint {
                    let color = if name { GOLD } else { PAPER };
                    tint.set_if_neq(TextColor(color.with_alpha(duel.alpha)));
                }
                if let Some(mut text) = text {
                    if name {
                        if text.0 != bar.title {
                            text.0.clone_from(&bar.title);
                        }
                    } else {
                        text.set_if_neq(Text::new(format!("{} / {}", bar.hp, bar.max)));
                    }
                }
            }
            Piece::Health | Piece::Charge => {
                let fill = if matches!(part, Piece::Charge) {
                    bar.charge
                } else {
                    bar.hp as f32 / bar.max.max(1) as f32
                };
                let width = percent(100. * fill.clamp(0., 1.));
                if node.width != width {
                    node.width = width;
                }
            }
            _ => {}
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

#[test]
fn a_field_leader_requires_engagement_and_does_not_mask_the_chapter_boss() {
    for r in Region::ALL {
        let mut arena = crate::enemy::Arena::wild(r);
        let index = arena.mobs.iter().position(|m| m.kind.is_leader()).unwrap();
        let feet = arena.mobs[index].pos;
        assert!(engaged(&arena, feet).is_none());
        arena.mobs[index].home.as_mut().unwrap().chase = true;
        assert_eq!(engaged(&arena, feet).unwrap().id(), arena.mobs[index].id());
        arena.mobs[index].hp = 0;
        assert!(engaged(&arena, feet).is_none());
        if let Some(m) = arena.mobs.iter().find(|m| m.kind.is_boss()) {
            assert_eq!(engaged(&arena, m.pos).unwrap().id(), m.id());
        }
    }
}

#[test]
fn leaders_fade_after_disengage_and_never_leak_into_a_new_scene() {
    let mut duel = Duel::default();
    duel.warm();
    for region in Region::ALL {
        let (kind, level) = region.leader();
        assert!(duel.gauge.as_ref().unwrap().title.contains(kind.name()));
        assert!(level > 0);
    }
    duel.update(None, None, 0.);
    assert!(duel.gauge.is_none());

    for region in Region::ALL {
        let mut m = Demon::new(0., 0., 1000, 0);
        (m.kind, m.level) = region.leader();
        m.hp = 478;
        duel.update(Some(region), Some(&m), 0.);
        assert!(duel.gauge.as_ref().unwrap().leader);
        assert_eq!(duel.alpha, 1.);
        duel.update(Some(region), None, 0.175);
        assert!((duel.alpha - 0.5).abs() < 0.01);
        assert_eq!(duel.gauge.as_ref().unwrap().hp, 478);
        duel.update(Some(region), None, 0.2);
        assert!(duel.gauge.is_none());
        duel.update(Some(region), Some(&m), 0.);
        duel.update(None, None, 0.01);
        assert!(duel.gauge.is_none());
    }
}
