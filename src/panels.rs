//! Local overlays consume their own keys before the fixed simulation samples input.
use crate::{
    character::{Character, LocalPlayer},
    inventory::{Bag, Product},
    movement::Hero,
    progression::{Progress, QIGONG},
    quests::{Npc, Quests},
    save::{Profile, Session},
    scene::{Region, Scene},
    services::{Dialogue, Effect},
    settings::Menu,
    town::Visit,
};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Character,
    Skills,
    Bag,
    Training,
    Tasks,
    Talk,
}

#[derive(Resource, Default)]
pub struct Panels {
    pub mark: Option<crate::scene::Region>,
    page: Option<Page>,
    closing: bool,
    selected: usize,
    status: String,
    dialogue: Option<Dialogue>,
    message: String,
    remaining: f32,
}
impl Panels {
    fn close(&mut self) {
        self.page = None;
        self.closing = true;
        self.dialogue = None;
    }
    pub fn bag_open(&self) -> bool {
        self.page == Some(Page::Bag)
    }
    pub fn blocks(&self) -> bool {
        self.page.is_some() || self.closing
    }
    pub fn notify(&mut self, message: String) {
        self.message = message;
        self.remaining = 5.;
    }
}
pub fn closed(panels: Option<Res<Panels>>) -> bool {
    panels.is_none_or(|p| p.page.is_none())
}

