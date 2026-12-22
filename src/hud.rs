use crate::{
    character::{Character, LocalPlayer},
    combat::Strike::*,
    enemy::GUARDS,
    movement::Hero,
    scene::Arenas,
    town::{self, Visit},
};
use bevy::prelude::*;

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
    Enemies,
    Dash,
    Action,
    Combo,
    Result,
}
#[derive(Component)]
struct Pip(u8);
#[derive(Component)]
struct LifeBar;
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
struct Controls;
#[derive(Component)]
struct Hint(usize);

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
    crate::panels::setup(&mut cmd, font.clone().unwrap_or_default());
    town::atlas::setup(&mut cmd, font.clone());
    crate::settings::spawn(&mut cmd, font.clone());
    cmd.spawn((
        Fps,
        Node {
            position_type: PositionType::Absolute,
            right: px(14),
            top: px(62),
            padding: UiRect::axes(px(10), px(5)),
            ..default()
        },
        BackgroundColor(INK),
        label("-- FPS", "-- FPS", 14., JADE),
    ));
    for i in 0..GUARDS.len() {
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
    let row = || Node {
        padding: UiRect::axes(px(13), px(9)),
        align_items: AlignItems::Center,
        column_gap: px(9),
        ..default()
    };
    let band = |y: f32| Node {
        position_type: PositionType::Absolute,
        top: px(y),
        width: percent(100),
        padding: UiRect::horizontal(px(14)),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Start,
        ..default()
    };
    cmd.spawn(band(14.)).with_children(|ui| {
        ui.spawn((
            Node {
                border: UiRect::left(px(3)),
                ..row()
            },
            BorderColor::all(GOLD),
            BackgroundColor(INK),
        ))
        .with_children(|ui| {
            ui.spawn((PlayerName(""), label("", "HP", 18., GOLD)));
            ui.spawn((
                Node {
                    width: px(104),
                    height: px(8),
                    ..default()
                },
                BackgroundColor(EMPTY),
            ))
            .with_children(|ui| {
                ui.spawn((
                    LifeBar,
                    Node {
                        width: percent(100),
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(JADE),
                ));
            });
            ui.spawn((Field::Life, label("", "", 14., PAPER)));
        });
        ui.spawn((row(), BackgroundColor(INK))).with_children(|ui| {
            ui.spawn((Field::Action, label("", "", 16., GOLD)));
            ui.spawn((Field::Combo, label("", "", 15., JADE)));
        });
        ui.spawn((row(), BackgroundColor(INK))).with_children(|ui| {
            ui.spawn((Field::Enemies, label("", "", 15., GOLD)));
            ui.spawn(label("跳跃", "Jump", 14., PAPER));
            for n in 1..=2 {
                ui.spawn((
                    Pip(n),
                    Node {
                        width: px(14),
                        height: px(7),
                        ..default()
                    },
                    BackgroundColor(JADE),
                ));
            }
        });
    });
    cmd.spawn(Node {
        position_type: PositionType::Absolute,
        bottom: px(14),
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|ui| {
        ui.spawn((
            Field::Guide,
            row(),
            BackgroundColor(INK),
            label("", "", 15., GOLD),
        ));
        ui.spawn((Controls, row(), BackgroundColor(INK)))
            .with_children(|ui| {
                for (index, (key, zh, en)) in [
                    ("WASD", "移动", "Move"),
                    ("SPACE", "二段跳", "Jump ×2"),
                    ("J", "连斩", "Chain"),
                    ("K", "重劈 / 震地", "Heavy / Dive"),
                    ("L", "", ""),
                    ("R", "重开", "Retry"),
                    ("Tab", "回镇", "Town"),
                ]
                .into_iter()
                .enumerate()
                {
                    let mut hint = ui.spawn(label(key, key, 14., GOLD));
                    if index < 5 {
                        hint.insert(Hint(index));
                    }
                    let mut value = ui.spawn(label(zh, en, 14., PAPER));
                    if key == "L" {
                        value.insert(Field::Dash);
                    }
                }
            });
    });
    cmd.spawn(Node {
        position_type: PositionType::Absolute,
        top: percent(23),
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    })
    .with_children(|ui| {
        ui.spawn((
            Field::Result,
            Node {
                padding: UiRect::axes(px(22), px(12)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(INK),
            label("", "", 21., GOLD),
        ));
    });
}

fn update(
    player: Single<(&Hero, &Visit, &crate::progression::Progress), With<LocalPlayer>>,
    arenas: Res<Arenas>,
    lang: Res<Language>,
    settings: Res<crate::settings::Settings>,
    mut controls: Single<
        &mut Node,
        (
            With<Controls>,
            Without<Field>,
            Without<LifeBar>,
            Without<Pip>,
        ),
    >,
    mut meters: Query<
        (&mut BackgroundColor, Option<&Pip>, Option<&mut Node>),
        Or<(With<LifeBar>, With<Pip>)>,
    >,
    mut fields: Query<
        (&Field, &mut Text, &mut Node, &mut TextColor),
        (Without<LifeBar>, Without<Pip>),
    >,
) {
    let (hero, visit, progress) = player.into_inner();
    let max_life = progress.stats().max_life;
    let arena = arenas.get(visit.scene);
    let tr = |zh, en| if lang.0 { zh } else { en };
    let c = &hero.combat;
    let p = Visit::local(hero);
    let site = town::nearest(p);
    controls.display = if visit.in_town() {
        Display::None
    } else {
        Display::Flex
    };
    let count = arena.remaining();
    for (mut bg, pip, node) in &mut meters {
        if let Some(p) = pip {
            bg.0 = if hero.jumps() >= p.0 { JADE } else { EMPTY };
        } else if let Some(mut bar) = node {
            bar.width = percent(c.life as f32 * 100. / max_life as f32);
            bg.0 = if c.invulnerable > 36 || c.life <= 25 {
                RED
            } else {
                JADE
            };
        }
    }
    for (field, mut text, mut node, mut color) in &mut fields {
        let value = match field {
            Field::Guide => {
                node.display = if visit.in_town() {
                    Display::Flex
                } else {
                    Display::None
                };
                let guide=if visit.map {
                    tr("青墨镇全景     ◆ 当前位置      M  收起地图", "Qingmo    M  Close map")
                } else if Visit::entrance(p) {
                    tr("青岚庭     E  挑战四名守卫       F  自由练习       Tab  离场回镇",
                       "Mist Court    E  Challenge     F  Practice    Tab  Return")
                } else if visit.reading {
                    tr(site.note, site.en)
                } else {
                    tr("移动     {jump}  二段跳     E  见闻     M  地图     R  回客栈     Esc  设置     西北  ·  青岚庭",
                       "Move    {jump}  Jump    E  Inspect    M  Map    R  Inn    Esc  Settings    NW  Mist Court")
                }.to_owned();
                if guide.contains("{jump}") {
                    format!(
                        "{}  {}",
                        settings.move_label(),
                        guide.replace("{jump}", &settings.key_label(4))
                    )
                } else {
                    guide
                }
            }
            Field::Life => format!("{} / {max_life}", c.life),
            Field::Enemies => {
                if visit.in_town() {
                    tr("安全区", "Safe").to_owned()
                } else if arena.mobs.is_empty() {
                    tr("练习", "Free").to_owned()
                } else {
                    format!("{}  {count}", tr("守卫", "Foes"))
                }
            }
            Field::Combo => {
                if c.chain > 0 {
                    format!("{} {}", c.chain, tr("连击", "HIT"))
                } else {
                    String::new()
                }
            }
            Field::Dash => {
                color.0 = if c.cooldown > 0 { GOLD } else { PAPER };
                if c.cooldown == 0 {
                    tr("突进", "Dash").to_owned()
                } else {
                    format!("{:.1} s", (c.cooldown as f32 / 6.).ceil() / 10.)
                }
            }
            Field::Action if visit.in_town() => format!(
                "{}   ·   {}",
                tr("青墨镇", "Qingmo"),
                if lang.0 { site.name } else { site.en }
            ),
            Field::Action => match c.swing.as_ref().map(|a| a.kind) {
                Some(Light) => tr("连斩 1/3", "Cut 1/3"),
                Some(Return) => tr("连斩 2/3", "Cut 2/3"),
                Some(Rising) => tr("挑飞 3/3", "Lift 3/3"),
                Some(Air1) => tr("空斩 1/3", "Air 1/3"),
                Some(Air2) => tr("空斩 2/3", "Air 2/3"),
                Some(Air3) => tr("空斩 3/3", "Air 3/3"),
                Some(Heavy) => tr("重劈", "Heavy"),
                Some(Plunge) => tr("震地", "Plunge"),
                Some(Dash) => tr("突进", "Lunge"),
                None => tr("青岚庭", "Mist Court"),
            }
            .to_owned(),
            Field::Result => {
                let dead = c.life == 0;
                let clear = !arena.mobs.is_empty() && count == 0;
                node.display = if dead || clear {
                    Display::Flex
                } else {
                    Display::None
                };
                if dead {
                    tr("败北    R 重新挑战", "DEFEAT    R  Retry")
                } else {
                    tr("清场    R 再战一轮", "CLEAR    R  Play again")
                }
                .to_owned()
            }
        };
        if text.0 != value {
            text.0 = value;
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
            node.top = px(p.y - 20. - phase * 20.);
            let value = m.damage.to_string();
            if text.0 != value {
                text.0 = value;
            }
            color.0 = if m.damage >= 16 { GOLD } else { PAPER };
            color.0.set_alpha(((1. - phase) * 3.).min(1.));
        } else {
            node.display = Display::None;
        }
    }
}

fn sync_settings(
    settings: Res<crate::settings::Settings>,
    mut fps: Single<&mut Node, With<Fps>>,
    mut hints: Query<(&Hint, &mut Text)>,
) {
    fps.display = if settings.show_fps {
        Display::Flex
    } else {
        Display::None
    };
    for (Hint(i), mut text) in &mut hints {
        text.0 = if *i == 0 {
            settings.move_label()
        } else {
            settings.key_label(*i + 3)
        };
    }
}
