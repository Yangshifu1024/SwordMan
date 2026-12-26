use super::*;
use crate::{
    inventory::{CAPACITY, MEDICINE_TICKS},
    movement::Hero,
    progression::{Progress, Stats},
    quests::{Quest, Quests, Stage},
};
use bevy::{ecs::system::SystemParam, ui::FocusPolicy};

const INK: Color = Color::srgb_u8(10, 30, 40);
const TILE: Color = Color::srgb_u8(23, 54, 64);
const EDGE: Color = Color::srgb_u8(49, 87, 94);
const JADE: Color = Color::srgb_u8(116, 232, 205);
const MOSS: Color = Color::srgb_u8(22, 93, 90);
const GOLD: Color = Color::srgb_u8(240, 198, 125);
const PAPER: Color = Color::srgb_u8(255, 241, 211);
const MUTED: Color = Color::srgb_u8(165, 194, 189);
const TYPES: [&str; 5] = ["金币", "消耗品", "材料", "装备", "任务物品"];

#[derive(Component)]
struct Sheet;
#[derive(Component)]
struct Page(bool);
#[derive(Component)]
struct Book;
#[derive(Component)]
enum Icon {
    Cell(usize),
    Selected,
    Fixed(Item),
}
#[derive(Component)]
enum Caption {
    Balance,
    Usage,
    Occupancy,
    ItemFilter,
    Title,
    Type,
    Quantity,
    Note,
    Lock,
    Equip,
    Sort,
    Reset,
    Dose,
    Auto,
    Timing,
    Stock(Item),
    Count(usize),
    Focus,
    Keys,
}

// A single transform keeps both pointer targets and text inside the logical
// window. Using the shorter axis alone clips the right page in portrait mode.
fn book_scale(size: Vec2) -> f32 {
    crate::hud::panel_scale(size, vec2(1056., 642.))
}
fn at([x, y, w, h]: [f32; 4]) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        width: px(w),
        height: px(h),
        align_items: AlignItems::Center,
        ..default()
    }
}
fn label(font: &Handle<Font>, value: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font: FontSource::Handle(font.clone()),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
        TextLayout::no_wrap(),
        Pickable::IGNORE,
        FocusPolicy::Pass,
    )
}
fn caption(
    ui: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    rect: [f32; 4],
    role: Caption,
    size: f32,
    color: Color,
) {
    ui.spawn(at(rect))
        .with_child((role, label(font, "", size, color)));
}
fn button(
    ui: &mut ChildSpawnerCommands,
    font: &Handle<Font>,
    rect: [f32; 4],
    action: Action,
    text: &str,
) {
    ui.spawn((
        action,
        RelativeCursorPosition::default(),
        Node {
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1.)),
            ..at(rect)
        },
        BorderColor::all(EDGE),
        BackgroundColor(TILE),
    ))
    .with_children(|tile| {
        if let Action::Cell(i) = action {
            tile.spawn((
                Icon::Cell(i),
                at([0., 0., 39., 39.]),
                ImageNode::default(),
                FocusPolicy::Pass,
                Pickable::IGNORE,
            ));
            tile.spawn(Node {
                justify_content: JustifyContent::End,
                ..at([0., 24., 38., 16.])
            })
            .with_child((
                Caption::Count(i),
                label(font, "", 15., PAPER),
                TextShadow {
                    color: INK,
                    offset: vec2(1., 1.),
                },
            ));
        } else if let Action::Quick(item) = action {
            tile.spawn((
                Icon::Fixed(item),
                at([3., 0., 33., 33.]),
                ImageNode::default(),
                FocusPolicy::Pass,
                Pickable::IGNORE,
            ));
            tile.spawn(Node {
                justify_content: JustifyContent::End,
                ..at([30., 4., 39., 26.])
            })
            .with_child((Caption::Stock(item), label(font, "", 14., PAPER)));
            tile.spawn(Node {
                justify_content: JustifyContent::Center,
                ..at([0., 32., 73., 21.])
            })
            .with_child(label(font, item.name(), 13.5, PAPER));
        } else {
            let mut name = tile.spawn(label(
                font,
                text,
                if matches!(action, Action::Toggle(_)) {
                    16.
                } else {
                    17.
                },
                PAPER,
            ));
            match action {
                Action::ItemFilter => {
                    name.insert(Caption::ItemFilter);
                }
                Action::Lock => {
                    name.insert(Caption::Lock);
                }
                Action::Cycle => {
                    name.insert(Caption::Dose);
                }
                Action::Equip => {
                    name.insert(Caption::Equip);
                }
                Action::Sort => {
                    name.insert(Caption::Sort);
                }
                Action::Reset => {
                    name.insert(Caption::Reset);
                }
                _ => {}
            }
        }
    });
}