pub fn install(app: &mut App) {
    app.init_resource::<Panels>()
        .add_systems(
            PreUpdate,
            input
                .after(bevy::input::InputSystems)
                .after(crate::settings::MenuInput)
                .run_if(not(resource_exists::<crate::loading::Loading>))
                .run_if(not(resource_exists::<crate::login::Login>)),
        )
        .add_systems(PostStartup, load_impressions)
        .add_systems(Update, (notices, draw, show_impressions).chain());
}
fn snapshot(
    c: &Character,
    h: &Hero,
    v: &Visit,
    p: &Progress,
    b: &Bag,
    q: &Quests,
    session: Option<&Session>,
) -> Profile {
    let mut data = session.map_or_else(Profile::default, Session::snapshot);
    data.id = c.id;
    data.name = c.name.clone();
    data.inn = c.inn;
    data.school = c.school;
    data.weapon = c.weapon;
    data.life = h.combat.life.max(1);
    data.progress = p.clone();
    data.bag = b.clone();
    data.quests = q.clone();
    if v.in_town() && h.grounded && h.support_y.abs() < 0.15 {
        data.safe = Visit::local(h).to_array();
    }
    data.region = if let Scene::Field(r) = v.scene {
        Some(r)
    } else {
        None
    };
    data
}
type Customer<'a> = (
    &'a mut Character,
    &'a mut Hero,
    &'a mut Visit,
    &'a mut Progress,
    &'a mut Bag,
    &'a mut Quests,
);
pub fn input(
    mut panels: ResMut<Panels>,
    menu: Res<Menu>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<crate::settings::Settings>,
    mut session: Option<ResMut<Session>>,
    mut arenas: ResMut<crate::scene::Arenas>,
    local: Single<Customer, With<LocalPlayer>>,
) {
    let (mut c, mut h, mut v, mut p, mut b, mut q) = local.into_inner();
    panels.closing = false;
    if menu.blocks_game() || v.map {
        return;
    }
    let pressed = |idx: usize| keys.just_pressed(settings.extra[idx]);
    let active = panels.page;
    use KeyCode::*;
    if active.is_none() {
        if pressed(6) {
            panels.page = Some(Page::Character)
        } else if pressed(5) {
            panels.page = Some(Page::Bag)
        } else if pressed(7) && h.combat.life > 0 {
            panels.page = Some(Page::Training)
        } else if pressed(8) {
            panels.page = Some(Page::Tasks)
        } else if pressed(2)
            && let Some(npc) = crate::residents::nearby(&h, &v)
        {
            let mut d = if npc == Npc::Boatman && !v.in_town() {
                Dialogue::return_ferry()
            } else {
                Dialogue::new(npc)
            };
            d.sync_keys(&settings);
            panels.dialogue = Some(d);
            panels.page = Some(Page::Talk);
            h.recall.ticks = 0;
        }
        if panels.page.is_some() {
            panels.status.clear();
            v.reading = false;
        }
        return;
    }
    if active != Some(Page::Talk)
        && (keys.just_pressed(Escape)
            || active == Some(Page::Bag) && pressed(5)
            || matches!(active, Some(Page::Character | Page::Skills)) && pressed(6)
            || active == Some(Page::Training) && pressed(7)
            || active == Some(Page::Tasks) && pressed(8))
    {
        panels.close();
        return;
    }
    let enter = keys.just_pressed(Enter);
    if matches!(active, Some(Page::Character | Page::Skills)) && enter {
        panels.page = Some(if active == Some(Page::Character) {
            Page::Skills
        } else {
            Page::Character
        });
        return;
    }
    if active == Some(Page::Tasks) {
        if enter {
            q.cycle();
        }
        return;
    }
    if !matches!(active, Some(Page::Training | Page::Talk)) {
        return;
    }
    if active == Some(Page::Training) {
        let delta = if keys.just_pressed(ArrowUp) {
            -4
        } else if keys.just_pressed(ArrowDown) {
            4
        } else if keys.just_pressed(ArrowLeft) {
            -1
        } else if keys.just_pressed(ArrowRight) {
            1
        } else {
            0
        };
        if delta != 0 {
            panels.selected = (panels.selected as i32 + delta).rem_euclid(16) as usize;
            panels.status.clear();
        }
        if !enter {
            return;
        }
    }
    let mut staged = snapshot(&c, &h, &v, &p, &b, &q, session.as_deref());
    let result = if active == Some(Page::Training) {
        staged
            .progress
            .train(panels.selected)
            .map(|_| Effect::Save(format!("{}   修炼成功", QIGONG[panels.selected])))
    } else if let Some(d) = &mut panels.dialogue {
        if Some(d.npc) != crate::residents::nearby(&h, &v) {
            panels.close();
            return;
        }
        if keys.get_just_pressed().next().is_none() {
            return;
        }
        panels.status.clear();
        panels.dialogue.as_mut().unwrap().input(&keys, &mut staged)
    } else {
        return;
    };
    let mut destination = None;
    let reply = match result {
        Err(e) => {
            panels.status = e;
            return;
        }
        Ok(Effect::None) => return,
        Ok(Effect::Close) => {
            panels.close();
            return;
        }
        Ok(Effect::Mark(r)) => {
            panels.mark = Some(r);
            panels.close();
            v.map = true;
            return;
        }
        Ok(Effect::Skills) => {
            panels.page = Some(Page::Skills);
            return;
        }
        Ok(Effect::Save(msg)) => msg,
        Ok(effect @ (Effect::Ferry | Effect::SouthGate)) => {
            if effect == Effect::Ferry && v.in_town() {
                let pos = vec2(5., 12.7);
                if !Region::Reed.walkable(pos) {
                    panels.status = "码头暂不可用".into();
                    return;
                }
                staged.region = Some(Region::Reed);
                destination = Some((Scene::Field(Region::Reed), Hero::field(Region::Reed, pos)));
                "抵达白芦渡".into()
            } else {
                let pos = if effect == Effect::Ferry {
                    vec2(48., 39.9)
                } else {
                    Region::Chama.gate()
                };
                staged.region = None;
                staged.safe = pos.to_array();
                destination = Some((Scene::Town, Hero::in_town(pos)));
                "抵达青墨镇".into()
            }
        }
    };
    // Validate the full transaction, then publish only after its durable revision.
    if let Some(s) = session.as_deref_mut()
        && let Err(err) = s.write(staged.clone())
    {
        panels.status = err;
        return;
    }
    let advanced = c.level_notice(&p, &staged.progress);
    c.inn = staged.inn;
    h.combat.life = staged.life;
    *b = staged.bag;
    *p = staged.progress;
    *q = staged.quests;
    panels.status = reply;
    if let Some(message) = advanced {
        panels.status.push('\n');
        panels.status.push_str(&message);
    }
    if let Some((scene, spawn)) = destination {
        arenas.get_mut(scene);
        v.scene = scene;
        h.relocate(spawn);
        panels.close();
        let msg = panels.status.clone();
        panels.notify(msg);
    }
}
fn training(p: &Progress, i: usize) -> String {
    let effects = [
        "攻击 +2",
        "忽视护体 +2%",
        "会心 +1%",
        "暴击伤害 +5%",
        "气血上限 +2%",
        "护体 +2",
        "击杀后恢复气血，随等级提高",
        "药效 +2%",
        "移速 +0.8%",
        "闪避 +1%",
        "二段跳和空中移动 +0.5%",
        "突进距离及伤害 +1%",
        "剑招范围 +1%",
        "连斩攻速 +1%",
        "震地半径及伤害 +1%",
        "连击每层增伤 +0.1%，最多十层",
    ];
    let mut s = format!(
        "太玄剑经    ·    可用 {} 点        已修 {} 点\n\n",
        p.points(),
        p.spent()
    );
    for (n, name) in QIGONG.iter().enumerate() {
        if n % 4 == 0 {
            s += ["攻  ", "守  ", "身  ", "剑  "][n / 4];
        }
        s += &format!(
            " {} {} {:02}  ",
            if n == i { "◆" } else { "  " },
            name,
            p.qigong[n]
        );
        if n % 4 == 3 {
            s += "\n\n";
        }
    }
    s += &format!(
        "{}   {} / 20      每级{}\n\n方向键  选门      Enter  修炼一点      Esc  返回",
        QIGONG[i], p.qigong[i], effects[i]
    );
    s
}
fn notices(
    mut panels: ResMut<Panels>,
    local: Single<(&mut Hero, &mut crate::loot::Journal), With<LocalPlayer>>,
) {
    let (mut h, mut journal) = local.into_inner();
    if let Some(text) = h.recall.notice.take() {
        panels.notify(text.into());
    }
    let mut message = journal.milestone.take().unwrap_or_default();
    if let Some(rare) = journal.rare.take() {
        if !message.is_empty() {
            message.push('\n');
        }
        message += &format!("拾获珍品   ·   {}", rare.name());
    }
    if !message.is_empty() {
        panels.notify(message);
    }
}

