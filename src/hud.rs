use crate::{
    character::{Character, LocalPlayer},
    inventory::Bag,
    loot::Journal,
    movement::Hero,
    progression::Progress,
    recall::TICKS,
    scene::Arenas,
    settings::Settings,
    town::{self, Visit},
};
use bevy::{
    prelude::*,
    ui::{AngularColorStop, ConicGradient},
};

/// Logical pixels per design unit. The action strip, chart and labels
/// reserve space against the same reference viewport.
pub(crate) fn scale(view: Vec2) -> f32 {
    (view.x / 1152.).min(view.y / 648.).min(1.22)
}

pub struct Hud;
impl Plugin for Hud {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(
            Update,
            (
                update,
                sync_player_name,
                numbers,
                frame_rate
                    .run_if(|settings: Res<crate::settings::Settings>| settings.show_fps)
                    .run_if(not(resource_exists::<crate::loading::Loading>)),
                sync_settings.run_if(resource_changed::<crate::settings::Settings>),
            ),
        );
    }
}
const INK: Color = Color::srgba_u8(15, 28, 46, 232);
const GOLD: Color = Color::srgb_u8(255, 212, 132);
const JADE: Color = Color::srgb_u8(100, 237, 213);
const PAPER: Color = Color::srgb_u8(255, 247, 230);
const EMPTY: Color = Color::srgb_u8(65, 83, 101);
const RED: Color = Color::srgb_u8(255, 97, 85);

#[derive(Component)]
enum Field {
    Guide,
    Life,
    Action,
    Result,
    Skill(usize),
    Xp,
    History,
    Recall,
}
#[derive(Component)]
struct Slot(usize);
#[derive(Component)]
struct Symbol(usize);
#[derive(Resource)]
struct Emblems([Handle<Image>; 8]);
#[derive(Component)]
enum Meter {
    Life,
    Xp,
    Recall,
}
#[derive(Resource)]
struct Language(bool);

