//! Local overlays consume their own keys before the fixed simulation samples input.
mod dialogue;
mod manual;
mod model;
pub(crate) mod model_preview;
mod spin;
pub(crate) use model::PreviewPart;
pub(crate) mod paper;
mod runes;
mod sheets;
mod trials;
#[derive(Component)]
pub(crate) struct ChallengeButton;
#[cfg(test)]
mod tests;

use crate::{
    character::{Character, LocalPlayer},
    inventory::{Bag, Product},
    movement::Hero,
    progression::Progress,
    quests::{Npc, Quests},
    save::{Profile, Session},
    services::{Customer, Dialogue, Effect, Order, snapshot},
    settings::Menu,
    town::Visit,
};
use bevy::{ecs::system::SystemParam, prelude::*};

use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Character,
    Skills,
    Bag,
    Training,
    Tasks,
    Trials,
    Talk,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum NoticePriority {
    Online = 0,
    #[default]
    Normal = 1,
    Milestone = 2,
    Alert = 3,
}

#[derive(Debug, Clone)]
struct QueuedNotice {
    message: String,
    headline: Option<&'static str>,
    duration: f32,
    priority: NoticePriority,
    over_map: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum TaskTab {
    #[default]
    All,
    Main,
    Side,
}

impl TaskTab {
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Main, Self::Side];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Main => "主线",
            Self::Side => "支线",
        }
    }

    pub(crate) fn matches(self, q: crate::quests::Quest) -> bool {
        match self {
            Self::All => true,
            Self::Main => q.kind().is_main(),
            Self::Side => !q.kind().is_main(),
        }
    }
}

