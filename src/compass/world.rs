//! The regional atlas keeps its existing camera. The world sheet is a
//! schematic, so opening it never constructs another playable scene.
mod landscape;
mod sheet;

use crate::{
    character::{Character, InnId, LocalPlayer},
    panels::{Panels, SheetAssets, paper},
    progression::Progress,
    quests::Quests,
    scene::{Region, Scene},
    settings::{Menu, Settings},
    town::Visit,
    waypoints::{Point, Travel},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Default, Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Page {
    target: Option<Scene>, // None denotes the regional tab.
    confirm: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Open,
    Regional,
    World,
    Close,
    Select(Scene),
    Step(isize),
    Mark(Region),
    Confirm,
    Cancel,
}

#[derive(Resource)]
struct Relief(Handle<Image>);
#[derive(Component)]
struct Overlay;

pub(super) fn install(app: &mut App) {
    app.init_resource::<Page>()
        .add_systems(Startup, setup)
        .add_systems(
            PreUpdate,
            super::navigate
                .after(crate::panels::input)
                .after(bevy::ui::UiSystems::Focus)
                .after(bevy::input::InputSystems)
                .run_if(not(resource_exists::<crate::loading::Loading>))
                .run_if(not(resource_exists::<crate::login::Login>)),
        )
        .add_systems(Update, draw);
}

fn setup(mut cmd: Commands, mut images: ResMut<Assets<Image>>) {
    cmd.insert_resource(Relief(images.add(landscape::paint())));
    cmd.spawn((
        Overlay,
        GlobalZIndex(28),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100.),
            height: percent(100.),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::NONE),
        bevy::ui::FocusPolicy::Pass,
        Pickable::IGNORE,
    ));
}

impl Page {
    fn key(self, keys: &ButtonInput<KeyCode>, map: KeyCode) -> Option<Action> {
        use KeyCode::*;
        if keys.just_pressed(Tab) || (map == Tab && keys.just_pressed(Space)) {
            return Some(if self.target.is_some() {
                Action::Regional
            } else {
                Action::World
            });
        }
        self.target?;
        if keys.any_just_pressed([ArrowUp, ArrowLeft]) {
            Some(Action::Step(-1))
        } else if keys.any_just_pressed([ArrowDown, ArrowRight]) {
            Some(Action::Step(1))
        } else if keys.any_just_pressed([Enter, NumpadEnter])
            || (map == Enter && keys.just_pressed(Space))
        {
            Some(Action::Confirm)
        } else if keys.just_pressed(Backspace) {
            Some(Action::Cancel)
        } else {
            None
        }
    }

    // Only the second confirmation of an unchanged, still available point
    // emits a request. Travel owns the final validation and the save.
    fn act(
        &mut self,
        action: Action,
        origin: Scene,
        blocked: impl Fn(Scene) -> bool,
    ) -> Option<Scene> {
        let confirming = std::mem::take(&mut self.confirm);
        match action {
            Action::World => self.target = Some(origin),
            Action::Open | Action::Regional | Action::Close | Action::Mark(_) => self.target = None,
            Action::Select(scene) => self.target = Some(scene),
            Action::Step(delta) => {
                let selected = self.target?;
                let index = Point::all().position(|p| p.scene == selected)? as isize;
                let next = (index + delta).rem_euclid(Point::all().count() as isize);
                self.target = Point::all().nth(next as usize).map(|p| p.scene);
            }
            Action::Cancel => {}
            Action::Confirm => {
                let target = self.target?;
                if !blocked(target) {
                    if confirming {
                        return Some(target);
                    }
                    self.confirm = true;
                }
            }
        }
        None
    }
}

type Hits<'a> = (
    &'a Action,
    &'a RelativeCursorPosition,
    Option<&'a mut BorderColor>,
);

#[allow(clippy::too_many_arguments)] // Independent input and UI system parameters.
pub(crate) fn navigate(
    mut page: ResMut<Page>,
    mut visit: Single<&mut Visit, With<LocalPlayer>>,
    mut travel: ResMut<Travel>,
    mut panels: ResMut<Panels>,
    (menu, settings, recording): (
        Res<Menu>,
        Res<Settings>,
        Option<Res<crate::demo::Recording>>,
    ),
    window: Single<&Window>,
    (keys, mouse): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>),
    mut hits: Query<Hits>,
) {
    if recording.is_none() && !window.focused
        || menu.blocks_game()
        || panels.blocks()
        || matches!(visit.scene, Scene::Court(_) | Scene::Trial(..)) && !travel.is_tour()
    {
        return;
    }
    if keys.any_just_pressed([settings.extra[9], KeyCode::Escape]) {
        if travel.pending() {
            travel.cancel();
        }
        return;
    }
    let mut picked = None;
    let mut mark = None;
    for (&action, pos, border) in &mut hits {
        if matches!(action, Action::Mark(_)) {
            mark = Some(action);
        }
        if let Some(mut border) = border {
            border.set_if_neq(BorderColor::all(if pos.cursor_over {
                paper::GOLD
            } else {
                Color::NONE
            }));
        }
        if pos.cursor_over
            && mouse.just_pressed(MouseButton::Left)
            && (action == Action::Open) != visit.map
        {
            picked = Some(action);
        }
    }
    let key = visit
        .map
        .then(|| page.key(&keys, settings.extra[9]))
        .flatten();
    let Some(mut action) = picked.or(key) else {
        return;
    };
    if travel.pending() && action != Action::Close {
        return;
    }
    if matches!(visit.scene, Scene::Court(_) | Scene::Trial(..))
        && matches!(action, Action::Regional | Action::World)
    {
        return;
    }
    if action == Action::Confirm
        && let Some(mark) = mark
    {
        action = mark;
    }
    match action {
        Action::Open => {
            visit.map = true;
            visit.reading = false;
        }
        Action::Close => visit.map = false,
        Action::Mark(r) => {
            panels.mark = if panels.mark == Some(r) {
                None
            } else {
                Some(r)
            };
        }
        _ => {}
    }
    if let Some(scene) = page.act(action, visit.scene, |s| travel.blocked(s).is_some()) {
        travel.request(scene);
    }
}

