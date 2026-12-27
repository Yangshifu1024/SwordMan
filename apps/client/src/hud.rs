mod bar;
mod duel;
mod icons;
pub(crate) mod layout;
pub(crate) use icons::online_icon;
mod shortcuts;
use crate::{
    character::{Character, LocalPlayer},
    combat::Strike,
    inventory::{Bag, Item, MEDICINE_TICKS},
    loot::Journal,
    movement::{Hero, MAX_JUMPS},
    progression::Progress,
    recall::TICKS,
    scene::Arenas,
    settings::Settings,
    town::{self, Visit},
    view::WorldCamera,
};
use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    image::{CompressedImageFormats, ImageFormat, ImageSampler, ImageType},
    prelude::*,
    ui::{AngularColorStop, ConicGradient},
};
use std::collections::BTreeMap;

/// Logical pixels per design unit for the action strip, chart and labels.
pub(crate) fn scale(view: Vec2) -> f32 {
    let fit = (view.x / 1000.).min(view.y / 648.);
    // On large monitors grow the interface more gently, leaving more of the world visible.
    fit.min(1.25) + (fit - 1.25).max(0.) * 0.55
}

/// Fit the whole canvas, including its outside margins, in logical window units.
pub(crate) fn panel_scale(view: Vec2, canvas: Vec2) -> f32 {
    (view / canvas).min_element().min(scale(view).max(1.5))
}

