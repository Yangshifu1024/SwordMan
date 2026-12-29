//! Run the real panel schedules without a renderer or a save directory.
//! Only window focus hit testing is simulated, on the controls created by draw.
use super::*;
use crate::{
    character::{CharacterId, WeaponId},
    hud::{Emblems, Ink},
    inventory::Item,
    quests::Quest,
    satchel::icons::Icons,
    settings::Settings,
};
use KeyCode::*;
use bevy::ui::RelativeCursorPosition;
use paper::Action;

struct Ui {
    app: App,
    actor: Entity,
}

impl Ui {
    fn new() -> Self {
        let mut app = App::new();
        let items = Item::MEDICINES
            .into_iter()
            .chain([Item::Gold, Item::Quest, Item::Sand]);
        app.init_resource::<Menu>()
            .init_resource::<Settings>()
            .init_resource::<crate::scene::Arenas>()
            .init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(Ink {
                body: default(),
                serif: default(),
                dawn: default(),
                size: vec2(1600., 960.),
            })
            .insert_resource(Emblems(default()))
            .insert_resource(Icons(
                items
                    .map(|i| (Some(i), default()))
                    .chain([(None, default())])
                    .collect(),
            ))
            .add_systems(Startup, |mut cmd: Commands| setup(&mut cmd, default()));
        install(&mut app);
        app.world_mut().spawn(Window::default());
        let actor = app
            .world_mut()
            .spawn((
                LocalPlayer,
                Character::swordsman(CharacterId(1), "听澜", WeaponId(1)),
                Visit::start(),
                Hero::in_town(Npc::Herbalist.position() + Vec2::Y * 1.3),
            ))
            .id();
        Self { app, actor }
    }

    fn panels(&self) -> &Panels {
        self.app.world().resource()
    }

    fn get<T: Component>(&self) -> &T {
        self.app.world().get(self.actor).unwrap()
    }

    fn bag(&mut self) -> Mut<'_, Bag> {
        self.app.world_mut().get_mut(self.actor).unwrap()
    }

    fn frame(&mut self) {
        self.app.update();
        let w = self.app.world_mut();
        if w.resource::<ButtonInput<MouseButton>>()
            .just_pressed(MouseButton::Left)
        {
            assert!(
                w.resource::<ButtonInput<KeyCode>>()
                    .get_pressed()
                    .next()
                    .is_none()
            );
        }
        w.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        w.resource_mut::<ButtonInput<MouseButton>>().reset_all();
    }

    fn key(&mut self, key: KeyCode) {
        self.app
            .world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        self.frame();
    }

    fn hover(&mut self, target: Action) -> Option<Entity> {
        let w = self.app.world_mut();
        let mut hit = None;
        for (id, &action, mut pos) in w
            .query::<(Entity, &Action, &mut RelativeCursorPosition)>()
            .iter_mut(w)
        {
            pos.cursor_over = action == target;
            if pos.cursor_over {
                assert!(hit.replace(id).is_none(), "duplicate {target:?} control");
            }
        }
        hit
    }

    fn click(&mut self, target: Action) {
        assert!(self.hover(target).is_some(), "missing {target:?} control");
        self.app
            .world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        self.frame();
    }

    fn check_seals(&mut self, expected: &[Product]) {
        let w = self.app.world_mut();
        for seal in SEALS {
            let handle = w.resource::<paper::Library>().seals[&seal].clone();
            let images = w
                .query::<&ImageNode>()
                .iter(w)
                .filter(|n| n.image == handle)
                .count();
            let captions = w
                .query::<&Text>()
                .iter(w)
                .filter(|t| t.0 == seal.name())
                .count();
            let count = usize::from(expected.contains(&seal));
            assert_eq!((images, captions), (count, count), "{seal:?}");
        }
    }
}