fn skills(c: &Character, p: &Progress, settings: &crate::settings::Settings) -> String {
    let mut s = format!("{}    ·    重剑武诀   第 {} 阶\n", c.name, p.tier() + 1);
    let previous = Progress {
        level: (p.tier() as u16 * 30).saturating_sub(1).max(1),
        ..p.clone()
    };
    for (i, kind) in c.slots().into_iter().enumerate() {
        let (skill, old) = (kind.skill(p), kind.skill(&previous));
        s += &format!(
            "\n{}    {}   →   {}      {:.2} → {:.2} m    {:.0}° → {:.0}°\n",
            settings.key_label(i + 5),
            old.name,
            skill.name,
            old.reach,
            skill.reach,
            old.degrees,
            skill.degrees
        );
        s += &format!("       {}    →   {}\n", old.effect, skill.effect);
    }
    s += &format!(
        "\n震地半径 {:.1} m      突进位移 {:.1} m\n",
        crate::combat::Strike::Plunge.skill(p).reach,
        crate::combat::Strike::Dash.skill(p).distance
    );
    if p.tier() == 6 {
        s += "已达当前最高阶"
    } else {
        s += &format!("下一阶    Lv.{}", (p.tier() + 1) * 30);
    }
    s += "       Enter  查看属性";
    s
}