pub fn setup(cmd: &mut Commands, font: Handle<Font>) {
    let f = &font;
    cmd.spawn((
        Sheet,
        GlobalZIndex(35),
        FocusPolicy::Block,
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba_u8(2, 12, 21, 174)),
    ))
    .with_children(|root| {
        root.spawn((
            Book,
            Node {
                width: px(1024.),
                height: px(610.),
                flex_shrink: 0.,
                border: UiRect::all(px(1.5)),
                ..default()
            },
            BorderColor::all(GOLD),
            BackgroundColor(INK),
        ))
        .with_children(|ui| {
            ui.spawn((
                at([0., 0., 1020., 62.]),
                BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
                    Color::srgb_u8(26, 78, 78).into(),
                    INK.into(),
                ]))]),
            ));
            for (size, color) in [(23., GOLD), (19., INK), (11., JADE)] {
                ui.spawn((
                    at([39. - size / 2., 31. - size / 2., size, size]),
                    UiTransform::from_rotation(Rot2::degrees(45.)),
                    BackgroundColor(color),
                ));
            }
            ui.spawn(at([70., 1., 107., 60.]))
                .with_child(label(f, "行  囊", 28., PAPER));
            caption(ui, f, [173., 2., 203., 31.], Caption::Usage, 18., MUTED);
            caption(
                ui,
                f,
                [173., 32., 532., 27.],
                Caption::Occupancy,
                15.,
                MUTED,
            );
            ui.spawn((
                Icon::Fixed(Item::Gold),
                at([382., 4., 26., 26.]),
                ImageNode::default(),
            ));
            caption(ui, f, [414., 2., 292., 31.], Caption::Balance, 19., GOLD);
            ui.spawn((
                Node {
                    border: UiRect::all(px(1.5)),
                    justify_content: JustifyContent::Center,
                    ..at([595., 13., 104., 36.])
                },
                BackgroundColor(TILE),
                BorderColor::all(EDGE),
                RelativeCursorPosition::default(),
                crate::panels::paper::Action::Navigate(crate::panels::Page::Character),
            ))
            .with_child(label(f, "侠客录", 16., PAPER));
            button(ui, f, [711., 13., 146., 36.], Action::Sort, "");
            ui.spawn((
                Node {
                    border: UiRect::all(px(1.5)),
                    justify_content: JustifyContent::Center,
                    ..at([873., 13., 129., 36.])
                },
                BackgroundColor(TILE),
                BorderColor::all(EDGE),
                RelativeCursorPosition::default(),
                crate::panels::paper::Action::Key(KeyCode::Escape),
            ))
            .with_child(label(f, "Esc  合卷", 16., PAPER));
            ui.spawn((at([0., 62., 1020., 1.]), BackgroundColor(EDGE)));
            ui.spawn((at([495., 79., 1., 488.]), BackgroundColor(EDGE)));
            for (i, title) in ["全部", "消耗品", "材料", "装备", "任务物品"]
                .iter()
                .enumerate()
            {
                button(
                    ui,
                    f,
                    [26. + 90. * i as f32, 77., 87., 34.],
                    Action::Category(i),
                    title,
                );
            }
            for i in 0..CAPACITY {
                button(
                    ui,
                    f,
                    [
                        26. + 45. * (i % 10) as f32,
                        122. + 45. * (i / 10) as f32,
                        42.,
                        42.,
                    ],
                    Action::Cell(i),
                    "",
                );
            }
            button(
                ui,
                f,
                [518., 77., 234., 34.],
                Action::Filters(false),
                "物品与用药",
            );
            button(
                ui,
                f,
                [760., 77., 234., 34.],
                Action::Filters(true),
                "自动拾取",
            );
            ui.spawn((Page(false), at([518., 122., 476., 447.])))
                .with_children(|p| details(p, f));
            ui.spawn((Page(true), at([518., 122., 476., 447.])))
                .with_children(|p| filters(p, f));
            caption(ui, f, [27., 570., 960., 34.], Caption::Keys, 16., MUTED);
        });
    });
}