#[test]
fn character_imprints_follow_local_unlocks_and_hide_on_other_pages() {
    use Product::{FishSeal, PineSeal, Tassel};
    let mut ui = Ui::new();
    for [first, second] in [[FishSeal, PineSeal], [PineSeal, FishSeal]] {
        *ui.bag() = Bag {
            gold: 900,
            ..default()
        };
        ui.bag().buy(Tassel, 1, false).unwrap();
        ui.key(KeyC);
        assert!(ui.panels().page == Some(Page::Character));
        ui.check_seals(&[]);
        ui.bag().buy(first, 1, true).unwrap();
        ui.frame();
        ui.check_seals(&[first]);
        ui.bag().buy(second, 1, true).unwrap();
        ui.frame();
        assert_eq!(ui.bag().gold, 0);
        ui.check_seals(&SEALS);

        ui.click(Action::Key(Enter));
        assert!(ui.panels().page == Some(Page::Skills));
        ui.check_seals(&[]);
        ui.key(Enter);
        ui.check_seals(&SEALS);
        ui.click(Action::Key(Escape));
        assert!(ui.panels().page.is_none() && ui.panels().blocks());
        ui.frame();
        assert!(!ui.panels().blocks());
        ui.key(KeyT);
        assert!(ui.panels().page == Some(Page::Tasks));
        ui.check_seals(&[]);
        ui.key(KeyT);
    }
}

#[test]
fn selecting_a_technique_only_spends_a_point_on_confirmation() {
    let mut ui = Ui::new();
    ui.app
        .world_mut()
        .get_mut::<Progress>(ui.actor)
        .unwrap()
        .level = 3;
    ui.key(KeyG);
    let button = ui.hover(Action::Train(6)).unwrap();
    ui.frame();
    assert_eq!(
        ui.app.world().get::<BorderColor>(button).unwrap(),
        &BorderColor::all(paper::GOLD)
    );
    assert_eq!(ui.panels().selected, 0);
    ui.click(Action::Train(6));
    assert_eq!(ui.panels().selected, 6);
    assert_eq!(ui.get::<Progress>().points(), 2);
    ui.click(Action::Key(Enter));
    ui.frame();
    let p = ui.get::<Progress>();
    assert_eq!((p.qigong[6], p.points()), (1, 1));
    ui.key(ArrowDown);
    ui.key(ArrowLeft);
    assert_eq!(ui.panels().selected, 9);
    assert_eq!(ui.get::<Progress>().points(), 1);
    ui.key(Enter);
    let p = ui.get::<Progress>();
    assert_eq!((p.qigong[6], p.qigong[9], p.points()), (1, 1, 0));
    assert!(ui.hover(Action::Key(Enter)).is_none());
    ui.key(Enter);
    assert!(ui.panels().failed);
    assert_eq!(ui.get::<Progress>().spent(), 2);
}

#[test]
fn quest_inspection_and_tracking_are_distinct_and_close_resets_inspection() {
    let mut ui = Ui::new();
    let all = Quest::at(crate::scene::City::Qingmo);
    let idx = |q| all.iter().position(|&t| t == q).unwrap();
    ui.key(KeyT);
    ui.click(Action::Inspect(idx(Quest::Cargo)));
    assert_eq!(ui.get::<Quests>().current(), Some(Quest::Wolves));
    ui.click(Action::Key(Enter));
    assert_eq!(ui.get::<Quests>().current(), Some(Quest::Cargo));
    ui.key(Enter);
    assert_eq!(ui.get::<Quests>().current(), None);
    ui.key(ArrowUp);
    assert_eq!(ui.get::<Quests>().current(), None);
    ui.key(Enter);
    assert_eq!(ui.get::<Quests>().current(), Some(Quest::Caravan));
    ui.click(Action::TaskTab(crate::panels::TaskTab::Main));
    ui.click(Action::Inspect(idx(Quest::Pine))); // Pine is locked before the rescue.
    assert!(ui.hover(Action::Key(Enter)).is_none());
    ui.key(Enter);
    assert_eq!(ui.get::<Quests>().current(), Some(Quest::Caravan));
    ui.key(Escape);
    ui.key(KeyT);
    assert_eq!(ui.panels().inspect, None);
    ui.key(Enter);
    assert_eq!(ui.get::<Quests>().current(), Some(Quest::Cargo));
}

