//! Local overlays consume their own keys before the fixed simulation samples input.
mod dialogue;
mod manual;
mod model;
pub(crate) mod model_preview;
mod spin;
pub(crate) use model::PreviewPart;
mod paper;
mod runes;
mod sheets;
#[cfg(test)]
mod tests;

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
    form: manual::Selection,
    inspect: Option<usize>,
    clicked: Option<paper::Action>,
    failed: bool,
    status: String,
    dialogue: Option<Dialogue>,
    message: String,
    remaining: f32,
}
impl Panels {
    fn show_skills(&mut self, p: &Progress) {
        self.page = Some(Page::Skills);
        self.form = manual::Selection::current(p);
        self.dialogue = None;
    }
    fn close(&mut self) {
        self.page = None;
        self.closing = true;
        self.dialogue = None;
        self.inspect = None;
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
    if app.is_plugin_added::<bevy::render::RenderPlugin>() {
        model::install(app);
    }
    app.init_resource::<Panels>()
        .init_resource::<spin::Spin>()
        .add_systems(
            PreUpdate,
            (
                pointer,
                input,
                spin::drag.run_if(crate::settings::menu_closed),
            )
                .chain()
                .after(bevy::ui::UiSystems::Focus)
                .after(bevy::input::InputSystems)
                .after(crate::settings::MenuInput)
                .run_if(not(resource_exists::<crate::loading::Loading>))
                .run_if(not(resource_exists::<crate::login::Login>)),
        )
        .add_systems(Startup, paper::load)
        .add_systems(Update, (notices, toast, draw).chain());
}
fn pointer(
    mut panels: ResMut<Panels>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut regions: Query<(
        &paper::Action,
        &bevy::ui::RelativeCursorPosition,
        &mut BorderColor,
    )>,
) {
    panels.clicked = None;
    for (&action, position, mut edge) in &mut regions {
        edge.set_if_neq(BorderColor::all(if position.cursor_over {
            paper::GOLD
        } else {
            Color::NONE
        }));
        if position.cursor_over && mouse.just_pressed(MouseButton::Left) {
            panels.clicked = Some(action);
        }
    }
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
    let active = panels.page;
    use KeyCode::*;
    use paper::Action;
    // Local synthetic edges never enter the gameplay or menu key stream.
    let mut pointer_keys = ButtonInput::default();
    let keys = if let Some(action) = panels.clicked.take() {
        match action {
            Action::Key(k) => pointer_keys.press(k),
            Action::Form(form) => {
                panels.form = form;
                return;
            }
            Action::Train(i) => {
                panels.selected = i;
                panels.status.clear();
                return;
            }
            Action::Inspect(i) => {
                panels.inspect = Some(i);
                return;
            }
            Action::Quick => {
                pointer_keys.press(ShiftLeft);
                pointer_keys.press(settings.extra[0]);
            }
            Action::Option(i) | Action::Adjust(i) => {
                if let Some(dialogue) = &mut panels.dialogue {
                    dialogue.select(i);
                }
                pointer_keys.press(if matches!(action, Action::Adjust(_)) {
                    ArrowRight
                } else {
                    Enter
                });
            }
        }
        &pointer_keys
    } else {
        &*keys
    };
    let pressed = |idx: usize| keys.just_pressed(settings.extra[idx]);
    if active.is_none() {
        if pressed(10) {
            panels.show_skills(&p);
        } else if pressed(6) {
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
            panels.failed = false;
            v.reading = false;
        }
        return;
    }
    if active != Some(Page::Talk)
        && (keys.just_pressed(Escape)
            || active == Some(Page::Skills) && pressed(10)
            || active == Some(Page::Bag) && pressed(5)
            || matches!(active, Some(Page::Character | Page::Skills)) && pressed(6)
            || active == Some(Page::Training) && pressed(7)
            || active == Some(Page::Tasks) && pressed(8))
    {
        panels.close();
        return;
    }
    let enter = keys.just_pressed(Enter);
    if active == Some(Page::Character) && (enter || pressed(10)) {
        panels.show_skills(&p);
        return;
    }
    if active == Some(Page::Skills) {
        if enter {
            panels.page = Some(Page::Character);
        } else {
            panels.form.navigate(keys);
        }
        return;
    }
    if active == Some(Page::Tasks) {
        let all = crate::quests::Quest::ALL;
        if keys.just_pressed(ArrowUp) || keys.just_pressed(ArrowDown) {
            let focus = panels
                .inspect
                .or_else(|| all.iter().position(|&t| Some(t) == q.current()))
                .unwrap_or(0);
            let step = if keys.just_pressed(ArrowDown) {
                1
            } else {
                all.len() - 1
            };
            panels.inspect = Some((focus + step) % all.len());
        } else if enter {
            if let Some(i) = panels.inspect {
                q.follow(all[i]);
            } else {
                q.cycle();
            }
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
    if active == Some(Page::Talk) {
        let Some(d) = &panels.dialogue else { return };
        if Some(d.npc) != crate::residents::nearby(&h, &v) {
            panels.close();
            return;
        }
        if keys.get_just_pressed().next().is_none() {
            return;
        }
        panels.status.clear();
    }
    let mut staged = snapshot(&c, &h, &v, &p, &b, &q, session.as_deref());
    let result = if active == Some(Page::Training) {
        staged
            .progress
            .train(panels.selected)
            .map(|_| Effect::Save(format!("{}   修炼成功", QIGONG[panels.selected])))
    } else if let Some(d) = &mut panels.dialogue {
        d.input(keys, &mut staged)
    } else {
        return;
    };
    panels.failed = false;
    let mut destination = None;
    let reply = match result {
        Err(e) => {
            panels.failed = true;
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
            panels.show_skills(&p);
            return;
        }
        Ok(Effect::Save(msg)) => msg,
        Ok(effect @ (Effect::Ferry | Effect::SouthGate)) => {
            if effect == Effect::Ferry && v.in_town() {
                let pos = vec2(5., 12.7);
                if !Region::Reed.walkable(pos) {
                    panels.failed = true;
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
        panels.failed = true;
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

const SEALS: [Product; 2] = [Product::FishSeal, Product::PineSeal];

#[derive(Component)]
struct Notice;
#[derive(Component)]
struct Overlay;

pub fn setup(cmd: &mut Commands, font: Handle<Font>) {
    cmd.spawn((
        Overlay,
        GlobalZIndex(31),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba_u8(1, 13, 22, 168)),
    ));
    cmd.spawn((
        Notice,
        GlobalZIndex(29),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: percent(14),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ))
    .with_child((
        Node {
            padding: UiRect::axes(px(23), px(11)),
            border: UiRect::horizontal(px(2.)),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(8, 34, 41, 240)),
        BorderColor::all(paper::GOLD),
        Text::default(),
        TextFont::from_font_size(16.).with_font(font),
        TextColor(paper::PAPER),
        TextLayout::no_wrap().with_justify(Justify::Center),
    ));
}

fn toast(
    mut panels: ResMut<Panels>,
    time: Res<Time>,
    notice: Single<(&mut Node, &Children), With<Notice>>,
    mut texts: Query<&mut Text>,
) {
    let (mut node, children) = notice.into_inner();
    panels.remaining = (panels.remaining - time.delta_secs()).max(0.);
    let show = panels.remaining > 0. && panels.page.is_none();
    let display = if show { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    if show
        && let Ok(mut text) = texts.get_mut(children[0])
        && text.0 != panels.message
    {
        text.0.clone_from(&panels.message);
    }
}

// UI trees are only rebuilt on actual page changes. Keeping the tree intact
// between interactions also keeps pointer hit-testing stable.
#[derive(PartialEq)]
struct Sheet {
    page: Page,
    profile: Profile,
    scale: f32,
    dialogue: Option<Dialogue>,
    selected: usize,
    form: manual::Selection,
    inspect: Option<usize>,
    status: String,
    failed: bool,
    settings: crate::settings::Settings,
}
fn draw(
    mut cmd: Commands,
    panels: Res<Panels>,
    window: Single<&Window>,
    root: Single<(Entity, &mut Node), With<Overlay>>,
    local: Single<(&Character, &Progress, &Hero, &Bag, &Quests, &Visit), With<LocalPlayer>>,
    settings: Res<crate::settings::Settings>,
    ink: Res<crate::hud::Ink>,
    art: Res<paper::Library>,
    icons: Res<crate::satchel::icons::Icons>,
    skills: Res<crate::hud::Emblems>,
    mut last: Local<Option<Sheet>>,
) {
    let (entity, mut node) = root.into_inner();
    let Some(page) = panels.page.filter(|&p| p != Page::Bag) else {
        if last.take().is_some() {
            node.display = Display::None;
            cmd.entity(entity).despawn_children();
        }
        return;
    };
    let (c, p, h, b, q, v) = *local;
    let size = window.resolution.size();
    let scale = (size.x / 900.).min(size.y / 545.).min(1.5);
    if scale <= 0. {
        return;
    }
    let mut profile = snapshot(c, h, v, p, b, q, None);
    // Saving a defeated character requires a respawn. Show their actual HP here.
    profile.life = h.combat.life;
    let sheet = Sheet {
        profile,
        scale,
        page,
        dialogue: panels.dialogue.clone(),
        selected: panels.selected,
        form: panels.form,
        inspect: panels.inspect,
        status: panels.status.clone(),
        failed: panels.failed,
        settings: *settings,
    };
    if last.as_ref() == Some(&sheet) {
        return;
    }
    node.display = Display::Flex;
    cmd.entity(entity).despawn_children().with_children(|root| {
        root.spawn(Node {
            width: px(864. * scale),
            height: px(500. * scale),
            ..default()
        })
        .with_children(|children| {
            let mut ui = paper::Canvas {
                children,
                scale,
                ink: &ink,
                art: &art,
                icons: &icons,
                skills: &skills,
            };
            ui.base();
            match page {
                Page::Character => sheets::character(&mut ui, &sheet.profile),
                Page::Training => {
                    sheets::training(&mut ui, p, sheet.selected, &sheet.status, sheet.failed)
                }
                Page::Skills => manual::render(&mut ui, c, p, &settings, sheet.form),
                Page::Tasks => sheets::tasks(&mut ui, &sheet.profile, sheet.inspect),
                Page::Talk => {
                    if let Some(d) = &sheet.dialogue {
                        dialogue::render(&mut ui, d, &sheet.profile, &sheet.status, sheet.failed);
                    }
                }
                Page::Bag => unreachable!(),
            }
        });
    });
    *last = Some(sheet);
}
