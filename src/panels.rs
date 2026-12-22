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
}

#[derive(Resource, Default)]
pub struct Panels {
    page: Option<Page>,
    closing: bool,
    message: String,
    remaining: f32,
}
impl Panels {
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
        .add_systems(Update, draw);
}
pub fn input(
    mut panels: ResMut<Panels>,
    menu: Res<Menu>,
    keys: Res<ButtonInput<KeyCode>>,
    visit: Single<&Visit, With<LocalPlayer>>,
) {
    panels.closing = false;
    if menu.blocks_game() || visit.map {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyC) {
        if panels.page.take().is_some() {
            panels.closing = true;
        } else if keys.just_pressed(KeyCode::KeyC) {
            panels.page = Some(Page::Character);
        }
    }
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
            Surface::Sheet if panels.page == Some(Page::Character) => {
                let (c, p, h) = *local;
                let s = p.stats();
                format!(
                    "剑  客    ·    {}              Lv.{}    巅峰 {}\n\n气血     {} / {}          经验     {} / {}\n\n攻击     {}      护体     {}      闪避     {:.1}%\n暴击     {:.1}%     暴伤     {:.0}%     移速     {:.2}\n\n破晓     +{}        太玄剑经     {} 点可用\n\n武功     第 {} 阶      造型     {}      剑光     {}\n\nC    合卷                                      Esc    返回",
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