#[test]
fn quest_panel_tabs_filter_main_and_side_and_scroll_window() {
    let mut ui = Ui::new();
    ui.key(KeyT);
    assert_eq!(ui.panels().task_tab, crate::panels::TaskTab::All);
    ui.click(Action::TaskTab(crate::panels::TaskTab::Main));
    assert_eq!(ui.panels().task_tab, crate::panels::TaskTab::Main);
    assert_eq!(ui.panels().task_scroll, 0);
    // 11 main quests > 6 visible rows: pressing Down past row 6 scrolls window.
    for _ in 0..7 {
        ui.key(ArrowDown);
    }
    assert!(ui.panels().task_scroll > 0);
    let inspected = Quest::at(crate::scene::City::Qingmo)[ui.panels().inspect.unwrap()];
    assert!(inspected.kind().is_main());
    ui.key(ArrowRight);
    assert_eq!(ui.panels().task_tab, crate::panels::TaskTab::Side);
    assert_eq!(ui.panels().task_scroll, 0);
    assert_eq!(ui.panels().inspect, None);
    ui.key(ArrowDown);
    let side_inspected = Quest::at(crate::scene::City::Qingmo)[ui.panels().inspect.unwrap()];
    assert!(!side_inspected.kind().is_main());
}

#[test]
fn trader_supply_rows_are_clickable_through_sand_but_the_subtotal_is_not() {
    use crate::inventory::Stack;
    let mut ui = Ui::new();
    ui.app
        .world_mut()
        .get_mut::<Hero>(ui.actor)
        .unwrap()
        .relocate(Hero::in_town(Npc::Trader.position() + Vec2::Y * 1.3));
    ui.bag()
        .grant(
            0,
            &[Stack::new(Item::Jinchuang, 2), Stack::new(Item::Sand, 4)],
        )
        .unwrap();
    ui.key(KeyE);
    ui.click(Action::Option(3));
    let sand = Item::MEDICINES.len();
    assert!(ui.hover(Action::Supply(sand + 1, None)).is_none());
    assert!(ui.hover(Action::Supply(0, Some(ArrowRight))).is_none());
    assert!(ui.hover(Action::Supply(sand, Some(ArrowLeft))).is_none());
    ui.click(Action::Supply(sand, Some(End)));
    assert!(ui.hover(Action::Supply(sand, Some(ArrowRight))).is_none());
    ui.click(Action::Supply(sand, Some(ArrowLeft)));
    ui.click(Action::Supply(1, Some(ArrowRight)));
    ui.click(Action::Supply(1, Some(Home)));
    ui.click(Action::Supply(1, None));
    ui.key(Digit1);
    assert_eq!(ui.bag().gold, 0);
    ui.click(Action::Key(Enter));
    assert_eq!(ui.bag().gold, 34);
    assert_eq!(ui.bag().count(Item::Sand), 1);
    assert_eq!(ui.bag().count(Item::Jinchuang), 1);
}

#[test]
fn trade_failure_survives_idle_frames_until_the_player_revises_the_order() {
    let mut ui = Ui::new();
    let price = Product::SmallPill.price();
    ui.bag().gold = 10 * price;
    ui.app.world_mut().resource_mut::<Settings>().extra[0] = Enter;
    ui.key(KeyE);
    ui.click(Action::Option(1));
    ui.click(Action::Quick);
    assert_eq!(ui.bag().quick, Item::SmallPill);
    ui.click(Action::Adjust(1));
    assert_eq!(ui.bag().gold, 10 * price);
    // The balance changed since the ten-dose quote was drawn. The stale
    // quote warning must remain visible separately from the new subtotal.
    ui.bag().gold = price;
    let before = ui.get::<Bag>().clone();
    ui.click(Action::Key(Enter));
    for _ in 0..3 {
        ui.frame();
        assert!(ui.panels().failed);
        assert!(ui.panels().status.contains("报价"));
        assert_eq!(ui.get::<Bag>(), &before);
        let w = ui.app.world_mut();
        assert!(
            w.query::<(&Text, &TextColor)>()
                .iter(w)
                .any(|(t, color)| t.0.contains("报价") && color.0 == paper::RED)
        );
    }
    ui.key(Enter);
    ui.frame();
    assert!(ui.panels().failed);
    assert_eq!(ui.panels().status, "金币不足");
    assert_eq!(ui.get::<Bag>(), &before);
    ui.click(Action::Adjust(0));
    assert!(!ui.panels().failed && ui.panels().status.is_empty());
    ui.key(Enter);
    let bag = ui.get::<Bag>();
    assert_eq!((bag.gold, bag.count(Item::SmallPill)), (0, 1));
    assert!(!ui.panels().failed);
}