#[derive(Component)]
pub(crate) struct PlayerName(pub &'static str);

fn sync_player_name(
    character: Single<&Character, With<LocalPlayer>>,
    lang: Res<Language>,
    mut labels: Query<(&PlayerName, &mut Text)>,
) {
    if !lang.0 {
        return;
    }
    for (prefix, mut text) in &mut labels {
        if text.0.strip_prefix(prefix.0) != Some(character.name.as_str()) {
            text.0 = format!("{}{}", prefix.0, character.name);
        }
    }
}

#[derive(Component)]
struct Damage(usize);
#[derive(Component)]
struct Fps;

// Count rendered app updates, not fixed physics ticks. Keep long frames in the
// sample and only lay out a new label a few times per second.
#[derive(Default)]
struct FrameSample {
    elapsed: f64,
    frames: u32,
}

impl FrameSample {
    fn push(&mut self, seconds: f64) -> Option<f64> {
        if seconds <= 0. {
            return None;
        }
        self.elapsed += seconds;
        self.frames += 1;
        if self.elapsed < 0.33 {
            return None;
        }
        let fps = self.frames as f64 / self.elapsed;
        *self = Self::default();
        Some(fps)
    }
}

fn frame_rate(
    time: Res<Time<Real>>,
    mut sample: Local<FrameSample>,
    mut label: Single<&mut Text, With<Fps>>,
) {
    if let Some(fps) = sample.push(time.delta_secs_f64()) {
        let value = format!("{fps:.0} FPS   ·   {:.1} ms", 1000. / fps);
        if label.0 != value {
            label.0 = value;
        }
    }
}

#[test]
fn fps_is_frames_over_elapsed_time_including_a_stall() {
    let mut sample = FrameSample::default();
    assert_eq!(sample.push(0.), None);
    for _ in 0..19 {
        assert_eq!(sample.push(1. / 60.), None);
    }
    assert!((sample.push(1. / 60.).unwrap() - 60.).abs() < 1e-6);
    assert_eq!(sample.push(0.1), None);
    assert_eq!(sample.push(0.4), Some(4.));
}

fn setup(
    mut cmd: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
    visit: Single<&Visit, With<LocalPlayer>>,
    boot: Option<Res<crate::loading::Loading>>,
) {
    let font = [
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "C:/Windows/Fonts/msyh.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ]
    .into_iter()
    .find_map(|p| std::fs::read(p).ok())
    .map(|b| fonts.add(Font::from_bytes(b)));
    cmd.insert_resource(Language(font.is_some()));
    let label = |zh: &str, en: &str, size: f32, color: Color| {
        (
            Text::new(if font.is_some() { zh } else { en }),
            TextFont::from_font_size(size).with_font(font.clone().unwrap_or_default()),
            TextColor(color),
            TextLayout::no_wrap(),
        )
    };
    if boot.is_some() {
        crate::loading::spawn(&mut cmd, &mut images, font.clone(), visit.in_town());
    }
    crate::nameplates::setup(&mut cmd, font.clone().unwrap_or_default());
    crate::compass::setup(&mut cmd, font.clone().unwrap_or_default());
    crate::satchel::setup(&mut cmd, font.clone().unwrap_or_default());
    crate::panels::setup(&mut cmd, font.clone().unwrap_or_default());
    town::atlas::setup(&mut cmd, font.clone());
    crate::settings::spawn(&mut cmd, font.clone());
    cmd.spawn((
        Fps,
        Node {
            position_type: PositionType::Absolute,
            left: px(14),
            top: px(73),
            padding: UiRect::axes(px(10), px(5)),
            ..default()
        },
        BackgroundColor(INK),
        label("-- FPS", "-- FPS", 14., JADE),
    ));
    for i in 0..93 {
        cmd.spawn((
            Damage(i),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            label("", "", 17., PAPER),
            TextShadow {
                offset: Vec2::splat(1.5),
                color: INK,
            },
        ));
    }
    let absolute = || Node {
        position_type: PositionType::Absolute,
        ..default()
    };
    let band = |bottom: f32| Node {
        bottom: px(bottom),
        width: percent(100),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: px(4),
        ..absolute()
    };
    let card = || Node {
        padding: UiRect::axes(px(11), px(5)),
        ..default()
    };
    let meter = |ui: &mut ChildSpawnerCommands, role: Meter, height: f32, color: Color| {
        ui.spawn((
            Node {
                width: percent(100),
                height: px(height),
                ..default()
            },
            BackgroundColor(EMPTY),
        ))
        .with_children(|ui| {
            ui.spawn((
                role,
                Node {
                    width: percent(0),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(color),
            ));
        });
    };
    cmd.spawn((
        Node {
            left: px(14),
            top: px(12),
            flex_direction: FlexDirection::Column,
            border: UiRect::left(px(3)),
            row_gap: px(6),
            padding: card().padding,
            ..absolute()
        },
        BorderColor::all(GOLD),
        BackgroundColor(INK),
    ))
    .with_children(|ui| {
        ui.spawn((Field::Life, label("", "", 16., PAPER)));
        meter(ui, Meter::Life, 6., JADE);
    });
    cmd.spawn(Node {
        top: px(12),
        bottom: Val::Auto,
        ..band(0.)
    })
    .with_children(|ui| {
        ui.spawn((
            Field::Action,
            card(),
            BackgroundColor(INK),
            label("", "", 16., GOLD),
        ));
    });
    cmd.spawn(Node {
        top: percent(23),
        bottom: Val::Auto,
        ..band(0.)
    })
    .with_children(|ui| {
        ui.spawn((
            Field::Result,
            card(),
            BackgroundColor(INK),
            label("", "", 19., GOLD),
        ));
    });
    cmd.spawn((
        Field::History,
        Node {
            left: px(14),
            bottom: px(100),
            padding: card().padding,
            ..absolute()
        },
        BackgroundColor(INK),
        label("", "", 13., JADE),
    ));
    cmd.spawn(band(70.)).with_children(|ui| {
        ui.spawn((
            Field::Guide,
            card(),
            BackgroundColor(INK),
            label("", "", 14., GOLD),
        ));
    });
    cmd.spawn(band(103.)).with_children(|ui| {
        ui.spawn((Node {
            width: px(270),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },))
            .with_children(|ui| {
                ui.spawn((
                    Field::Recall,
                    card(),
                    BackgroundColor(INK),
                    label("", "", 16., JADE),
                ));
                ui.spawn((
                    Meter::Recall,
                    Node {
                        height: px(4),
                        ..default()
                    },
                    BackgroundColor(GOLD),
                ));
            });
    });
    let icons = std::array::from_fn(|i| images.add(crate::satchel::icons::emblem(i)));
    cmd.spawn(band(13.)).with_children(|ui| {
        for (i, icon) in icons.iter().take(6).enumerate() {
            ui.spawn((
                Slot(i),
                Node {
                    width: px(102),
                    column_gap: px(4),
                    height: px(52),
                    border: UiRect::all(px(1)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BorderColor::all(EMPTY),
                BackgroundColor(INK),
                mask(0.),
            ))
            .with_children(|ui| {
                ui.spawn((
                    Symbol(i),
                    ImageNode::new(icon.clone()),
                    Node {
                        width: px(24),
                        height: px(24),
                        ..default()
                    },
                ));
                ui.spawn((Field::Skill(i), label("", "", 13., JADE)))
                    .insert(TextLayout::no_wrap().with_justify(Justify::Center));
            });
        }
    });
    cmd.spawn((
        Field::Xp,
        Node {
            right: px(12),
            bottom: px(13),
            padding: card().padding,
            ..absolute()
        },
        BackgroundColor(INK),
        label("", "", 13., GOLD),
    ));
    cmd.insert_resource(Emblems(icons));
    cmd.spawn(band(0.))
        .with_children(|ui| meter(ui, Meter::Xp, 5., GOLD));
}

fn mask(fraction: f32) -> BackgroundGradient {
    let angle = fraction * std::f32::consts::TAU;
    let dark = Color::srgba_u8(2, 9, 21, 235);
    ConicGradient::new(
        default(),
        vec![
            AngularColorStop::new(dark, 0.),
            AngularColorStop::new(dark, angle),
            AngularColorStop::new(Color::NONE, angle),
            AngularColorStop::new(Color::NONE, std::f32::consts::TAU),
        ],
    )
    .into()
}

fn update(
    icons: Res<Emblems>,
    medicines: Res<crate::satchel::icons::Icons>,
    mut symbols: Query<(&Symbol, &mut ImageNode)>,
    player: Single<(&Character, &Hero, &Visit, &Progress, &Bag, &Journal), With<LocalPlayer>>,
    arenas: Res<Arenas>,
    settings: Res<Settings>,
    mut slots: Query<(&Slot, &mut BorderColor, &mut BackgroundGradient)>,
    mut meters: Query<(&Meter, &mut Node), Without<Field>>,
    mut fields: Query<(&Field, &mut Text, &mut Node, &mut TextColor)>,
) {
    let (actor, h, v, p, bag, log) = player.into_inner();
    let c = &h.combat;
    let max = p.stats().max_life;
    let xp = p.current_xp() as f32 / p.needed() as f32;
    let cast = h.recall.ticks.saturating_sub(1) as f32 / TICKS as f32;
    let arena = arenas.get(v.scene);
    let count = arena.remaining();
    let air = !h.grounded;
    let chain = c.can_chain(air);
    let site = town::nearest(Visit::local(h));
    let gate = crate::scene::Region::near_gate(Visit::local(h));
    let region = if let crate::scene::Scene::Field(r) = v.scene {
        Some(r)
    } else {
        None
    };
    let key = |i: usize| settings.key_label(i);
    let cooldown = |i: usize| match i {
        0..=2 => u16::from(c.cooldown[i]),
        4 => bag.medicine_cd,
        _ => 0,
    };
    let disabled = |i: usize| {
        c.life == 0
            || match i {
                3 => h.jumps() == 0,
                4 => bag.count(bag.quick) == 0 || c.life >= max,
                5 => {
                    h.recall.ticks == 0
                        && crate::recall::unavailable(h, v, actor.inn, arena).is_some()
                }
                _ => false,
            }
    };
    for (role, mut node) in &mut meters {
        let f = match role {
            Meter::Xp => xp,
            Meter::Life => c.life as f32 / max as f32,
            Meter::Recall => cast,
        };
        if node.width != percent(100. * f) {
            node.width = percent(100. * f);
        }
    }
    for (Symbol(i), mut img) in &mut symbols {
        let handle = if *i == 4 {
            &medicines.0[&Some(bag.quick)]
        } else {
            &icons.0[if *i < 2 && air { 6 + *i } else { *i }]
        };
        if &img.image != handle {
            img.image = handle.clone();
        }
        let tint = if disabled(*i) {
            Color::srgba(0.7, 0.7, 0.7, 0.6)
        } else {
            Color::WHITE
        };
        if img.color != tint {
            img.color = tint;
        }
    }
    for (Slot(i), mut border, mut shade) in &mut slots {
        let cd = cooldown(*i);
        let f = if *i == 5 {
            cast
        } else {
            cd as f32 / if *i == 4 { 180. } else { 30. }
        };
        border.set_if_neq(BorderColor::all(if *i == 0 && chain {
            GOLD
        } else if disabled(*i) {
            EMPTY
        } else {
            JADE
        }));
        shade.set_if_neq(mask(f));
    }
    for (field, mut text, mut node, mut tint) in &mut fields {
        let value = match *field {
            Field::Life => format!(
                "{}   Lv.{}   巅峰 {}      {} / {}",
                actor.name, p.level, p.prestige, c.life, max
            ),
            Field::Xp => format!(
                "{}  {:.2}%",
                if p.level == 200 { "巅峰" } else { "经验" },
                xp * 100.
            ),
            Field::Action if region.is_some() => {
                let r = region.unwrap();
                let nearest = arena
                    .mobs
                    .iter()
                    .filter(|m| m.hp > 0 && m.pos.distance_squared(h.feet(1.)) < 100.)
                    .min_by_key(|m| (m.pos.distance_squared(h.feet(1.)) * 100.) as u32);
                if let Some(m) = nearest {
                    format!(
                        "{}    ·    {}  Lv.{}     {} 连击",
                        r.name(),
                        m.kind.name(),
                        m.level,
                        c.chain
                    )
                } else {
                    r.name().into()
                }
            }
            Field::Action if v.in_town() => format!("青墨镇   ·   {}", site.name),
            Field::Action => format!(
                "青岚庭   ·   {}     {} 连击",
                if arena.mobs.is_empty() {
                    "演练".into()
                } else {
                    format!("守卫 {count}")
                },
                c.chain
            ),
            Field::Guide if v.map => format!("{}   收起地图", key(17)),
            Field::Guide if v.in_town() && Visit::entrance(Visit::local(h)) => format!(
                "{}  挑战守卫       {}  自由练习       {}  离场回镇",
                key(10),
                key(11),
                key(12)
            ),
            Field::Guide if let Some(npc) = crate::residents::nearby(h, v) => {
                format!("{}   {}    ·    {}", key(10), npc.name(), npc.role())
            }
            Field::Guide if let Some(r) = region => {
                let pos = (h.feet(1.) - r.origin()).xz();
                if pos.y < 8. && pos.x.abs() < 6. {
                    format!("{}   原路返回青墨镇", key(10))
                } else if r == crate::scene::Region::Gorge
                    && pos.distance(crate::wild::BOSS_HOME) < 8.
                    && arena
                        .mobs
                        .iter()
                        .any(|m| m.kind == crate::wild::Kind::Boss && m.hp == 0)
                {
                    format!("退至四米外    {}    再战沉砚妖王", key(10))
                } else {
                    format!(
                        "{}  拾取     {}  行囊    {}  区域地图    {}  归燕诀",
                        key(11),
                        key(13),
                        key(17),
                        key(9)
                    )
                }
            }
            Field::Guide if let Some(r) = gate => {
                let (min, max) = r.levels();
                format!(
                    "{}   前往{}     Lv.{min}～{max}    {}",
                    key(10),
                    r.name(),
                    if min > p.level {
                        "前方凶险"
                    } else {
                        "野外遇敌"
                    }
                )
            }
            Field::Guide if v.reading => site.note.into(),
            Field::Guide if v.in_town() => format!(
                "{}  移动    {}  见闻    {}  角色    {}  行囊    {}  地图    {}  气功    {}  任务    Esc  设置",
                settings.move_label(),
                key(10),
                key(14),
                key(13),
                key(17),
                key(15),
                key(16)
            ),
            Field::Guide => format!("{}  回镇       Esc  重新演武与设置", key(12)),
            Field::Result if region.is_some() && c.life == 0 => {
                format!("败北    {}    回客栈休整", key(10))
            }
            Field::Result if region.is_some() => String::new(),
            Field::Result if c.life == 0 => "败北    Esc  重新演武".into(),
            Field::Result if !arena.mobs.is_empty() && count == 0 => "清场    Esc  重新演武".into(),
            Field::History => log.lines.iter().cloned().collect::<Vec<_>>().join("\n"),
            Field::Recall if h.recall.ticks > 0 => format!(
                "归燕诀    ·    {}     {:.1} 秒",
                actor.inn.destination().unwrap_or_default().0,
                5. * (1. - cast)
            ),
            Field::Skill(i) => {
                let cd = cooldown(i);
                let color = if i == 0 && chain {
                    GOLD
                } else if disabled(i) {
                    Color::srgb_u8(157, 174, 179)
                } else if cd > 0 {
                    PAPER
                } else {
                    JADE
                };
                if tint.0 != color {
                    tint.0 = color;
                }
                let title = match i {
                    0 if air && c.air_count > 0 => format!("空斩  {} / 3", c.air_count),
                    0..=2 => {
                        let skill = actor.slots()[i].skill(p);
                        skill.name.to_owned()
                    }
                    3 => format!("跳跃  {} / 2", h.jumps()),
                    4 if bag.count(bag.quick) == 0 => "缺药".into(),
                    4 => format!("{} ×{}", bag.quick.name(), bag.count(bag.quick)),
                    _ => "归燕诀".into(),
                };
                let label = key([5, 6, 7, 4, 8, 9][i]);
                let extra = if i == 0 && chain {
                    "  续".into()
                } else if cd > 0 {
                    format!("  {:.1}s", (cd as f32 / 6.).ceil() / 10.)
                } else {
                    String::new()
                };
                format!("{label}{extra}\n{title}")
            }
            _ => String::new(),
        };
        let display = if value.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if text.0 != value {
            text.0 = value
        }
    }
}
fn numbers(
    visit: Single<&Visit, With<LocalPlayer>>,
    arenas: Res<Arenas>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut values: Query<(&Damage, &mut Text, &mut TextColor, &mut Node)>,
) {
    let arena = arenas.get(visit.scene);
    let (camera, transform) = *camera;
    for (Damage(index), mut text, mut color, mut node) in &mut values {
        let Some(m) = arena.mobs.get(*index) else {
            node.display = Display::None;
            continue;
        };
        let position = m.pos + Vec3::Y * 1.86 * m.scale();
        if m.number_time > 0
            && let Ok(p) = camera.world_to_viewport(transform, position)
        {
            let phase = 1. - m.number_time as f32 / 20.;
            node.display = Display::Flex;
            node.left = px(p.x + if m.face.x > 0. { -53. } else { 31. });
            node.top = px(p.y - 42. - phase * 20.);
            let value = if m.critical {
                format!("会心 {}", m.damage)
            } else {
                m.damage.to_string()
            };
            if text.0 != value {
                text.0 = value;
            }
            color.0 = if m.critical {
                RED
            } else if m.damage >= 16 {
                GOLD
            } else {
                PAPER
            };
            color.0.set_alpha(((1. - phase) * 3.).min(1.));
        } else {
            node.display = Display::None;
        }
    }
}

fn sync_settings(settings: Res<crate::settings::Settings>, mut fps: Single<&mut Node, With<Fps>>) {
    fps.display = if settings.show_fps {
        Display::Flex
    } else {
        Display::None
    };
}