#[derive(PartialEq)]
struct View {
    screen: Vec2,
    at: Scene,
    page: Page,
    level: u16,
    inn: InnId,
    mark: Option<Region>,
    north_open: bool,
    key: KeyCode,
    pending: bool,
    blocked: Option<&'static str>,
    territory: Option<super::Territory>,
}

type Actor<'a> = (&'a Visit, &'a Character, &'a Progress, &'a Quests);
type Root<'a> = (Entity, &'a mut Node, &'a mut BackgroundColor);

fn draw(
    mut cmd: Commands,
    mut page: ResMut<Page>,
    (panels, menu, settings): (Res<Panels>, Res<Menu>, Res<Settings>),
    (window, player): (Single<&Window>, Single<Actor, With<LocalPlayer>>),
    overlay: Single<Root, With<Overlay>>,
    (assets, relief, travel, arenas): (
        SheetAssets,
        Res<Relief>,
        Res<Travel>,
        Res<crate::scene::Arenas>,
    ),
    mut last: Local<Option<View>>,
) {
    let (entity, mut node, mut tint) = overlay.into_inner();
    let (visit, actor, progress, quests) = *player;
    if !visit.map || menu.blocks_game() {
        if last.take().is_some() {
            node.display = Display::None;
            cmd.entity(entity).despawn_children();
        }
        if !visit.map {
            page.set_if_neq(Page::default());
        }
        return;
    }
    if travel.is_tour()
        && matches!(visit.scene, Scene::Court(_) | Scene::Trial(..))
        && page.target.is_none()
    {
        // Courts have no regional atlas or point of their own.
        page.target = Some(visit.home().scene());
    }
    let view = View {
        screen: window.resolution.size(),
        at: visit.scene,
        page: *page,
        level: progress.level,
        inn: actor.inn,
        mark: panels.mark,
        north_open: quests.north_open(),
        key: settings.extra[9],
        pending: travel.pending(),
        blocked: page.target.and_then(|s| travel.blocked(s)),
        territory: page
            .target
            .and_then(|s| super::Territory::known(s, &travel, &arenas)),
    };
    if view.screen.min_element() <= 0. || last.as_ref() == Some(&view) {
        return;
    }
    let world = page.target.is_some();
    let scale = if world {
        (view.screen.x / 900.).min(view.screen.y / 538.).min(1.7)
    } else {
        crate::hud::scale(view.screen)
    };
    let size = if world {
        vec2(864., 500.) * scale
    } else {
        view.screen
    };
    node.display = Display::Flex;
    tint.0 = if world {
        Color::srgb_u8(3, 17, 24)
    } else {
        Color::NONE
    };
    cmd.entity(entity).despawn_children().with_children(|ui| {
        ui.spawn((
            Node {
                width: px(size.x),
                height: px(size.y),
                ..default()
            },
            Pickable::IGNORE,
            bevy::ui::FocusPolicy::Pass,
        ))
        .with_children(|children| {
            let mut canvas = assets.canvas(children, scale);
            view.show(&mut canvas, &travel, &relief);
        });
    });
    *last = Some(view);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_requires_two_confirmations_and_rechecks_the_destination() {
        use Action::*;
        let mut page = Page::default();
        let mut act = |action, blocked| page.act(action, Scene::Town, |_| blocked);
        assert_eq!(act(World, false), None);
        assert_eq!(act(Select(Scene::Chixia), false), None);
        assert_eq!(act(Confirm, false), None);
        assert_eq!(act(Confirm, true), None);
        assert_eq!(act(Confirm, false), None);
        assert_eq!(act(Step(1), false), None);
        assert_eq!(act(Confirm, false), None);
        assert_eq!(act(Cancel, false), None);
        assert_eq!(act(Confirm, false), None);
        assert_eq!(act(Confirm, false), Some(Scene::Field(Region::Canyon)));
        assert_eq!(act(Confirm, false), None);
        assert_eq!(act(Regional, false), None);
        assert_eq!(page, Page::default());
    }

    #[test]
    fn every_real_destination_is_keyboard_accessible_in_both_directions() {
        let mut page = Page::default();
        page.act(Action::World, Scene::Town, |_| false);
        for target in Point::all() {
            assert_eq!(page.target, Some(target.scene));
            page.act(Action::Step(1), Scene::Town, |_| false);
        }
        assert_eq!(page.target, Some(Scene::Town));
        page.act(Action::Step(-1), Scene::Town, |_| false);
        assert_eq!(page.target, Point::all().last().map(|p| p.scene));
    }
}