#[test]
fn manual_lists_all_forms_and_previews_without_spending_or_equipping() {
    use manual::Selection;
    let mut ui = Ui::new();
    let mut trained = Progress {
        level: 90,
        ..default()
    };
    trained.qigong[12] = 10;
    trained.qigong[14] = 14;
    *ui.app.world_mut().get_mut::<Progress>(ui.actor).unwrap() = trained.clone();
    ui.key(KeyP);
    assert!(ui.panels().page == Some(Page::Skills));
    assert_eq!(ui.panels().form, Selection::current(&trained));
    let slots = ui.get::<Character>().slots();
    for (tier, level) in crate::progression::SKILL_LEVELS.into_iter().enumerate() {
        let preview = Progress {
            level,
            ..trained.clone()
        };
        for (slot, kind) in slots.into_iter().enumerate() {
            let form = Selection { tier, slot };
            ui.click(Action::Form(form));
            assert_eq!(ui.panels().form, form);
            let skill = kind.skill(&preview);
            let world = ui.app.world_mut();
            let texts: Vec<_> = world
                .query::<&Text>()
                .iter(world)
                .map(|t| t.0.as_str())
                .collect();
            assert!(texts.contains(&skill.effect));
            assert!(texts.contains(&skill.name));
            assert_eq!(skill.tier, tier);
            if slot == 1 {
                let radius = crate::combat::Strike::Plunge.skill(&preview).reach;
                assert!(texts.iter().any(|s| s.contains(&format!("{radius:.2} 米"))));
            }
        }
    }
    ui.key(ArrowRight);
    ui.key(ArrowDown);
    assert_eq!(ui.panels().form, Selection::default());
    ui.key(ArrowLeft);
    ui.key(ArrowUp);
    assert_eq!(ui.panels().form, Selection { tier: 6, slot: 2 });
    ui.key(KeyP);
    assert!(ui.panels().page.is_none());
    assert_eq!(ui.get::<Progress>(), &trained);
    ui.key(KeyC);
    ui.key(KeyP);
    assert_eq!(ui.panels().form, Selection::current(&trained));
    ui.key(Escape);
    assert!(ui.panels().page.is_none());
}

#[test]
fn manual_respects_custom_bindings_and_max_tier() {
    let mut ui = Ui::new();
    ui.app.world_mut().resource_mut::<Settings>().extra[10] = KeyU;
    ui.app.world_mut().resource_mut::<Settings>().keys[6] = KeyY;
    ui.app
        .world_mut()
        .get_mut::<Progress>(ui.actor)
        .unwrap()
        .level = 200;
    ui.key(KeyP);
    assert!(ui.panels().page.is_none());
    ui.key(KeyU);
    assert!(ui.panels().page == Some(Page::Skills));
    assert_eq!(ui.panels().form.tier, 6);
    let world = ui.app.world_mut();
    let texts: Vec<_> = world
        .query::<&Text>()
        .iter(world)
        .map(|t| t.0.as_str())
        .collect();
    for expected in ["Y", "已达当前最高阶", "万川归海", "一剑开山", "长虹贯日"] {
        assert!(texts.contains(&expected));
    }
    ui.key(KeyU);
    assert!(ui.panels().page.is_none());
}

#[test]
fn online_alert_waits_for_gameplay_notice_and_never_interrupts_it() {
    let mut ui = Ui::new();
    let mut panels = ui.app.world_mut().resource_mut::<Panels>();
    panels.notify("已完成交易".into());
    panels.queue_online("好友「山月」上线了".into());
    ui.frame();
    assert_eq!(ui.panels().message, "已完成交易");
    ui.app.world_mut().resource_mut::<Panels>().remaining = 0.;
    ui.frame();
    assert_eq!(ui.panels().message, "好友「山月」上线了");
    assert!(ui.panels().pending_online.is_none());
}