fn details(ui: &mut ChildSpawnerCommands, f: &Handle<Font>) {
    ui.spawn((
        Node {
            border: UiRect::all(px(1.)),
            ..at([0., 0., 476., 145.])
        },
        BorderColor::all(EDGE),
        BackgroundGradient(vec![Gradient::Linear(LinearGradient::to_right(vec![
            Color::srgb_u8(33, 82, 85).into(),
            TILE.into(),
        ]))]),
    ));
    ui.spawn((
        Node {
            border: UiRect::all(px(1.5)),
            ..at([14., 12., 85., 85.])
        },
        BorderColor::all(GOLD),
        BackgroundColor(INK),
    ));
    ui.spawn((
        Icon::Selected,
        at([18., 16., 77., 77.]),
        ImageNode::default(),
    ));
    caption(ui, f, [116., 8., 348., 35.], Caption::Title, 24., GOLD);
    caption(ui, f, [116., 43., 348., 27.], Caption::Type, 16., JADE);
    caption(ui, f, [116., 71., 348., 26.], Caption::Quantity, 16., PAPER);
    ui.spawn((at([15., 104., 446., 1.]), BackgroundColor(EDGE)));
    caption(ui, f, [15., 108., 447., 31.], Caption::Note, 16., PAPER);
    button(ui, f, [0., 153., 177., 38.], Action::Equip, "");
    button(ui, f, [184., 153., 155., 38.], Action::Lock, "");
    button(ui, f, [346., 153., 130., 38.], Action::ItemFilter, "");
    ui.spawn((at([0., 204., 476., 1.]), BackgroundColor(EDGE)));
    ui.spawn(at([0., 209., 195., 34.]))
        .with_child(label(f, "随 身 药 品", 20., GOLD));
    caption(ui, f, [223., 209., 253., 34.], Caption::Timing, 16., MUTED);
    for (i, item) in Item::MEDICINES.into_iter().enumerate() {
        button(
            ui,
            f,
            [80. * i as f32, 246., 75., 56.],
            Action::Quick(item),
            "",
        );
    }
    button(ui, f, [0., 310., 476., 38.], Action::Cycle, "");
    caption(ui, f, [0., 355., 476., 35.], Caption::Auto, 16., JADE);
    for (i, threshold) in THRESHOLDS.into_iter().enumerate() {
        let text = if threshold == 0 {
            "关闭".to_owned()
        } else {
            format!("{threshold}%")
        };
        button(
            ui,
            f,
            [96. * i as f32, 401., 91., 42.],
            Action::Auto(threshold),
            &text,
        );
    }
}

fn filters(ui: &mut ChildSpawnerCommands, f: &Handle<Font>) {
    for (y, title) in [(0., "按类别"), (83., "按品质"), (166., "按物品")] {
        ui.spawn(at([0., y, 175., 29.]))
            .with_child(label(f, title, 18., GOLD));
    }
    ui.spawn(at([192., 0., 290., 29.])).with_child(label(
        f,
        "青色允许拾取，暗色留在地上",
        17.,
        MUTED,
    ));
    for (i, title) in TYPES.into_iter().enumerate() {
        button(
            ui,
            f,
            [96. * i as f32, 34., 91., 37.],
            Action::Toggle(i),
            title,
        );
    }
    for (i, title) in ["普通", "稀有"].into_iter().enumerate() {
        button(
            ui,
            f,
            [241. * i as f32, 117., 234., 37.],
            Action::Toggle(5 + i),
            title,
        );
    }
    for (i, item) in ITEMS.into_iter().enumerate() {
        button(
            ui,
            f,
            [96. * (i % 5) as f32, 200. + 43. * (i / 5) as f32, 91., 37.],
            Action::Toggle(7 + i),
            item.name(),
        );
    }
    caption(ui, f, [0., 335., 476., 32.], Caption::Focus, 17., JADE);
    ui.spawn(at([0., 367., 476., 28.])).with_child(label(
        f,
        "三项均允许才会自动拾取，过滤后仍可手动拾取。",
        16.,
        MUTED,
    ));
    button(ui, f, [0., 401., 475., 42.], Action::Reset, "");
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, draw);
}