#[derive(Component)]
enum Surface {
    Notice,
    Sheet,
}

const SEALS: [Product; 2] = [Product::FishSeal, Product::PineSeal];

#[derive(Component)]
struct SealArt(Product);

#[derive(Component)]
enum Imprint {
    Strip,
    Stamp(Product),
}

fn impressions(ui: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    ui.spawn((
        Imprint::Strip,
        Node {
            display: Display::None,
            width: px(112),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(22),
            border: UiRect::left(px(1)),
            ..default()
        },
        BorderColor::all(Color::srgb_u8(134, 116, 78)),
        BackgroundColor(Color::srgba_u8(16, 48, 54, 247)),
    ))
    .with_children(|strip| {
        for product in SEALS {
            strip
                .spawn((
                    Imprint::Stamp(product),
                    Node {
                        display: Display::None,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(5),
                        ..default()
                    },
                ))
                .with_children(|stamp| {
                    stamp.spawn((
                        SealArt(product),
                        ImageNode::default().with_mode(NodeImageMode::Stretch),
                        Node {
                            width: px(64),
                            height: px(64),
                            ..default()
                        },
                    ));
                    stamp.spawn((
                        Text::new(product.name()),
                        TextFont::from_font_size(14.).with_font(font.clone()),
                        TextColor(Color::srgb_u8(248, 213, 155)),
                        TextLayout::no_wrap(),
                    ));
                });
        }
    });
}

fn load_impressions(mut art: Query<(&SealArt, &mut ImageNode)>, mut images: ResMut<Assets<Image>>) {
    for (seal, mut node) in &mut art {
        node.image = images.add(crate::satchel::icons::seal(seal.0));
    }
}