#[test]
fn milestone_and_rare_share_a_notice_and_the_map_keeps_it_available() {
    let mut ui = Ui::new();
    let before = Progress {
        level: 29,
        ..default()
    };
    let next = Progress {
        level: 30,
        ..default()
    };
    let message = ui.get::<Character>().level_notice(&before, &next).unwrap();
    let w = ui.app.world_mut();
    let mut journal = w.get_mut::<crate::loot::Journal>(ui.actor).unwrap();
    journal.milestone = Some(message.clone());
    journal.rare = Some(Item::Sand);
    w.get_mut::<Visit>(ui.actor).unwrap().map = true;
    w.resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(6));
    ui.frame();
    assert_eq!(ui.panels().remaining, 5.);
    let w = ui.app.world_mut();
    w.resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(16));
    w.get_mut::<Visit>(ui.actor).unwrap().map = false;
    ui.frame();
    let w = ui.app.world_mut();
    let text = w
        .query_filtered::<&Text, With<NoticeBody>>()
        .single(w)
        .unwrap();
    assert!(text.0.contains(&message) && text.0.contains(Item::Sand.name()));
    let heading = w
        .query_filtered::<&Text, With<NoticeHeading>>()
        .single(w)
        .unwrap();
    assert_eq!(heading.0, "武功进阶");
}

#[test]
fn a_full_bag_is_reported_in_the_journal_without_claiming_the_reward() {
    let mut ui = Ui::new();
    let w = ui.app.world_mut();
    let mut tasks = w.get_mut::<Quests>(ui.actor).unwrap();
    tasks.refresh(1);
    for _ in 0..Quest::Wolves.details().target {
        tasks.kill(crate::scene::Region::Chama, crate::wild::Kind::Wolf);
    }
    ui.bag().slots = vec![
        crate::inventory::Stack::new(Item::Buckle, Item::Buckle.limit());
        crate::inventory::CAPACITY
    ];
    ui.key(KeyT);
    let w = ui.app.world_mut();
    assert!(w.query::<&Text>().iter(w).any(|s| s.0.contains("行囊已满")));
    ui.bag().slots.pop();
    ui.frame();
    let w = ui.app.world_mut();
    assert!(w.query::<&Text>().iter(w).any(|s| s.0.contains("预计升至")));
    assert_eq!(ui.get::<Quests>().ready(Npc::Inn), Some(Quest::Wolves));
    assert_eq!((ui.get::<Progress>().level, ui.bag().gold), (1, 0));
}

#[test]
fn sheet_tabs_navigate_without_replaying_actions_or_leaking_into_dialogues() {
    let mut ui = Ui::new();
    ui.key(KeyC);
    for p in [
        Page::Training,
        Page::Tasks,
        Page::Skills,
        Page::Character,
        Page::Bag,
    ] {
        ui.click(Action::Navigate(p));
        assert_eq!(ui.panels().page, Some(p));
        assert!(ui.panels().blocks());
        assert_eq!(ui.panels().inspect, None);
    }
    ui.key(Escape);
    ui.frame();
    ui.key(KeyE);
    assert_eq!(ui.panels().page, Some(Page::Talk));
    assert!(ui.hover(Action::Navigate(Page::Tasks)).is_none());
}