fn description(
    item: Item,
    bag: &Bag,
    progress: &Progress,
    quests: &Quests,
    life: i32,
    stats: &Stats,
) -> String {
    let owned = bag.count(item);
    if let Some(price) = item.sell_price() {
        let state = if bag.locked.contains(&item) {
            "已锁定，出售时跳过"
        } else {
            "行商收购"
        };
        return format!(
            "{state}    每件 {price} 金    共 {} 金",
            price * u64::from(owned)
        );
    }
    match item {
        Item::Sand => match progress.enhance_cost() {
            Some((fee, cost)) => {
                let target = progress.enhancement + 1;
                let status = if cost <= owned {
                    "已备齐".into()
                } else {
                    format!("还缺 {} 份", cost - owned)
                };
                format!("鸣铁铺  +{target}    {fee} 金    需 {cost} 份    {status}")
            }
            None => "破晓已达 +100，淬锋砂仍可收进行囊。".into(),
        },
        Item::RareGear => "稀有护具，单件占一格。行商不收购此物。".into(),
        Item::Quest => {
            let q = Quest::Cargo;
            let details = q.details();
            match quests.stage(q, progress.level) {
                Stage::Done => format!("{}已交付，余下的货签留作纪念。", details.name),
                Stage::Deliver => format!(
                    "{}  ·  前往{}交给{}",
                    details.name,
                    details.npc.site(),
                    details.npc.name()
                ),
                Stage::Active(n) => format!(
                    "{}  ·  云脚茶田    已收集 {n} / {} 张",
                    details.name, details.target
                ),
                _ => format!("{}的交付凭证，需达到 Lv.{}。", details.name, details.level),
            }
        }
        _ => {
            let full = item.recovery(stats.max_life, stats.healing);
            let gain = if life <= 0 {
                0
            } else {
                full.min((stats.max_life - life).max(0))
            };
            if life <= 0 {
                return "败北时无法服药，复活后可用。".into();
            }
            format!("每份恢复 {full}    当前可回 {gain}    溢出 {}", full - gain)
        }
    }
}

fn threshold(max: i32, auto: u8) -> i64 {
    // Automatic use is strictly below the selected percentage, including
    // when the exact threshold is a whole point of health.
    (i64::from(max) * i64::from(auto) - 1) / 100
}

fn occupancy(bag: &Bag) -> String {
    if bag.slots.is_empty() {
        return "尚未收纳物品".into();
    }
    let mut counts = [0usize; ITEMS.len()];
    for stack in &bag.slots {
        counts[stack.item as usize] += 1;
    }
    let mut ranked = ITEMS;
    ranked.sort_by_key(|&item| std::cmp::Reverse(counts[item as usize]));
    let leaders = ranked
        .into_iter()
        .take(3)
        .filter(|&item| counts[item as usize] > 0)
        .map(|item| format!("{} {} 格", item.name(), counts[item as usize]))
        .collect::<Vec<_>>()
        .join("   ·   ");
    format!("占格最多    {leaders}")
}

fn filter_hint(bag: &Bag, index: usize) -> String {
    if index < 7 {
        let allowed = ITEMS.iter().filter(|&&i| bag.filter.allows(i)).count();
        return format!(
            "自动拾取    {allowed} / {} 种    ·    已过滤 {} 种",
            ITEMS.len(),
            ITEMS.len() - allowed
        );
    }
    let item = ITEMS[index - 7];
    let filter = &bag.filter;
    if filter.allows(item) {
        return format!("{}    ·    允许自动拾取", item.name());
    }
    let blocked = [
        (filter.blocked_categories.contains(&item.category()), "类别"),
        (filter.blocked_qualities.contains(&item.quality()), "品质"),
        (filter.blocked_items.contains(&item), "物品"),
    ]
    .into_iter()
    .filter_map(|(blocked, name)| blocked.then_some(name))
    .collect::<Vec<_>>()
    .join("、");
    format!("{}    ·    被{blocked}规则过滤", item.name())
}