fn show_impressions(
    panels: Res<Panels>,
    bag: Single<&Bag, With<LocalPlayer>>,
    mut marks: Query<(&Imprint, &mut Node)>,
) {
    for (mark, mut node) in &mut marks {
        let visible = panels.page == Some(Page::Character)
            && match mark {
                Imprint::Strip => SEALS.iter().any(|p| bag.unlocked.contains(p)),
                Imprint::Stamp(product) => bag.unlocked.contains(product),
            };
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
}

pub fn setup(cmd: &mut Commands, font: Handle<Font>) {
    for (role, y, sz) in [(Surface::Notice, 14., 17.), (Surface::Sheet, 14., 16.)] {
        let sheet = matches!(role, Surface::Sheet);
        cmd.spawn((
            GlobalZIndex(if sheet { 31 } else { 29 }),
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                top: percent(y),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
            role,
        ))
        .with_children(|ui| {
            ui.spawn((
                Node {
                    padding: UiRect::axes(
                        px(if sheet { 34. } else { 19. }),
                        px(if sheet { 24. } else { 9. }),
                    ),
                    border: UiRect::left(px(3)),
                    ..default()
                },
                BackgroundColor(Color::srgba_u8(9, 32, 43, 244)),
                BorderColor::all(Color::srgb_u8(212, 171, 99)),
                Text::default(),
                TextFont::from_font_size(sz).with_font(font.clone()),
                TextColor(Color::srgb_u8(248, 229, 187)),
                TextLayout::no_wrap(),
            ));
            if sheet {
                impressions(ui, &font);
            }
        });
    }
}

fn draw(
    mut panels: ResMut<Panels>,
    time: Res<Time>,
    settings: Res<crate::settings::Settings>,
    local: Single<(&Character, &Progress, &Hero, &Bag, &Quests, &Visit), With<LocalPlayer>>,
    mut nodes: Query<(&Surface, &mut Node, &Children)>,
    mut texts: Query<&mut Text>,
) {
    panels.remaining = (panels.remaining - time.delta_secs()).max(0.);
    for (surface, mut node, children) in &mut nodes {
        let content = match surface {
            Surface::Notice if panels.remaining > 0. && panels.page.is_none() => {
                panels.message.clone()
            }
            Surface::Sheet if panels.page == Some(Page::Skills) => {
                skills(local.0, local.1, &settings)
            }
            Surface::Sheet if panels.page == Some(Page::Training) => {
                format!("{}\n{}", training(local.1, panels.selected), panels.status)
            }
            Surface::Sheet if panels.page == Some(Page::Tasks) => {
                local.4.list(local.1.level, &local.0.name)
            }
            Surface::Sheet if panels.page == Some(Page::Talk) => {
                let (c, p, h, b, q, v) = *local;
                let profile = snapshot(c, h, v, p, b, q, None);
                format!(
                    "{}\n{}",
                    panels.dialogue.as_ref().unwrap().body(&profile),
                    panels.status
                )
            }
            Surface::Sheet if panels.page == Some(Page::Character) => {
                let (c, p, h, ..) = *local;
                let s = p.stats();
                format!(
                    "剑  客    ·    {}              Lv.{}    巅峰 {}\n\n气血     {} / {}          经验     {} / {}\n\n攻击     {}      护体     {}      闪避     {:.1}%\n暴击     {:.1}%     暴伤     {:.0}%     移速     {:.2}\n\n破晓     +{}        太玄剑经     {} 点可用\n\n武功     第 {} 阶      造型     {}      剑光     {}\n\nEnter    查看武功                          Esc    返回",
                    c.name,
                    p.level,
                    p.prestige,
                    h.combat.life,
                    s.max_life,
                    p.current_xp(),
                    p.needed(),
                    s.attack,
                    s.defense,
                    s.dodge * 100.,
                    s.crit * 100.,
                    s.crit_damage * 100.,
                    s.speed,
                    p.enhancement,
                    p.points(),
                    p.tier() + 1,
                    p.look(),
                    p.glow()
                )
            }
            _ => {
                if node.display != Display::None {
                    node.display = Display::None;
                }
                continue;
            }
        };
        node.display = Display::Flex;
        if let Ok(mut txt) = texts.get_mut(children[0])
            && txt.0 != content
        {
            txt.0 = content;
        }
    }
}

#[test]
fn character_imprints_follow_local_unlocks_and_hide_on_other_pages() {
    for (first, expected) in [
        (Product::FishSeal, [true, true, false]),
        (Product::PineSeal, [true, false, true]),
    ] {
        let mut app = App::new();
        app.init_resource::<Panels>()
            .add_systems(Update, show_impressions);
        app.world_mut().resource_mut::<Panels>().page = Some(Page::Character);
        let parts = [
            Imprint::Strip,
            Imprint::Stamp(Product::FishSeal),
            Imprint::Stamp(Product::PineSeal),
        ]
        .map(|tag| app.world_mut().spawn((tag, Node::default())).id());
        let visible = |app: &App| {
            parts.map(|id| app.world().get::<Node>(id).unwrap().display == Display::Flex)
        };
        let mut bag = Bag {
            gold: 900,
            ..default()
        };
        bag.buy(Product::Tassel, 1, false).unwrap();
        let actor = app.world_mut().spawn((LocalPlayer, bag)).id();
        app.update();
        assert_eq!(visible(&app), [false; 3]);
        app.world_mut()
            .get_mut::<Bag>(actor)
            .unwrap()
            .buy(first, 1, true)
            .unwrap();
        app.update();
        assert_eq!(visible(&app), expected);
        let second = if first == Product::FishSeal {
            Product::PineSeal
        } else {
            Product::FishSeal
        };
        app.world_mut()
            .get_mut::<Bag>(actor)
            .unwrap()
            .buy(second, 1, true)
            .unwrap();
        app.update();
        assert_eq!(visible(&app), [true; 3]);
        assert_eq!(app.world().get::<Bag>(actor).unwrap().gold, 0);
        app.world_mut().resource_mut::<Panels>().page = Some(Page::Tasks);
        app.update();
        assert_eq!(visible(&app), [false; 3]);
    }
}