#[test]
fn trials_panel_uses_numeric_shortcuts_and_confirms_party_proposals() {
    use crate::multiplayer::{Challenge, Network, Operation, Social};
    let mut ui = Ui::new();
    ui.app.init_resource::<Network>();
    ui.app
        .world_mut()
        .get_mut::<Progress>(ui.actor)
        .unwrap()
        .level = 200;
    ui.key(KeyV);
    assert_eq!(ui.panels().page, Some(Page::Trials));
    // Old conflicting keys B/C/F/G/R must not mutate gear, claim sand, or fire party invites.
    for old in [KeyB, KeyC, KeyF, KeyG, KeyR] {
        ui.key(old);
    }
    assert!(ui.app.world().resource::<Network>().operations.is_empty());
    assert_eq!(ui.panels().page, Some(Page::Trials));

    // Digit 1/2/3 send title cycle, ornament cycle, and material claim.
    ui.key(Digit1);
    ui.key(Digit2);
    ui.key(Digit3);
    assert!(matches!(
        ui.app.world().resource::<Network>().operations.as_slice(),
        [
            Operation::Challenge(Challenge::Cycle(false)),
            Operation::Challenge(Challenge::Cycle(true)),
            Operation::Challenge(Challenge::Claim),
        ]
    ));
    ui.app
        .world_mut()
        .resource_mut::<Network>()
        .operations
        .clear();

    // First Digit4 asks for confirmation; changing selection clears confirmation; two Digit4s send Propose.
    ui.key(Digit4);
    assert_eq!(ui.panels().page, Some(Page::Trials));
    assert!(ui.app.world().resource::<Network>().operations.is_empty());
    assert!(ui.panels().status.contains("再次按 4"));
    ui.key(ArrowDown);
    assert!(ui.panels().confirm_propose.is_none());
    ui.key(Digit4);
    assert!(ui.app.world().resource::<Network>().operations.is_empty());
    ui.key(Digit4);
    assert!(ui.panels().page.is_none());
    assert!(matches!(
        ui.app.world().resource::<Network>().operations.as_slice(),
        [Operation::Social(Social::Propose(
            crate::endgame::Trial::Flood
        ))]
    ));
}

#[test]
fn notice_priority_queues_without_clobbering_and_map_alerts_show_over_open_map() {
    let mut ui = Ui::new();
    {
        let w = ui.app.world_mut();
        w.get_mut::<Hero>(ui.actor).unwrap().recall.notice = Some("战斗中无法施展归燕诀");
        w.get_mut::<crate::loot::Journal>(ui.actor)
            .unwrap()
            .milestone = Some("升至 Lv.10".into());
    }
    ui.frame();
    assert_eq!(ui.panels().headline, Some("修为精进"));
    assert_eq!(ui.panels().message, "升至 Lv.10");

    // Open map: map alert preempts and displays over the map while preserving queued notices.
    ui.app.world_mut().get_mut::<Visit>(ui.actor).unwrap().map = true;
    ui.app
        .world_mut()
        .resource_mut::<Panels>()
        .notify_map("战斗中无法经地图传送".into());
    ui.frame();
    {
        let w = ui.app.world_mut();
        let node = w.query_filtered::<&Node, With<Notice>>().single(w).unwrap();
        assert_eq!(node.display, Display::Flex);
        assert_eq!(ui.panels().message, "战斗中无法经地图传送");
    }

    // Expire map alert and close map: milestone returns, followed by recall notice.
    {
        let w = ui.app.world_mut();
        w.resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs(5));
        w.get_mut::<Visit>(ui.actor).unwrap().map = false;
    }
    ui.frame();
    assert_eq!(ui.panels().message, "升至 Lv.10");
    ui.app
        .world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs(6));
    ui.frame();
    assert_eq!(ui.panels().message, "战斗中无法施展归燕诀");
}

#[test]
fn defeated_training_shortcut_warns_and_tasks_switch_across_chapters() {
    let mut ui = Ui::new();
    ui.app
        .world_mut()
        .get_mut::<Hero>(ui.actor)
        .unwrap()
        .combat
        .life = 0;
    ui.key(KeyG);
    assert_eq!(ui.panels().page, None);
    assert!(ui.panels().message.contains("败北倒地时无法分配气功"));

    {
        let w = ui.app.world_mut();
        w.get_mut::<Hero>(ui.actor).unwrap().combat.life = 100;
        w.get_mut::<Progress>(ui.actor).unwrap().level = 55;
        w.get_mut::<Visit>(ui.actor).unwrap().scene = crate::scene::Scene::Chixia;
    }
    ui.key(KeyT);
    assert_eq!(ui.panels().page, Some(Page::Tasks));
    ui.key(ArrowLeft);
    assert_eq!(ui.panels().task_city, Some(crate::scene::City::Qingmo));
    let w = ui.app.world_mut();
    assert!(w.query::<&Text>().iter(w).any(|t| t.0.contains("茶马古道")));
}