#[derive(Resource, Default)]
pub struct Panels {
    pub mark: Option<crate::scene::Region>,
    page: Option<Page>,
    closing: bool,
    selected: usize,
    form: manual::Selection,
    inspect: Option<usize>,
    task_city: Option<crate::scene::City>,
    task_tab: TaskTab,
    task_scroll: usize,
    confirm_propose: Option<crate::endgame::Trial>,
    interact_buffer: u8,
    clicked: Option<paper::Action>,
    failed: bool,
    status: String,
    dialogue: Option<Dialogue>,
    message: String,
    headline: Option<&'static str>,
    remaining: f32,
    priority: NoticePriority,
    over_map: bool,
    queue: VecDeque<QueuedNotice>,
    pending_online: Option<String>,
}
impl Panels {
    fn show_skills(&mut self, p: &Progress) {
        self.page = Some(Page::Skills);
        self.form = manual::Selection::current(p);
        self.dialogue = None;
        self.confirm_propose = None;
    }
    fn close(&mut self) {
        self.page = None;
        self.closing = true;
        self.dialogue = None;
        self.inspect = None;
        self.task_city = None;
        self.task_scroll = 0;
        self.confirm_propose = None;
        self.interact_buffer = 0;
    }
    pub fn bag_open(&self) -> bool {
        self.page == Some(Page::Bag)
    }
    pub fn blocks(&self) -> bool {
        self.page.is_some() || self.closing
    }
    fn load_notice(&mut self, entry: QueuedNotice) {
        self.message = entry.message;
        self.headline = entry.headline;
        self.remaining = entry.duration;
        self.priority = entry.priority;
        self.over_map = entry.over_map;
    }
    fn push_notice(&mut self, entry: QueuedNotice) {
        if self.remaining > 0. && self.message == entry.message && self.headline == entry.headline {
            self.remaining = self.remaining.max(entry.duration);
            self.priority = self.priority.max(entry.priority);
            self.over_map |= entry.over_map;
            return;
        }
        if let Some(existing) = self
            .queue
            .iter_mut()
            .find(|q| q.message == entry.message && q.headline == entry.headline)
        {
            existing.duration = existing.duration.max(entry.duration);
            existing.priority = existing.priority.max(entry.priority);
            existing.over_map |= entry.over_map;
            return;
        }
        if self.remaining <= 0. {
            self.load_notice(entry);
            return;
        }
        if entry.priority > self.priority || (entry.over_map && !self.over_map) {
            let prev = QueuedNotice {
                message: std::mem::take(&mut self.message),
                headline: self.headline.take(),
                duration: self.remaining,
                priority: self.priority,
                over_map: self.over_map,
            };
            self.load_notice(entry);
            self.queue.push_front(prev);
            while self.queue.len() > 4 {
                self.queue.pop_back();
            }
            return;
        }
        let pos = self
            .queue
            .iter()
            .position(|q| q.priority < entry.priority)
            .unwrap_or(self.queue.len());
        self.queue.insert(pos, entry);
        while self.queue.len() > 4 {
            self.queue.pop_back();
        }
    }
    pub fn notify(&mut self, message: String) {
        self.push_notice(QueuedNotice {
            message,
            headline: None,
            duration: 5.,
            priority: NoticePriority::Normal,
            over_map: false,
        });
    }
    pub fn notify_alert(&mut self, message: String) {
        self.push_notice(QueuedNotice {
            message,
            headline: None,
            duration: 5.,
            priority: NoticePriority::Alert,
            over_map: false,
        });
    }
    pub fn notify_map(&mut self, message: String) {
        self.push_notice(QueuedNotice {
            message,
            headline: None,
            duration: 4.,
            priority: NoticePriority::Alert,
            over_map: true,
        });
    }
    fn notify_milestone(&mut self, title: &'static str, message: String) {
        self.push_notice(QueuedNotice {
            message,
            headline: Some(title),
            duration: 5.,
            priority: NoticePriority::Milestone,
            over_map: false,
        });
    }
    pub(crate) fn queue_online(&mut self, message: String) {
        // 战斗与操作回执优先。只暂存最近一批，逐条记录可在「信息」频道回看。
        self.pending_online = Some(message);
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
        .add_message::<bevy::input::mouse::MouseWheel>()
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
        .add_systems(Update, (notices, toast, hurt_alert, draw).chain());
}
fn pointer(
    mut panels: ResMut<Panels>,
    mouse: Res<ButtonInput<MouseButton>>,
    challenge: Query<&bevy::ui::RelativeCursorPosition, With<ChallengeButton>>,
    mut regions: Query<(
        &paper::Action,
        &bevy::ui::RelativeCursorPosition,
        &mut BorderColor,
    )>,
) {
    if panels.clicked.is_some() {
        panels.clicked = None;
    }
    if panels.page.is_none()
        && mouse.just_pressed(MouseButton::Left)
        && challenge.iter().any(|p| p.cursor_over)
    {
        panels.clicked = Some(paper::Action::Key(KeyCode::KeyV));
    }
    for (&action, position, mut edge) in &mut regions {
        edge.set_if_neq(BorderColor::all(
            if position.cursor_over && mouse.pressed(MouseButton::Left) {
                paper::JADE
            } else if position.cursor_over {
                paper::GOLD
            } else {
                Color::NONE
            },
        ));
        if position.cursor_over && mouse.just_pressed(MouseButton::Left) {
            panels.clicked = Some(action);
        }
    }
}

type Components<'a> = (
    &'a mut Character,
    &'a mut Hero,
    &'a mut Visit,
    &'a mut Progress,
    &'a mut Bag,
    &'a mut Quests,
);
#[allow(clippy::too_many_arguments)]
pub fn input(
    mut net: Option<ResMut<crate::multiplayer::Network>>,
    mut panels: ResMut<Panels>,
    menu: Res<Menu>,
    (keys, controls): (
        Res<ButtonInput<KeyCode>>,
        Option<Res<crate::input::Controls>>,
    ),
    mut wheel: Option<MessageReader<bevy::input::mouse::MouseWheel>>,
    (settings, mut satchel): (
        Res<crate::settings::Settings>,
        Option<ResMut<crate::satchel::Selection>>,
    ),
    mut session: Option<ResMut<Session>>,
    mut arenas: ResMut<crate::scene::Arenas>,
    local: Single<Components, With<LocalPlayer>>,
) {
    let (mut c, mut h, mut v, mut p, mut b, mut q) = local.into_inner();
    if panels.closing {
        panels.closing = false;
    }
    if menu.blocks_game() || v.map {
        if let Some(wheel) = wheel.as_mut() {
            wheel.clear();
        }
        return;
    }
    let active = panels.page;
    let wheel_delta: f32 = wheel.as_mut().map_or(0., |w| w.read().map(|ev| ev.y).sum());
    use KeyCode::*;
    use paper::Action;
    // Local synthetic edges never enter the gameplay or menu key stream.
    let clicked = panels.clicked.is_some();
    let mut dismissed = false;
    let mut pointer_keys = ButtonInput::default();
    let keys = if let Some(action) = panels.clicked.take() {
        match action {
            Action::Navigate(page) => {
                if matches!(
                    active,
                    Some(Page::Character | Page::Skills | Page::Tasks | Page::Training | Page::Bag)
                ) && matches!(
                    page,
                    Page::Character | Page::Skills | Page::Tasks | Page::Training | Page::Bag
                ) && (page != Page::Training || h.combat.life > 0)
                {
                    if active == Some(Page::Bag)
                        && page != Page::Bag
                        && let Some(s) = satchel.as_deref_mut()
                    {
                        s.exit_filters();
                    }
                    panels.page = Some(page);
                    panels.status.clear();
                    panels.failed = false;
                    panels.inspect = None;
                    panels.task_city = None;
                    panels.task_scroll = 0;
                    panels.confirm_propose = None;
                    if page == Page::Skills {
                        panels.show_skills(&p);
                    }
                } else if page == Page::Training && h.combat.life == 0 {
                    panels.notify("败北倒地时无法分配气功，请先回城休整".into());
                }
                return;
            }
            Action::Dismiss => {
                dismissed = true;
                pointer_keys.press(Escape);
            }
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
                panels.confirm_propose = None;
                panels.status.clear();
                return;
            }
            Action::TaskChapter(city) => {
                panels.task_city = Some(city);
                panels.inspect = None;
                panels.task_scroll = 0;
                panels.status.clear();
                return;
            }
            Action::TaskTab(tab) => {
                panels.task_tab = tab;
                panels.task_scroll = 0;
                if let Some(i) = panels.inspect {
                    let chapters = q.unlocked_chapters(v.home(), p.level);
                    let view_city = panels
                        .task_city
                        .filter(|c| chapters.contains(c))
                        .unwrap_or(v.home());
                    let all = crate::quests::Quest::at(view_city);
                    if all.get(i).is_none_or(|&quest| !tab.matches(quest)) {
                        panels.inspect = None;
                    }
                }
                return;
            }
            Action::Quick => {
                pointer_keys.press(ShiftLeft);
                pointer_keys.press(settings.extra[0]);
            }
            Action::Supply(i, key) => {
                if let Some(dialogue) = &mut panels.dialogue {
                    dialogue.select(i);
                }
                if let Some(k) = key {
                    pointer_keys.press(k);
                } else {
                    panels.status.clear();
                    panels.failed = false;
                    return;
                }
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
    let shortcut = controls.as_ref().and_then(|c| c.shortcut);
    let pressed = |idx: usize| {
        keys.just_pressed(settings.extra[idx]) || shortcut == Some(settings.extra[idx])
    };
    let trial_key = keys.just_pressed(KeyV) && (clicked || !settings.bindings().any(|k| k == KeyV));
    if active.is_none() {
        let mut try_talk = false;
        if trial_key && v.in_town() && p.level == 200 && (session.is_some() || net.is_some()) {
            panels.page = Some(Page::Trials);
            panels.inspect = Some(v.home() as usize);
            panels.confirm_propose = None;
            panels.interact_buffer = 0;
        } else if pressed(10) {
            panels.show_skills(&p);
            panels.interact_buffer = 0;
        } else if pressed(6) {
            panels.page = Some(Page::Character);
            panels.interact_buffer = 0;
        } else if pressed(5) {
            panels.page = Some(Page::Bag);
            panels.interact_buffer = 0;
        } else if pressed(7) {
            panels.interact_buffer = 0;
            if h.combat.life > 0 {
                panels.page = Some(Page::Training);
            } else {
                panels.notify("败北倒地时无法分配气功，请先回城休整".into());
            }
        } else if pressed(8) {
            panels.page = Some(Page::Tasks);
            panels.task_city = None;
            panels.task_scroll = 0;
            panels.interact_buffer = 0;
        } else if pressed(2) {
            try_talk = true;
            if crate::residents::nearby_in_reach(&h, &v) {
                panels.interact_buffer = 7;
            }
        } else if panels.interact_buffer > 0 {
            panels.interact_buffer -= 1;
            try_talk = true;
        }
        if try_talk && let Some(npc) = crate::residents::nearby(&h, &v) {
            let mut d = if npc == Npc::Boatman && !v.in_town() {
                Dialogue::return_ferry()
            } else {
                Dialogue::new(npc)
            };
            d.sync_keys(&settings);
            panels.dialogue = Some(d);
            panels.page = Some(Page::Talk);
            panels.interact_buffer = 0;
            h.recall.ticks = 0;
        }
        if panels.page.is_some() {
            panels.status.clear();
            panels.failed = false;
            v.reading = false;
        }
        return;
    }
    if active == Some(Page::Bag)
        && keys.just_pressed(Escape)
        && !dismissed
        && satchel.as_deref_mut().is_some_and(|s| s.exit_filters())
    {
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
        if active == Some(Page::Bag)
            && let Some(s) = satchel.as_deref_mut()
        {
            s.exit_filters();
        }
        panels.close();
        return;
    }
    let enter = keys.any_just_pressed([Enter, NumpadEnter]);
    if active == Some(Page::Trials) {
        if trial_key {
            panels.close();
            return;
        }
        let i = panels.inspect.unwrap_or(0);
        let t = crate::endgame::Trial::ALL[i];
        if keys.just_pressed(ArrowUp) || keys.just_pressed(ArrowDown) {
            panels.inspect = Some((i + if keys.just_pressed(ArrowUp) { 5 } else { 1 }) % 6);
            panels.confirm_propose = None;
            panels.status.clear();
            return;
        }
        let trial_action = |k: KeyCode| {
            keys.just_pressed(k)
                && (clicked
                    || ![5, 6, 7, 8, 10]
                        .into_iter()
                        .any(|idx| settings.extra[idx] == k))
        };
        let title_cycle = trial_action(Digit1);
        let ornament_cycle = trial_action(Digit2);
        let claim = trial_action(Digit3);
        let secondary = trial_action(Digit4);
        let start = enter || (t == crate::endgame::Trial::Tower && secondary);
        if let Some(net) = net.as_deref_mut() {
            use crate::multiplayer::{Challenge, Operation};
            if secondary
                && !matches!(
                    t,
                    crate::endgame::Trial::Tower | crate::endgame::Trial::Wind
                )
            {
                if panels.confirm_propose == Some(t) {
                    net.operations
                        .push(Operation::Social(crate::multiplayer::Social::Propose(t)));
                    panels.close();
                } else {
                    panels.confirm_propose = Some(t);
                    panels.status = format!("再次按 4 或点击确认，向全队发起「{}」挑战", t.name());
                }
                return;
            }
            let action = if start {
                panels.close();
                Challenge::Enter(t, enter)
            } else if claim {
                panels.confirm_propose = None;
                Challenge::Claim
            } else if title_cycle || ornament_cycle {
                panels.confirm_propose = None;
                Challenge::Cycle(ornament_cycle)
            } else {
                return;
            };
            net.operations.push(Operation::Challenge(action));
            return;
        }
        let Some(s) = session.as_deref_mut() else {
            panels.close();
            return;
        };
        if start {
            let floor = if t == crate::endgame::Trial::Tower && enter {
                s.ledger().resume()
            } else {
                1
            };
            match crate::endgame::enter(&mut v, &mut h, &p, &mut arenas, t, floor) {
                Ok(()) => panels.close(),
                Err(err) => panels.status = err,
            }
        } else if title_cycle || ornament_cycle || claim {
            let mut data = snapshot(&c, &h, &v, &p, &b, &q, Some(s));
            let msg = if claim {
                let got = data.endgame.claim(&mut data.bag);
                if got == 0 {
                    panels.status = "暂无待领材料，或行囊已满".into();
                    return;
                }
                format!("已领取淬锋砂 × {got}")
            } else {
                data.endgame.cycle(ornament_cycle);
                if &data.endgame == s.ledger() {
                    panels.status = "尚未解锁，完成挑战后可穿戴".into();
                    return;
                }
                "穿戴已保存".into()
            };
            match s.write(data) {
                Ok(()) => {
                    *b = s.snapshot().bag;
                    panels.status = msg;
                }
                Err(err) => panels.status = err,
            }
        }
        return;
    }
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
        let chapters = q.unlocked_chapters(v.home(), p.level);
        let view_city = panels
            .task_city
            .filter(|c| chapters.contains(c))
            .unwrap_or(v.home());
        let all = crate::quests::Quest::at(view_city);
        if keys.just_pressed(Tab)
            || (chapters.len() <= 1
                && (keys.just_pressed(ArrowLeft) || keys.just_pressed(ArrowRight)))
        {
            let cur = TaskTab::ALL
                .iter()
                .position(|&t| t == panels.task_tab)
                .unwrap_or(0);
            let step = if keys.just_pressed(ArrowLeft) {
                TaskTab::ALL.len() - 1
            } else {
                1
            };
            let tab = TaskTab::ALL[(cur + step) % TaskTab::ALL.len()];
            panels.task_tab = tab;
            panels.task_scroll = 0;
            if let Some(i) = panels.inspect
                && all.get(i).is_none_or(|&quest| !tab.matches(quest))
            {
                panels.inspect = None;
            }
            return;
        }
        if chapters.len() > 1 && (keys.just_pressed(ArrowLeft) || keys.just_pressed(ArrowRight)) {
            let cur = chapters.iter().position(|&c| c == view_city).unwrap_or(0);
            let next = if keys.just_pressed(ArrowRight) {
                (cur + 1) % chapters.len()
            } else {
                (cur + chapters.len() - 1) % chapters.len()
            };
            panels.task_city = Some(chapters[next]);
            panels.inspect = None;
            panels.task_scroll = 0;
            return;
        }
        let filtered = sheets::filtered_tasks(view_city, panels.task_tab, &q, p.level);
        if filtered.is_empty() {
            return;
        }
        let max_scroll = filtered.len().saturating_sub(sheets::TASK_VISIBLE);
        if wheel_delta > 0. {
            panels.task_scroll = panels.task_scroll.saturating_sub(1);
        } else if wheel_delta < 0. {
            panels.task_scroll = (panels.task_scroll + 1).min(max_scroll);
        } else {
            panels.task_scroll = panels.task_scroll.min(max_scroll);
        }
        if keys.just_pressed(ArrowUp) || keys.just_pressed(ArrowDown) {
            let focus = panels
                .inspect
                .and_then(|i| filtered.iter().position(|&(idx, _)| idx == i))
                .or_else(|| {
                    q.current_at(view_city)
                        .and_then(|t| filtered.iter().position(|&(_, quest)| quest == t))
                })
                .unwrap_or(0);
            let step = if keys.just_pressed(ArrowDown) {
                1
            } else {
                filtered.len() - 1
            };
            let next_pos = (focus + step) % filtered.len();
            panels.inspect = Some(filtered[next_pos].0);
            if next_pos < panels.task_scroll {
                panels.task_scroll = next_pos;
            } else if next_pos >= panels.task_scroll + sheets::TASK_VISIBLE {
                panels.task_scroll = next_pos + 1 - sheets::TASK_VISIBLE;
            }
        } else if enter {
            if let Some(i) = panels.inspect
                && let Some(&quest) = all.get(i)
                && panels.task_tab.matches(quest)
            {
                q.follow(quest);
            } else {
                q.cycle_at(view_city);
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
    let mut customer = Customer {
        character: &mut c,
        hero: &mut h,
        visit: &mut v,
        progress: &mut p,
        bag: &mut b,
        quests: &mut q,
    };
    let mut execute = |customer: &mut Customer, order: Order, session: Option<&mut Session>| {
        if let Some(net) = net.as_deref_mut() {
            net.operations
                .push(crate::multiplayer::Operation::Order(order));
            return Ok(Effect::None);
        }
        let ticket = customer.prepare(session.as_deref(), order);
        customer.execute(session, &mut arenas, &ticket)
    };
    let result = if active == Some(Page::Training) {
        execute(
            &mut customer,
            Order::Train(panels.selected),
            session.as_deref_mut(),
        )
    } else if let Some(d) = &mut panels.dialogue {
        let profile = customer.snapshot(session.as_deref());
        d.dispatch(keys, &profile, |order| {
            execute(&mut customer, order, session.as_deref_mut())
        })
    } else {
        return;
    };
    apply_effect(&mut panels, &c, &mut v, &p, result);
}

pub(crate) fn apply_effect(
    panels: &mut Panels,
    c: &Character,
    v: &mut Visit,
    p: &Progress,
    result: Result<Effect, String>,
) {
    panels.failed = false;
    match result {
        Err(e) => {
            panels.failed = true;
            panels.status = e;
        }
        Ok(Effect::None) => {}
        Ok(Effect::Close) => panels.close(),
        Ok(Effect::Mark(r)) => {
            panels.mark = Some(r);
            panels.close();
            v.map = true;
        }
        Ok(Effect::Skills) => panels.show_skills(p),
        Ok(Effect::Save(msg)) => panels.status = msg,
        Ok(Effect::CoachRide) => {
            panels.close();
            panels.mark = None;
            panels.notify(format!(
                "驿车抵达{}    归燕诀仍指向{}",
                v.home().name(),
                c.inn.destination().unwrap().0
            ));
        }
        Ok(Effect::Ferry | Effect::SouthGate) => {
            panels.close();
            panels.notify(
                if v.in_town() {
                    "抵达青墨镇"
                } else {
                    "抵达白芦渡"
                }
                .into(),
            );
        }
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
    let milestone = journal.milestone.take();
    let rare = journal.rare.take();
    if milestone.is_none() && rare.is_none() {
        return;
    }
    let title = match &milestone {
        Some(message) if message.contains('\n') => "武功进阶",
        Some(_) => "修为精进",
        None => "珍品入囊",
    };
    let mut message = milestone.unwrap_or_default();
    if let Some(rare) = rare {
        if !message.is_empty() {
            message.push('\n');
        }
        message += &format!("拾获珍品   ·   {}", rare.name());
    }
    panels.notify_milestone(title, message);
}

const SEALS: [Product; 2] = [Product::FishSeal, Product::PineSeal];

#[derive(Component)]
struct Notice;
#[derive(Component)]
struct NoticeHeading;
#[derive(Component)]
struct NoticeBody;
#[derive(Component)]
struct HurtAlert;
#[derive(Component)]
struct HurtAlertBanner;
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
        HurtAlert,
        GlobalZIndex(36),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            border: UiRect::all(px(4.)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::FlexStart,
            padding: UiRect::top(px(14.)),
            ..default()
        },
        BorderColor::all(paper::RED),
        Pickable::IGNORE,
    ))
    .with_children(|root| {
        root.spawn((
            HurtAlertBanner,
            Node {
                padding: UiRect::axes(px(16), px(6)),
                border: UiRect::all(px(1.)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(48, 12, 14, 236)),
            BorderColor::all(paper::RED),
            Text::default(),
            TextFont::from_font_size(15.).with_font(font.clone()),
            TextColor(paper::PAPER),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
        ));
    });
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
        Pickable::IGNORE,
    ))
    .with_children(|root| {
        root.spawn((
            NoticeHeading,
            Node {
                padding: UiRect::axes(px(12), px(8)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(paper::GOLD),
            Text::default(),
            TextFont::from_font_size(16.).with_font(font.clone()),
            TextColor(paper::INK),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
        ));
        root.spawn((
            NoticeBody,
            Node {
                max_width: percent(76),
                padding: UiRect::axes(px(18), px(9)),
                border: UiRect::horizontal(px(2.)),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(8, 34, 41, 240)),
            BorderColor::all(paper::GOLD),
            Text::default(),
            TextFont::from_font_size(16.).with_font(font),
            TextColor(paper::PAPER),
            TextLayout::default().with_justify(Justify::Center),
            Pickable::IGNORE,
        ));
    });
}

type NoticePart<T> = (With<T>, Without<NoticeHeading>);

fn toast(
    mut panels: ResMut<Panels>,
    time: Res<Time>,
    menu: Res<Menu>,
    local: Single<(&Visit, &Hero), With<LocalPlayer>>,
    root: Single<(&mut Node, &mut GlobalZIndex), NoticePart<Notice>>,
    heading: Single<(&mut Node, &mut Text), With<NoticeHeading>>,
    body: Single<(&mut Text, &mut TextColor, &mut BorderColor), NoticePart<NoticeBody>>,
) {
    let (local, hero) = local.into_inner();
    if panels.remaining == 0. {
        if let Some(pos) = panels.queue.iter().position(|q| !local.map || q.over_map) {
            let next = panels.queue.remove(pos).unwrap();
            panels.load_notice(next);
        } else if !local.map
            && let Some(message) = panels.pending_online.take()
        {
            panels.load_notice(QueuedNotice {
                message,
                headline: None,
                duration: 3.,
                priority: NoticePriority::Online,
                over_map: false,
            });
        }
    }
    // Reading a panel or the map should not consume a level-up notification.
    let hidden = panels.page.is_some() || menu.blocks_game() || (local.map && !panels.over_map);
    if !hidden && panels.remaining > 0. {
        panels.remaining = (panels.remaining - time.delta_secs()).max(0.);
        if panels.remaining == 0. {
            if let Some(pos) = panels.queue.iter().position(|q| !local.map || q.over_map) {
                let next = panels.queue.remove(pos).unwrap();
                panels.load_notice(next);
            } else if !local.map
                && let Some(message) = panels.pending_online.take()
            {
                panels.load_notice(QueuedNotice {
                    message,
                    headline: None,
                    duration: 3.,
                    priority: NoticePriority::Online,
                    over_map: false,
                });
            }
        }
    }
    let show = !hidden && panels.remaining > 0.;
    let (mut root, mut z) = root.into_inner();
    let display = if show { Display::Flex } else { Display::None };
    if root.display != display {
        root.display = display;
    }
    if !show {
        return;
    }
    let target_z = if panels.over_map && local.map { 35 } else { 29 };
    if z.0 != target_z {
        z.0 = target_z;
    }
    // Reserve the same space for both boss bars. A den discovery notice
    // can remain on screen as the leader engages and the bar fades in.
    let near_boss = if let crate::scene::Scene::Field(r) = local.scene {
        let p = local.position(hero);
        let close = |center: Vec2| center.distance_squared(p) < 26. * 26.;
        close(crate::wild::sites::leader(r)) || r.boss_home().is_some_and(close)
    } else {
        false
    };
    let top = percent(if near_boss && !local.map { 22. } else { 14. });
    if root.top != top {
        root.top = top;
    }
    let (mut node, mut title) = heading.into_inner();
    let (mut text, mut color, mut border) = body.into_inner();
    let display = if panels.headline.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    if let Some(s) = panels.headline
        && title.0 != s
    {
        title.0 = s.into();
    }
    color.set_if_neq(TextColor(if panels.headline.is_some() {
        paper::JADE
    } else {
        paper::PAPER
    }));
    border.set_if_neq(BorderColor::all(
        if panels.priority == NoticePriority::Alert {
            paper::RED
        } else {
            paper::GOLD
        },
    ));
    if text.0 != panels.message {
        text.0.clone_from(&panels.message);
    }
}

fn hurt_alert(
    net: Option<Res<crate::multiplayer::Network>>,
    (panels, menu): (Res<Panels>, Res<Menu>),
    time: Res<Time>,
    local: Single<(&Visit, &Hero), With<LocalPlayer>>,
    frame: Single<(&mut Node, &mut BorderColor), With<HurtAlert>>,
    mut banner: Single<&mut Text, With<HurtAlertBanner>>,
    mut state: Local<(Option<crate::scene::Scene>, i32, f32)>,
) {
    let (visit, hero) = local.into_inner();
    let life = hero.combat.life;
    let covered = panels.page.is_some() || visit.map || menu.blocks_game();
    if net.is_some()
        && !visit.in_town()
        && state.0 == Some(visit.scene)
        && life < state.1
        && covered
    {
        state.2 = 2.2;
    }
    state.0 = Some(visit.scene);
    state.1 = life;
    if !covered || visit.in_town() || net.is_none() {
        state.2 = 0.;
    } else if state.2 > 0. {
        state.2 = (state.2 - time.delta_secs()).max(0.);
    }
    let show = state.2 > 0.;
    let (mut node, mut border) = frame.into_inner();
    let display = if show { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    if show {
        let pulse = 0.55 + 0.45 * (state.2 * 9.0).sin().abs();
        border.set_if_neq(BorderColor::all(paper::RED.with_alpha(pulse)));
        let label = "正在受袭 · 按 Esc 返回迎敌";
        if banner.0 != label {
            banner.0 = label.into();
        }
    } else if !banner.0.is_empty() {
        banner.0.clear();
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
    task_city: Option<crate::scene::City>,
    confirm_propose: Option<crate::endgame::Trial>,
    task_tab: TaskTab,
    task_scroll: usize,
    status: String,
    failed: bool,
    settings: crate::settings::Settings,
}

type SheetPlayer<'a> = (
    Ref<'a, Character>,
    Ref<'a, Progress>,
    Ref<'a, Hero>,
    Ref<'a, Bag>,
    Ref<'a, Quests>,
    Ref<'a, Visit>,
);

#[derive(SystemParam)]
pub(crate) struct SheetAssets<'w> {
    ink: Res<'w, crate::hud::Ink>,
    art: Res<'w, paper::Library>,
    icons: Res<'w, crate::satchel::icons::Icons>,
    skills: Res<'w, crate::hud::Emblems>,
}

impl SheetAssets<'_> {
    pub(crate) fn canvas<'a, 'w>(
        &'a self,
        children: &'a mut ChildSpawnerCommands<'w>,
        scale: f32,
    ) -> paper::Canvas<'a, 'w> {
        paper::Canvas {
            children,
            scale,
            ink: &self.ink,
            art: &self.art,
            icons: &self.icons,
            skills: &self.skills,
        }
    }
}

type SheetState<'w> = (
    Res<'w, Panels>,
    Res<'w, crate::settings::Settings>,
    Option<Res<'w, Session>>,
    Option<Res<'w, crate::multiplayer::Network>>,
);

fn draw(
    mut cmd: Commands,
    (panels, settings, session, net): SheetState,
    window: Single<&Window>,
    root: Single<(Entity, &mut Node), With<Overlay>>,
    local: Single<SheetPlayer, With<LocalPlayer>>,
    assets: SheetAssets,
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
    let (c, p, h, b, q, v) = local.into_inner();
    let size = window.resolution.size();
    let tabs = matches!(
        page,
        Page::Character | Page::Skills | Page::Training | Page::Tasks
    );
    let scale = crate::hud::panel_scale(size, vec2(900., if tabs { 578. } else { 545. }));
    if scale <= 0. {
        return;
    }
    if let Some(prev) = last.as_ref()
        && prev.page == page
        && prev.scale == scale
        && !panels.is_changed()
        && !settings.is_changed()
        && session.as_ref().is_none_or(|s| !s.is_changed())
        && net.as_ref().is_none_or(|n| !n.is_changed())
        && !c.is_changed()
        && !p.is_changed()
        && !b.is_changed()
        && !q.is_changed()
        && !v.is_changed()
        && (!h.is_changed() || (!v.in_town() && prev.profile.life == h.combat.life))
    {
        return;
    }
    let mut profile = snapshot(&c, &h, &v, &p, &b, &q, session.as_deref());
    if let Some(net) = &net {
        profile.endgame = net.ledger.clone();
    }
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
        task_city: panels.task_city,
        confirm_propose: panels.confirm_propose,
        task_tab: panels.task_tab,
        task_scroll: panels.task_scroll,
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
            top: px(if tabs { 20. * scale } else { 0. }),
            width: px(864. * scale),
            height: px(500. * scale),
            ..default()
        })
        .with_children(|children| {
            let mut ui = assets.canvas(children, scale);
            ui.base();
            if tabs {
                ui.navigation(page, &settings, sheet.profile.life > 0);
            }
            match page {
                Page::Character => sheets::character(&mut ui, &sheet.profile),
                Page::Training => sheets::training(
                    &mut ui,
                    &sheet.profile,
                    sheet.selected,
                    &sheet.status,
                    sheet.failed,
                ),
                Page::Skills => manual::render(&mut ui, &c, &p, &settings, sheet.form),
                Page::Trials => trials::render(
                    &mut ui,
                    &sheet.profile.endgame,
                    net.is_some(),
                    sheet.inspect.unwrap_or(0),
                    &sheet.status,
                    sheet.confirm_propose
                        == Some(crate::endgame::Trial::ALL[sheet.inspect.unwrap_or(0)]),
                ),
                Page::Tasks => sheets::tasks(
                    &mut ui,
                    &sheet.profile,
                    sheet.task_city,
                    sheet.inspect,
                    sheet.task_tab,
                    sheet.task_scroll,
                ),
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