pub struct Hud;
impl Plugin for Hud {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(
                PreUpdate,
                shortcuts::pointer
                    .after(bevy::ui::UiSystems::Focus)
                    .before(crate::settings::MenuInput)
                    .run_if(not(resource_exists::<crate::loading::Loading>))
                    .run_if(not(resource_exists::<crate::login::Login>)),
            )
            .add_systems(
                Update,
                (
                    update,
                    bar::fit,
                    shortcuts::sync,
                    sync_portraits,
                    duel::sync,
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
const INK: Color = Color::srgba_u8(6, 29, 37, 237);
const GOLD: Color = Color::srgb_u8(255, 212, 132);
const JADE: Color = Color::srgb_u8(100, 237, 213);
const PAPER: Color = Color::srgb_u8(255, 247, 230);
const EMPTY: Color = Color::srgb_u8(65, 83, 101);
const RED: Color = Color::srgb_u8(255, 97, 85);

#[derive(Component)]
enum Field {
    Guide,
    Tip,
    School,
    Name,
    Level,
    Key(usize),
    Countdown(usize),
    Life,
    Action,
    Result,
    Skill(usize),
    Xp,
    History,
    Recall,
}
#[derive(Component)]
pub(crate) struct Slot(pub(crate) usize);
#[derive(Component)]
struct Shade(usize);
#[derive(Component)]
struct Symbol(usize);
#[derive(Resource)]
pub(crate) struct Emblems(pub [[Handle<Image>; 26]; 7]);
#[derive(Resource)]
struct MedicineIcons(BTreeMap<Item, Handle<Image>>);
#[derive(Resource)]
pub(crate) struct Ink {
    pub body: Handle<Font>,
    pub serif: Handle<Font>,
    pub dawn: Handle<Image>,
    pub size: Vec2,
}
const SWORDSMAN_PORTRAIT: Rect = Rect::new(1091., 186., 1409., 504.);

#[derive(Component)]
struct Portrait;

#[derive(Resource)]
struct Portraits {
    swordsman: Handle<Image>,
    archer: Handle<Image>,
    umbrella: Handle<Image>,
    embroiderer: Handle<Image>,
    character_icons: [Handle<Image>; 4],
}

impl Portraits {
    fn avatar(&self, school: crate::character::School) -> (&Handle<Image>, Option<Rect>) {
        use crate::character::School;
        match school {
            School::Swordsman => (&self.swordsman, Some(SWORDSMAN_PORTRAIT)),
            School::Archer => (&self.archer, None),
            School::Umbrella => (&self.umbrella, None),
            School::Embroiderer => (&self.embroiderer, None),
        }
    }

    fn character_icon(&self, school: crate::character::School) -> &Handle<Image> {
        use crate::character::School;
        let index = match school {
            School::Swordsman => 0,
            School::Archer => 1,
            School::Umbrella => 2,
            School::Embroiderer => 3,
        };
        &self.character_icons[index]
    }
}

fn sync_portraits(
    actor: Single<&Character, With<LocalPlayer>>,
    portraits: Res<Portraits>,
    mut avatar: Query<&mut ImageNode, (With<Portrait>, Without<shortcuts::CharacterIcon>)>,
    mut icon: Query<&mut ImageNode, (With<shortcuts::CharacterIcon>, Without<Portrait>)>,
) {
    let (image, rect) = portraits.avatar(actor.school);
    for mut node in &mut avatar {
        if &node.image != image {
            node.image = image.clone();
        }
        if node.rect != rect {
            node.rect = rect;
        }
    }
    let handle = portraits.character_icon(actor.school);
    for mut node in &mut icon {
        if &node.image != handle {
            node.image = handle.clone();
        }
    }
}
#[derive(Component)]
enum Meter {
    Life,
    Skill(usize),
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
struct Damage {
    index: usize,
    shown: Option<(i32, bool)>,
}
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
    mut label: Single<(&mut Text, &mut TextColor, &bevy::ui::RelativeCursorPosition), With<Fps>>,
    bridge: Option<Res<crate::native_online::Bridge>>,
    net: Option<Res<crate::multiplayer::Network>>,
) {
    if let Some(fps) = sample.push(time.delta_secs_f64()) {
        let mut value = format!("{fps:.0} FPS");
        let mut color = PAPER;
        if let (Some(bridge), Some(net)) = (bridge, net)
            && let Some((status, tint)) = bridge.status(label.2.cursor_over, net.line())
        {
            value.push_str("   ·   ");
            value.push_str(&status);
            color = tint;
        }
        label.1.set_if_neq(TextColor(color));
        if label.0.0 != value {
            label.0.0 = value;
        }
    }
}

#[cfg(target_os = "linux")]
fn fc_match_zh(family: &str) -> Option<Vec<u8>> {
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{file}\t%{lang}\n", &format!("{family}:lang=zh-cn")])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    let line = stdout.lines().next()?;
    let (path, langs) = line.split_once('\t')?;
    if !langs
        .split('|')
        .any(|lang| matches!(lang.trim().to_ascii_lowercase().as_str(), "zh-cn" | "zh"))
    {
        return None;
    }
    std::fs::read(path).ok()
}

pub(crate) fn body_font() -> Option<Vec<u8>> {
    let found = [
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "C:/Windows/Fonts/msyh.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    ]
    .into_iter()
    .find_map(|p| std::fs::read(p).ok());
    #[cfg(target_os = "linux")]
    {
        found.or_else(|| fc_match_zh("sans-serif"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        found
    }
}

pub(crate) fn serif_font() -> Option<Vec<u8>> {
    let found = [
        "/System/Library/Fonts/Supplemental/Songti.ttc",
        "C:/Windows/Fonts/STZHONGS.TTF",
        "C:/Windows/Fonts/msyhbd.ttc",
        "C:/Windows/Fonts/simsun.ttc",
        "/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc",
        "/usr/share/fonts/noto-cjk/NotoSerifCJK-Bold.ttc",
        "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-serif-cjk-vf-fonts/NotoSerifCJK-VF.ttc",
        "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc",
    ]
    .into_iter()
    .find_map(|p| std::fs::read(p).ok());
    #[cfg(target_os = "linux")]
    {
        found.or_else(|| fc_match_zh("serif:weight=bold").or_else(|| fc_match_zh("serif")))
    }
    #[cfg(not(target_os = "linux"))]
    {
        found
    }
}

pub(crate) fn dawn_image() -> Image {
    load_png(
        include_bytes!("../../../docs/ui/qingmo-dawn.png"),
        "embedded Qingmo dawn PNG",
    )
}

fn setup(
    mut cmd: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
    visit: Single<&Visit, With<LocalPlayer>>,
    boot: Option<Res<crate::loading::Loading>>,
) {
    let font = body_font().map(|b| fonts.add(Font::from_bytes(b)));
    cmd.insert_resource(Language(font.is_some()));
    let serif = serif_font()
        .map(|b| fonts.add(Font::from_bytes(b)))
        .unwrap_or_else(|| font.clone().unwrap_or_default());
    let dawn = dawn_image();
    let ink = Ink {
        body: font.clone().unwrap_or_default(),
        serif,
        size: dawn.size().as_vec2(),
        dawn: images.add(dawn),
    };
    if boot.is_some() {
        crate::loading::spawn(&mut cmd, &mut images, font.clone(), visit.in_town());
    }
    crate::nameplates::setup(&mut cmd, font.clone().unwrap_or_default());
    crate::satchel::setup(&mut cmd, font.clone().unwrap_or_default());
    crate::panels::setup(&mut cmd, font.clone().unwrap_or_default());
    town::atlas::setup(&mut cmd, font.clone());
    crate::settings::spawn(&mut cmd, font.clone());
    damage_numbers(&mut cmd, &ink.body);
    let (icons, medicines) = load_icons(&mut images);
    let portraits = load_portraits(&mut images, ink.dawn.clone());
    bar::spawn(&mut cmd, &ink, &icons, &mut images);
    cmd.insert_resource(ink);
    cmd.insert_resource(icons);
    cmd.insert_resource(medicines);
    cmd.insert_resource(portraits);
}

fn load_png(bytes: &[u8], label: &str) -> Image {
    Image::from_buffer(
        bytes,
        ImageType::Format(ImageFormat::Png),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect(label)
}

// The website shares the original artwork. Filter large illustrations once at
// startup so the 62-pixel HUD circle doesn't sample isolated points of detail.
fn load_portrait_png(bytes: &[u8], label: &str) -> Image {
    const SIDE: u32 = 320;
    let image = load_png(bytes, label);
    if image.size().max_element() <= SIDE {
        return image;
    }
    let thumbnail = image.try_into_dynamic().expect(label).thumbnail(SIDE, SIDE);
    let mut portrait = Image::from_dynamic(thumbnail, true, RenderAssetUsages::RENDER_WORLD);
    portrait.sampler = ImageSampler::linear();
    portrait
}

fn load_portraits(images: &mut Assets<Image>, dawn: Handle<Image>) -> Portraits {
    use crate::character::School;
    let archer = images.add(load_portrait_png(
        include_bytes!("../../../assets/portraits/archer.png"),
        "embedded archer portrait PNG",
    ));
    let umbrella = images.add(load_portrait_png(
        include_bytes!("../../../assets/portraits/umbrella.png"),
        "embedded umbrella portrait PNG",
    ));
    let embroiderer = images.add(load_portrait_png(
        include_bytes!("../../../assets/portraits/embroiderer.png"),
        "embedded embroiderer portrait PNG",
    ));
    let character_icons = [
        School::Swordsman,
        School::Archer,
        School::Umbrella,
        School::Embroiderer,
    ]
    .map(|school| images.add(icons::character_icon(school)));
    Portraits {
        swordsman: dawn,
        archer,
        umbrella,
        embroiderer,
        character_icons,
    }
}

// Share one camera target and stacking root per pool. Each FixedNode still
// lays out in viewport coordinates, independent of this transparent parent.
pub(crate) fn overhead_layer(cmd: &mut Commands, layer: i32) -> Entity {
    cmd.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100.),
            height: percent(100.),
            ..default()
        },
        GlobalZIndex(layer),
        Pickable::IGNORE,
        bevy::ui::FocusPolicy::Pass,
    ))
    .id()
}

fn damage_numbers(cmd: &mut Commands, font: &Handle<Font>) {
    let parent = overhead_layer(cmd, 0);
    for i in 0..crate::demon::pool_size() {
        cmd.spawn((
            ChildOf(parent),
            FixedNode,
            Damage {
                index: i,
                shown: None,
            },
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                ..default()
            },
            Text::default(),
            TextFont::from_font_size(17.).with_font(font.clone()),
            TextColor(PAPER),
            TextLayout::no_wrap(),
            TextShadow {
                offset: Vec2::splat(1.5),
                color: INK,
            },
        ));
    }
}

fn load_icons(images: &mut Assets<Image>) -> (Emblems, MedicineIcons) {
    let medicines = MedicineIcons(
        Item::MEDICINES
            .into_iter()
            .map(|item| (item, images.add(icons::medicine(item))))
            .collect(),
    );
    // Jump, quick item and recall share one texture each across all tiers.
    let base: [_; 26] = std::array::from_fn(|i| match i {
        4 => medicines.0[&Item::default()].clone(),
        _ => images.add(icons::emblem(i, 0)),
    });
    let icons = Emblems(std::array::from_fn(|tier| {
        std::array::from_fn(|i| {
            if tier == 0 || (3..=5).contains(&i) {
                base[i].clone()
            } else {
                images.add(icons::emblem(i, tier))
            }
        })
    }));
    (icons, medicines)
}

fn mask(fraction: f32) -> BackgroundGradient {
    let angle = fraction * std::f32::consts::TAU;
    let dark = Color::srgba_u8(2, 9, 21, 202);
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

type HudPlayer<'a> = (
    &'a Character,
    &'a Hero,
    &'a Visit,
    &'a Progress,
    &'a Bag,
    &'a Journal,
    &'a crate::quests::Quests,
);

#[derive(SystemParam)]
struct ActionBar<'w, 's> {
    network: Option<Res<'w, crate::multiplayer::Network>>,
    symbols: Query<'w, 's, (&'static Symbol, &'static mut ImageNode)>,
    slots: Query<
        'w,
        's,
        (
            &'static Slot,
            &'static mut BorderColor,
            Option<&'static bevy::ui::RelativeCursorPosition>,
        ),
    >,
    shades: Query<'w, 's, (&'static Shade, &'static mut BackgroundGradient)>,
}

#[allow(clippy::too_many_arguments)]
fn update(
    (icons, medicines): (Res<Emblems>, Res<MedicineIcons>),
    mut bar: ActionBar,
    player: Single<HudPlayer, With<LocalPlayer>>,
    arenas: Res<Arenas>,
    settings: Res<Settings>,
    mut meters: Query<(&Meter, &mut Node), Without<Field>>,
    mut fields: Query<(&Field, &mut Text, &mut Node, &mut TextColor, &mut TextFont)>,
    mut last_shades: Local<Option<[f32; 9]>>,
    mut history_cache: Local<(u64, usize, String)>,
) {
    let (actor, h, v, p, bag, log, quests) = player.into_inner();
    let c = &h.combat;
    let max = actor.school.stats(p).max_life;
    let techniques = actor.slots();
    let xp = p.current_xp() as f32 / p.needed() as f32;
    let cast = h.recall.ticks.saturating_sub(1) as f32 / TICKS as f32;
    let arena = arenas.get(v.scene);
    let count = arena.remaining();
    let trial = if let crate::scene::Scene::Trial(_, t) = v.scene {
        arena.trial.as_ref().map(|r| (r, t))
    } else {
        None
    };
    let air = !h.grounded;
    let chain = c.can_chain(air);
    let jumps = h.jumps();
    let stock = bag.count(bag.quick);
    let site = town::nearest_in(v.scene, v.position(h));
    let gate = v.scene.gate_at(v.position(h));
    let region = if let crate::scene::Scene::Field(r) = v.scene {
        Some(r)
    } else {
        None
    };
    let key = |i: usize| settings.key_text(i);
    let cooldown = |i: usize| match i {
        0 if chain => 0,
        1 if let Some(r) = &c.rain => u16::from(c.cooldown[1].max(r.recast)),
        0..=2 => u16::from(c.cooldown[i]),
        4 => bag.medicine_cd,
        _ => 0,
    };
    let recovery = |i: usize| {
        if i == 1
            && let Some(r) = &c.rain
        {
            if r.flight.as_ref().is_some_and(|f| f.extended) || r.recast > 98 {
                124.
            } else {
                106.
            }
        } else {
            f32::from(techniques[i].cooldown().max(1))
        }
    };
    let can_pickup = bar::can_pickup_or_practice(v, h);
    let practice = v.in_town() && can_pickup;
    let disabled = |i: usize| {
        c.life == 0
            || match i {
                2 if actor.school == crate::character::School::Embroiderer => {
                    c.silk.as_ref().is_none_or(|s| s.pins.is_empty())
                }
                3 => jumps == 0 || c.diving(),
                4 => stock == 0 || c.life >= max,
                bar::PICKUP => !can_pickup,
                bar::RECALL => {
                    h.recall.ticks == 0
                        && crate::recall::unavailable(h, v, actor.inn, arena).is_some()
                }
                _ => false,
            }
    };
    let draw = c
        .bow
        .as_ref()
        .and_then(|bow| bow.draw)
        .filter(|d| d.kind.slot() == 1 && !d.fired);
    let charge = draw.map(|d| (d.age(c.tick) as f32 / f32::from(d.full_at())).clamp(0., 1.));
    for (role, mut node) in &mut meters {
        let f = match role {
            Meter::Xp => xp,
            Meter::Life => c.life as f32 / max as f32,
            Meter::Recall => cast,
            Meter::Skill(1) if charge.is_some() => charge.unwrap_or_default(),
            Meter::Skill(i) => 1. - (cooldown(*i) as f32 / recovery(*i)).min(1.),
        };
        if node.width != percent(100. * f) {
            node.width = percent(100. * f);
        }
    }
    for (Symbol(i), mut img) in &mut bar.symbols {
        let handle = match *i {
            0..=2 => Some(&icons.0[p.tier()][techniques[*i].icon(air)]),
            4 => Some(&medicines.0[&bag.quick]),
            _ => None,
        };
        if let Some(handle) = handle
            && &img.image != handle
        {
            img.image = handle.clone();
        }
        let tint = if disabled(*i) {
            Color::srgba(0.72, 0.76, 0.78, 0.8)
        } else {
            Color::WHITE
        };
        if img.color != tint {
            img.color = tint;
        }
    }
    let mut hovered = None;
    for (Slot(i), mut border, cursor) in &mut bar.slots {
        let over = !v.map && cursor.is_some_and(|c| c.cursor_over);
        if over {
            hovered = Some(*i);
        }
        border.set_if_neq(BorderColor::all(
            if (*i == 0 && chain) || (*i == 1 && draw.is_some_and(|d| d.full)) {
                GOLD
            } else if disabled(*i) {
                EMPTY
            } else if over {
                JADE
            } else {
                Color::srgb_u8(58, 106, 104)
            },
        ));
    }
    let prev_shades = last_shades.get_or_insert([f32::NAN; 9]);
    for (Shade(i), mut shade) in &mut bar.shades {
        let f = match *i {
            bar::RECALL => cast,
            4 => cooldown(*i) as f32 / MEDICINE_TICKS as f32,
            0..=2 => cooldown(*i) as f32 / recovery(*i),
            _ => 0.,
        };
        if let Some(prev) = prev_shades.get_mut(*i) {
            if prev.to_bits() != f.to_bits() {
                *prev = f;
                shade.set_if_neq(mask(f));
            }
        } else {
            shade.set_if_neq(mask(f));
        }
    }
    for (field, mut text, mut node, mut tint, mut font) in &mut fields {
        let value = match *field {
            Field::Name => actor.name.clone(),
            Field::School => actor.school.definition().name.to_owned(),
            Field::Tip if let Some(i) = hovered => {
                let hint = match i {
                    0..=2 => {
                        let skill = techniques[i].skill(p);
                        let input = match (actor.school, i) {
                            (crate::character::School::Embroiderer, 0) => "按住分针，三针一轮",
                            (crate::character::School::Embroiderer, 1) => "滑步绷线，交叉结花",
                            (crate::character::School::Embroiderer, _) => "收线聚敌，成花增伤",
                            (crate::character::School::Umbrella, 0) => "按住三弄，持伞缓降",
                            (crate::character::School::Umbrella, 1) => "掷伞后走位引伞",
                            (crate::character::School::Umbrella, _) => "定向滑步",
                            (crate::character::School::Archer, 1) => "按住蓄力，松开发射",
                            (crate::character::School::Archer, 0) => "按住连射",
                            (crate::character::School::Archer, _) => "后撤射击",
                            (_, 0) => "连续点击追击",
                            (_, 1) if air => "空中震地",
                            (_, 1) => "重击",
                            _ => "突进",
                        };
                        let effect = if actor.school == crate::character::School::Archer && i == 1 {
                            format!(
                                "{:.2} 秒满弦，周身齐射 {} 人",
                                f32::from(crate::archery::full_at(skill.tier)) / 60.,
                                crate::archery::cap(skill.tier)
                            )
                        } else {
                            skill.effect.to_owned()
                        };
                        format!(
                            "{}  ·  {input}    {:.1} 米    {effect}",
                            skill.name, skill.reach
                        )
                    }
                    3 => format!("跳跃与空中身法    剩余 {jumps} / {MAX_JUMPS} 次"),
                    4 if stock == 0 => format!(
                        "{}已用完    打开行囊换药  [ {} ]",
                        bag.quick.name(),
                        key(13)
                    ),
                    4 if c.life >= max => "气血已满".into(),
                    4 => format!("服用{}    剩余 {stock} 份", bag.quick.name()),
                    bar::PICKUP if practice => "进入自由练习".into(),
                    bar::PICKUP if !can_pickup => "前往演武场入口练习，野外可拾取战利品".into(),
                    bar::PICKUP => "拾取附近战利品".into(),
                    _ => crate::recall::unavailable(h, v, actor.inn, arena)
                        .unwrap_or("归燕诀    保持静止，五秒后返回客栈")
                        .into(),
                };
                let cd = bar::countdown(cooldown(i));
                format!(
                    "[ {} ]   {hint}   {cd}    ·    右键改键",
                    key(bar::BINDINGS[i])
                )
            }
            Field::Life if c.life * 4 <= max => {
                tint.set_if_neq(TextColor(RED));
                format!("{} / {}", c.life, max)
            }
            Field::Level => format!("Lv.{}   巅峰 {}", p.level, p.prestige),
            Field::Life => {
                tint.set_if_neq(TextColor(JADE));
                format!("{} / {}", c.life, max)
            }
            Field::Xp => format!(
                "{}  {:.2}%",
                if p.level == 200 { "巅峰" } else { "经验" },
                xp * 100.
            ),
            Field::Action
                if v.map
                    && let Some(r) = region =>
            {
                let (min, max) = r.levels();
                let local = (h.feet(1.) - r.origin()).xz();
                format!(
                    "{}   ·   Lv.{min}～{max}       坐标  {:.0}，{:.0}",
                    r.name(),
                    local.x,
                    local.y
                )
            }
            Field::Action if let Some(r) = region => {
                if c.chain > 0 {
                    format!("{}    ·    {} 连击", r.name(), c.chain)
                } else {
                    r.name().into()
                }
            }
            Field::Action if let Some((r, t)) = trial => r.subtitle(t),
            Field::Action if v.in_town() && p.level == 200 && !v.map => {
                let k = if settings.bindings().any(|key| key == KeyCode::KeyV) {
                    "点击"
                } else {
                    "V"
                };
                format!("{}   ·   {}    [ {k}  问鼎 ]", v.home().name(), site.name)
            }
            Field::Action if v.in_town() => {
                format!("{}   ·   {}", v.scene.home().name(), site.name)
            }
            Field::Action => format!(
                "{}   ·   {}     {} 连击",
                crate::quests::Npc::Coach.at(v.home()).1,
                if arena.mobs.is_empty() {
                    "演练".into()
                } else {
                    format!("守卫 {count}")
                },
                c.chain
            ),
            Field::Guide
                if let Some((r, t)) = trial
                    && c.life > 0 =>
            {
                r.hint(t, &key(10))
            }
            Field::Result if let Some((r, t)) = trial => {
                r.result(t, c.life == 0, &key(10), &key(12))
            }
            Field::Guide if v.map => {
                if bar.network.as_deref().is_some_and(|n| n.party_len() > 1) {
                    format!(
                        "↑ 北    ·    朱红为当前位置    ·    天蓝为队友       [ {} ] 收起地图",
                        key(17)
                    )
                } else {
                    format!("↑ 北    ·    朱红为当前位置       [ {} ] 收起地图", key(17))
                }
            }
            Field::Guide if c.life == 0 && region.is_some() => String::new(),
            Field::Guide if practice => {
                format!("{}  挑战守卫       {}  自由练习", key(10), key(11))
            }
            Field::Guide if let Some(npc) = crate::residents::nearby(h, v) => {
                format!(
                    "{}   {}    ·    {}",
                    key(10),
                    npc.at(v.scene.home()).0,
                    npc.at(v.scene.home()).2
                )
            }
            Field::Guide
                if c.life > 0
                    && h.grounded
                    && v.scene.home() == crate::scene::City::Tianque
                    && let Some(hint) = quests.sky_prompt(region, v.position(h)) =>
            {
                format!("{}    {hint}", key(10))
            }
            Field::Guide
                if c.life > 0
                    && h.grounded
                    && v.scene.home() == crate::scene::City::Beiming
                    && let Some(hint) = quests.investigation_prompt(region, v.position(h)) =>
            {
                format!("{}    {hint}", key(10))
            }
            Field::Guide if let Some(r) = region => {
                let pos = (h.feet(1.) - r.origin()).xz();
                if let Some(boss) = duel::engaged(arena, h.feet(1.)) {
                    if boss.kind.is_leader() && (boss.windup > 0 || boss.slash > 0) {
                        use crate::wild::species::Area;
                        let hint = match boss.attack().area {
                            Area::Lane(_) => "向侧面闪避",
                            Area::Ring(_) => "避开圆环",
                            Area::Drop(_) => "离开落点",
                            Area::Sector(deg) if deg < 300. => "绕至身后",
                            Area::Sector(_) => "退至圈外",
                        };
                        format!("{}   ·   {hint}", boss.leader_cue())
                    } else if boss.windup > 0 || boss.slash > 0 {
                        boss.sequence.pattern.cue().into()
                    } else {
                        "留意红色预警    ·    避开后反击".into()
                    }
                } else if pos.y < 8. && pos.x.abs() < 6. {
                    format!("{}   原路返回{}", key(10), r.city().home().name())
                } else if let Some(home) = r.boss_home()
                    && pos.distance(home) < 8.
                    && let Some(dead) = arena.mobs.iter().find(|m| m.kind.is_boss() && m.hp == 0)
                {
                    format!("退至四米外    {}    再战{}", key(10), dead.kind.name())
                } else if c.life > 0
                    && h.grounded
                    && let Some((name, _)) = quests.discovery(r, pos)
                {
                    format!("{}    察看{}", key(10), name)
                } else {
                    String::new()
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
            Field::Guide if v.reading && v.scene == crate::scene::Scene::Chixia => site.note.into(),
            Field::Guide if v.reading => quests.town_note(site.name, site.note).into(),
            Field::Result if region.is_some() => String::new(),
            Field::Result if c.life == 0 => "败北    Esc  重新演武".into(),
            Field::Result if !arena.mobs.is_empty() && count == 0 => "清场    Esc  重新演武".into(),
            Field::History if bar.network.is_some() => String::new(),
            Field::History => {
                if (log.serial, log.lines.len()) != (history_cache.0, history_cache.1) {
                    history_cache.0 = log.serial;
                    history_cache.1 = log.lines.len();
                    history_cache.2.clear();
                    for (idx, line) in log.lines.iter().enumerate() {
                        if idx > 0 {
                            history_cache.2.push('\n');
                        }
                        history_cache.2.push_str(line);
                    }
                }
                let display = if history_cache.2.is_empty() {
                    Display::None
                } else {
                    Display::Flex
                };
                if node.display != display {
                    node.display = display;
                }
                if text.0 != history_cache.2 {
                    text.0.clone_from(&history_cache.2);
                }
                continue;
            }
            Field::Recall if h.recall.ticks > 0 => format!(
                "归燕诀    ·    {}     {:.1} 秒",
                actor.inn.destination().unwrap_or_default().0,
                5. * (1. - cast)
            ),
            Field::Skill(i) => {
                let color = if i == 0 && chain {
                    GOLD
                } else if disabled(i) {
                    Color::srgb_u8(157, 174, 179)
                } else {
                    PAPER
                };
                if tint.0 != color {
                    tint.0 = color;
                }
                match i {
                    1 if c
                        .bow
                        .as_ref()
                        .and_then(|b| b.draw)
                        .is_some_and(|d| d.full && !d.fired) =>
                    {
                        "满弦".into()
                    }
                    1 if let Some(f) = charge => format!("蓄力 {:.0}%", (f * 100.).floor()),
                    2 if let Some(s) = &c.silk
                        && !s.pins.is_empty() =>
                    {
                        let flower =
                            crate::silk::knot(&s.points(h.feet(1.) + Vec3::Y * 0.9, &arena.mobs))
                                .is_some();
                        let mut text = if flower { "结" } else { "收" }.to_owned();
                        for i in 0..3 {
                            text.push(match s.pins.get(i) {
                                None => '○',
                                Some((_, t)) if t.saturating_sub(c.tick) < 36 => '·',
                                _ => '●',
                            });
                        }
                        text
                    }
                    0..=2 if air && actor.school == crate::character::School::Embroiderer => {
                        ["穿云针", "掠燕", "垂绣"][i].into()
                    }
                    0 if c.rain.as_ref().is_some_and(|r| r.flight.is_some()) => "指墨三弄".into(),
                    1 if let Some(f) = c.rain.as_ref().and_then(|r| r.flight.as_ref()) => {
                        if f.age < 22 {
                            "掷伞".into()
                        } else if f.age >= f.returning() {
                            "归伞中".into()
                        } else {
                            format!("留云 · {}", (f.returning() - 1 - f.age) / 18)
                        }
                    }
                    0..=2 if air && actor.school == crate::character::School::Umbrella => {
                        ["浮云三弄", "落花聚", "轻鸿借风"][i].into()
                    }
                    0..=2 if air && actor.school == crate::character::School::Archer => {
                        ["凌空连珠", "俯月", "回燕"][i].into()
                    }
                    0..=2 => {
                        let skill = actor.slots()[i].skill(p);
                        skill.name.to_owned()
                    }
                    3 if h.can_flip() && !disabled(i) => format!("前翻 {jumps}/{MAX_JUMPS}"),
                    3 => format!("跳跃 {jumps}/{MAX_JUMPS}"),
                    4 if stock == 0 => "缺药".into(),
                    4 => bag.quick.name().into(),
                    bar::PICKUP if practice => "练习".into(),
                    bar::PICKUP => "拾取".into(),
                    _ => "归燕诀".into(),
                }
            }
            Field::Countdown(i) => bar::countdown(cooldown(i)),
            Field::Key(i) => {
                let caption = bar::caption(i, &settings, h, chain, stock);
                let size = bevy::text::FontSize::Px(bar::key_size(i, &caption));
                if font.font_size != size {
                    font.font_size = size;
                }
                caption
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
    network: Option<Res<crate::multiplayer::Network>>,
    visit: Single<&Visit, With<LocalPlayer>>,
    arenas: Res<Arenas>,
    camera: Single<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut values: Query<(
        &mut Damage,
        &mut Text,
        &mut TextColor,
        &mut Node,
        &mut UiTransform,
    )>,
) {
    let arena = arenas.get(visit.scene);
    let (camera, transform) = *camera;
    let unit = camera.logical_viewport_size().map_or(1., scale);
    for (mut slot, mut text, mut color, mut node, mut ui) in &mut values {
        if let Some(m) = arena.mobs.get(slot.index)
            && m.number_time > 0
            && let Ok(p) = camera.world_to_viewport(
                transform,
                network.as_ref().map_or(m.pos, |n| n.motion.position(m))
                    + Vec3::Y * 1.86 * m.scale(),
            )
        {
            let phase = 1. - m.number_time as f32 / 20.;
            ui.set_if_neq(UiTransform::from_scale(Vec2::splat(unit)));
            let left = px(p.x + unit * if m.face.x > 0. { -53. } else { 31. });
            let top = px(p.y - (42. + phase * 20.) * unit);
            if node.display != Display::Flex || node.left != left || node.top != top {
                node.display = Display::Flex;
                node.left = left;
                node.top = top;
            }
            if slot.shown != Some((m.damage, m.critical)) {
                slot.shown = Some((m.damage, m.critical));
                text.0 = if m.critical {
                    format!("会心 {}", m.damage)
                } else {
                    m.damage.to_string()
                };
            }
            let tint = if m.critical {
                RED
            } else if m.damage >= 16 {
                GOLD
            } else {
                PAPER
            };
            color.set_if_neq(TextColor(tint.with_alpha(((1. - phase) * 3.).min(1.))));
        } else if node.display != Display::None {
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

#[cfg(test)]
mod tests;