#[derive(SystemParam)]
struct BagWidgets<'w, 's> {
    book: Single<'w, 's, &'static mut UiTransform, With<Book>>,
    sheet: Single<'w, 's, &'static mut Node, With<Sheet>>,
    pages: Query<'w, 's, (&'static Page, &'static mut Node), Without<Sheet>>,
    controls: Query<
        'w,
        's,
        (
            &'static Action,
            &'static RelativeCursorPosition,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
    >,
    captions: Query<'w, 's, (&'static Caption, &'static mut Text, &'static mut TextColor)>,
    icons: Query<'w, 's, (&'static Icon, &'static mut ImageNode)>,
}

fn draw(
    settings: Res<crate::settings::Settings>,
    panels: Res<Panels>,
    state: Res<Selection>,
    local: Single<(&Bag, &Progress, &Hero, &Quests), With<LocalPlayer>>,
    window: Single<&Window>,
    art: Res<icons::Icons>,
    mut ui: BagWidgets,
) {
    let opened = panels.bag_open();
    let visible = |yes| if yes { Display::Flex } else { Display::None };
    if ui.sheet.display != visible(opened) {
        ui.sheet.display = visible(opened);
    }
    if !opened {
        return;
    }
    let scale = book_scale(window.resolution.size());
    if ui.book.scale.x != scale {
        ui.book.scale = Vec2::splat(scale);
    }
    for (page, mut node) in &mut ui.pages {
        let display = visible(page.0 == state.filtering);
        if node.display != display {
            node.display = display;
        }
    }
    let (bag, progress, hero, quests) = *local;
    let life = hero.combat.life;
    let shortcuts = Shortcuts::new(&settings);
    let hotkey = |key, label| shortcuts.local(key, label).1;
    let stock = bag.count(bag.quick);
    let stats = progress.stats();
    let mut occupied = state.visible(bag);
    let slots: [Option<Stack>; CAPACITY] = std::array::from_fn(|_| occupied.next());
    let selected = slots[state.cell];
    let item = selected.map(|s| s.item);
    let locked = item.is_some_and(|i| bag.locked.contains(&i));
    let medicine = item.is_some_and(|i| i.category() == Category::Consumable);
    for (action, hover, mut surface, mut edge) in &mut ui.controls {
        let (lit, focus, disabled) = match *action {
            Action::Category(i) => (i == state.tab, false, false),
            Action::Filters(active) => (state.filtering == active, false, false),
            Action::Cell(i) => (false, state.cell == i && !state.filtering, false),
            Action::Auto(t) => (bag.auto == t, false, false),
            Action::Quick(m) => (bag.quick == m, bag.quick == m, false),
            Action::Toggle(i) => (rule_enabled(bag, i), state.rule == i, false),
            Action::Equip => (item == Some(bag.quick), false, !medicine),
            Action::Lock => (locked, false, item.is_none()),
            Action::ItemFilter => (false, false, item.is_none()),
            _ => (false, false, false),
        };
        let slot = match *action {
            Action::Cell(i) => slots[i],
            _ => None,
        };
        let rare = slot.is_some_and(|s| s.item.quality() == Quality::Rare);
        let border = if focus {
            GOLD
        } else if !disabled && (lit || hover.cursor_over || rare) {
            JADE
        } else {
            EDGE
        };
        let color = if lit || !disabled && hover.cursor_over {
            MOSS
        } else if focus {
            Color::srgb_u8(83, 74, 51)
        } else if disabled || matches!(action, Action::Toggle(_)) {
            INK
        } else if rare {
            Color::srgb_u8(26, 64, 77)
        } else {
            TILE
        };
        edge.set_if_neq(BorderColor::all(border));
        surface.set_if_neq(BackgroundColor(color));
    }
    for (icon, mut image) in &mut ui.icons {
        let entry = match *icon {
            Icon::Cell(i) => slots[i].map(|s| s.item),
            Icon::Selected => item,
            Icon::Fixed(i) => Some(i),
        };
        let tint = match *icon {
            Icon::Cell(_) if entry.is_none() => Color::NONE,
            Icon::Fixed(m) if m != Item::Gold && bag.count(m) == 0 => Color::srgba(1., 1., 1., 0.5),
            _ => Color::WHITE,
        };
        if image.color != tint {
            image.color = tint;
        }
        if tint != Color::NONE && image.image != art.0[&entry] {
            image.image = art.0[&entry].clone();
        }
    }
    for (caption, mut text, mut color) in &mut ui.captions {
        use KeyCode::*;
        let mut tint = color.0;
        let value = match *caption {
            Caption::Usage => {
                let used = bag.slots.len();
                if let Some(warning) = bag.space_warning() {
                    tint = if used == CAPACITY {
                        Color::srgb_u8(255, 145, 116)
                    } else {
                        GOLD
                    };
                    format!("{warning}    {used} / {CAPACITY} 格")
                } else {
                    tint = MUTED;
                    format!("已用    {used} / {CAPACITY} 格")
                }
            }
            Caption::Occupancy => occupancy(bag),
            Caption::ItemFilter => {
                tint = if item.is_some() { PAPER } else { MUTED };
                format!("{}  拾取规则", hotkey(KeyF, "F"))
            }
            Caption::Balance => format!("{}  金", bag.gold),
            Caption::Sort => format!("{}   一键整理", hotkey(KeyZ, "Z")),
            Caption::Reset => format!("{}   全部开启", hotkey(KeyR, "R")),
            Caption::Title => item.map_or("空格位", Item::name).to_owned(),
            Caption::Type => item.map_or_else(
                || "各分类共用格位".to_owned(),
                |i| {
                    let kind = TYPES[CATEGORIES.iter().position(|&c| c == i.category()).unwrap()];
                    let quality = if i.quality() == Quality::Rare {
                        "稀有"
                    } else {
                        "普通"
                    };
                    let filter = if bag.filter.allows(i) {
                        "自动拾取"
                    } else {
                        "手动拾取"
                    };
                    let tag = if locked { "   ·   已锁" } else { "" };
                    format!("{kind}   ·   {quality}   ·   {filter}{tag}")
                },
            ),
            Caption::Quantity => selected.map_or_else(
                || format!("剩余 {} 格", CAPACITY - bag.slots.len()),
                |s| {
                    format!(
                        "本格 {} / {}    合计 {}    占 {} 格",
                        s.count,
                        s.item.limit(),
                        bag.count(s.item),
                        bag.slots.iter().filter(|slot| slot.item == s.item).count()
                    )
                },
            ),
            Caption::Note => item.map_or_else(
                || "选择左侧物品查看详情，或切换到自动拾取。".to_owned(),
                |i| description(i, bag, progress, quests, life, &stats),
            ),
            Caption::Lock => {
                tint = if item.is_none() { MUTED } else { PAPER };
                let action = if locked { "解锁" } else { "锁定" };
                format!("{}   {action}同类物品", hotkey(KeyL, "L"))
            }
            Caption::Equip => {
                tint = if medicine { PAPER } else { MUTED };
                if item == Some(bag.quick) {
                    "当前快捷药品".into()
                } else {
                    format!("{}   设为快捷药品", hotkey(Enter, "Enter"))
                }
            }
            Caption::Stock(m) => {
                let n = bag.count(m);
                tint = if n == 0 { MUTED } else { PAPER };
                n.to_string()
            }
            Caption::Dose => {
                let heal = bag.quick.recovery(stats.max_life, stats.healing);
                let label = settings.key_label(8);
                format!(
                    "{label} 切换   ·   {}   ×{stock}    恢复 {heal}",
                    bag.quick.name()
                )
            }
            Caption::Timing => {
                tint = if stock == 0 {
                    Color::srgb_u8(255, 163, 134)
                } else {
                    MUTED
                };
                if stock == 0 {
                    "快捷药品已用尽，选药可切换".into()
                } else if bag.medicine_cd > 0 {
                    format!("共用冷却还剩 {:.1} 秒", f32::from(bag.medicine_cd) / 60.)
                } else {
                    format!("手动与自动共用 {} 秒冷却", MEDICINE_TICKS / 60)
                }
            }
            Caption::Auto => {
                let key = hotkey(KeyA, "A");
                if bag.auto == 0 {
                    format!("{key}  自动服药已关闭     气血 {life} / {}", stats.max_life)
                } else {
                    format!(
                        "{key}  低于 {}% 自动服药    气血不高于 {} 时触发",
                        bag.auto,
                        threshold(stats.max_life, bag.auto)
                    )
                }
            }
            Caption::Count(i) => slots[i].map_or_else(String::new, |s| s.count.to_string()),
            Caption::Focus => filter_hint(bag, state.rule),
            Caption::Keys => {
                let tab = hotkey(Tab, "Tab");
                let note = shortcuts.help(&settings);
                if state.filtering {
                    let check = hotkey(Enter, "Enter");
                    format!("方向键 选择规则     {check} 开关     {tab} 返回物品与用药{note}")
                } else {
                    format!(
                        "1–5 分类     方向键 选格     {tab} 自动拾取     点选药品设为快捷药{note}"
                    )
                }
            }
        };
        if color.0 != tint {
            color.0 = tint;
        }
        if text.0 != value {
            text.0 = value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn book_and_last_row_fit_narrow_and_wide_logical_viewports() {
        for size in [
            vec2(640., 480.),
            vec2(768., 1024.),
            vec2(1152., 648.),
            vec2(2560., 1080.),
        ] {
            let scale = book_scale(size);
            let extent = vec2(1024., 610.) * scale;
            let origin = (size - extent) * 0.5;
            assert!(origin.cmpgt(Vec2::ZERO).all());
            let bottom = origin + vec2(26. + 9. * 45. + 42., 122. + 9. * 45. + 42.) * scale;
            assert!(bottom.cmplt(size).all());
        }
    }

    #[test]
    fn displayed_auto_boundary_matches_the_actual_drink_tick() {
        for max in [100, 101, 127, 833, 12388] {
            for percent in [20, 30, 40, 50] {
                let last = threshold(max, percent) as i32;
                let mut bag = Bag {
                    auto: percent,
                    ..default()
                };
                bag.grant(0, &[Stack::new(bag.quick, 1)]).unwrap();
                let mut life = last + 1;
                assert_eq!(bag.tick_medicine(false, &mut life, max, 1.), 0);
                life -= 1;
                assert!(bag.tick_medicine(false, &mut life, max, 1.) > 0);
                assert_eq!(bag.count(bag.quick), 0);
            }
        }
    }

    #[test]
    fn space_counts_stacks_not_quantities_and_clears_after_freeing_space() {
        let mut bag = Bag::default();
        bag.grant(
            500,
            &[
                Stack::new(Item::Sand, 999),
                Stack::new(Item::Cake, 1),
                Stack::new(Item::Fang, 4),
            ],
        )
        .unwrap();
        bag.slots
            .resize(CAPACITY - 11, Stack::new(Item::RareGear, 1));
        assert_eq!(bag.space_warning(), None);
        assert_eq!(
            occupancy(&bag),
            "占格最多    青玉护腕 86 格   ·   桂花米糕 1 格   ·   淬锋砂 1 格"
        );
        bag.slots.push(Stack::new(Item::Cake, 1));
        assert_eq!(bag.space_warning(), Some("将满"));
        bag.slots.resize(CAPACITY, Stack::new(Item::RareGear, 1));
        assert_eq!(bag.space_warning(), Some("已满"));
        bag.slots.truncate(3);
        assert_eq!(bag.space_warning(), None);
    }

    #[test]
    fn detail_explains_overheal_lock_and_combined_filters_without_consuming() {
        let p = Progress::default();
        let stats = p.stats();
        let q = Quests::default();
        let mut bag = Bag::default();
        bag.grant(
            0,
            &[Stack::new(Item::Fang, 4), Stack::new(Item::Jinchuang, 1)],
        )
        .unwrap();
        bag.locked.insert(Item::Fang);
        assert!(description(Item::Fang, &bag, &p, &q, 80, &stats).contains("已锁定"));
        let heal = description(Item::Jinchuang, &bag, &p, &q, stats.max_life - 7, &stats);
        assert!(heal.contains("当前可回 7"));
        assert!(heal.contains("溢出 43"));
        let i = ITEMS.iter().position(|&item| item == Item::Sand).unwrap() + 7;
        bag.filter.blocked_items.insert(Item::Sand);
        bag.filter.blocked_categories.insert(Category::Material);
        bag.filter.blocked_qualities.insert(Quality::Rare);
        assert!(filter_hint(&bag, i).contains("类别、品质、物品"));
        assert_eq!(bag.count(Item::Fang), 4);
        assert_eq!(bag.count(Item::Jinchuang), 1);
    }
}
