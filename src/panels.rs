//! Local overlays consume their own keys before the fixed simulation samples input.
use crate::{
    character::{Character, LocalPlayer},
    movement::Hero,
    progression::Progress,
    settings::Menu,
    town::Visit,
};
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Character,
    Skills,
    Bag,
    Inn,
}

#[derive(Resource, Default)]
pub struct Panels {
    pub mark: Option<crate::scene::Region>,
    page: Option<Page>,
    closing: bool,
    message: String,
    remaining: f32,
}
impl Panels {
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
        .add_systems(Update, (notices, draw).chain());
}
pub fn input(
    mut panels: ResMut<Panels>,
    menu: Res<Menu>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<crate::settings::Settings>,
    local: Single<(&mut Character, &Hero, &Visit), With<LocalPlayer>>,
) {
    let (mut c, h, visit) = local.into_inner();
    panels.closing = false;
    if menu.blocks_game() || visit.map {
        return;
    }
    let pressed = |idx: usize| keys.just_pressed(settings.extra[idx]);
    let active = panels.page;
    if active.is_some()
        && (keys.just_pressed(KeyCode::Escape)
            || active == Some(Page::Bag) && pressed(5)
            || matches!(active, Some(Page::Character | Page::Skills)) && pressed(6))
    {
        panels.page = None;
        panels.closing = true;
        return;
    }
    if active.is_none() {
        if pressed(6) {
            panels.page = Some(Page::Character)
        } else if pressed(5) {
            panels.page = Some(Page::Bag)
        } else if visit.in_town() && pressed(2) && Visit::local(h).distance(crate::town::SPAWN) < 5.
        {
            panels.page = Some(Page::Inn)
        }
    } else if matches!(active, Some(Page::Character | Page::Skills))
        && keys.just_pressed(KeyCode::Enter)
    {
        panels.page = Some(if active == Some(Page::Character) {
            Page::Skills
        } else {
            Page::Character
        });
    } else if active == Some(Page::Inn) && keys.just_pressed(KeyCode::Enter) {
        if crate::recall::bind(&mut c.inn, crate::character::InnId::RAIN, true).is_ok() {
            panels.notify("已登记听雨客栈".into());
        }
        panels.page = None;
        panels.closing = true;
    }
}
fn notices(
    mut panels: ResMut<Panels>,
    local: Single<(&mut Hero, &mut crate::loot::Journal), With<LocalPlayer>>,
) {
    let (mut h, mut journal) = local.into_inner();
    if let Some(text) = h.recall.notice.take() {
        panels.notify(text.into());
    }
    if let Some(s) = journal.milestone.take() {
        panels.notify(s);
    }
    if let Some(rare) = journal.rare.take() {
        panels.notify(format!("拾获珍品   ·   {}", rare.name()));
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
pub fn setup(cmd: &mut Commands, font: Handle<Font>) {
    for (role, y, sz) in [(Surface::Notice, 14., 17.), (Surface::Sheet, 21., 18.)] {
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
        });
    }
}

fn draw(
    mut panels: ResMut<Panels>,
    time: Res<Time>,
    settings: Res<crate::settings::Settings>,
    local: Single<(&Character, &Progress, &Hero), With<LocalPlayer>>,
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
            Surface::Sheet if panels.page == Some(Page::Inn) => format!(
                "听雨客栈    ·    顾三娘\n\n{}少侠，要在此登记归燕诀落点吗？\n\nEnter  确认登记           Esc  取消",
                local.0.name
            ),
            Surface::Sheet if panels.page == Some(Page::Character) => {
                let (c, p, h) = *local;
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
