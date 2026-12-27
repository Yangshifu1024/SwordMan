use super::*;
use crate::{
    inventory::{CAPACITY, MEDICINE_TICKS},
    movement::Hero,
    progression::{Progress, Stats},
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
const TYPES: [&str; CATEGORIES.len()] = ["金币", "消耗品", "材料", "任务物品"];
const GRADES: [&str; QUALITIES.len()] = ["普通", "稀有"];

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
    CategoryRule,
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
    RuleState(usize),
    Manual,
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
        } else if let Action::Toggle(i) = action {
            tile.spawn(at([15., 0., 115., 46.]))
                .with_child(label(font, text, 18., PAPER));
            tile.spawn(Node {
                justify_content: JustifyContent::End,
                ..at([129., 0., 88., 46.])
            })
            .with_child((Caption::RuleState(i), label(font, "", 15., JADE)));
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
            let mut name = tile.spawn(label(font, text, 17., PAPER));
            match action {
                Action::CategoryRule => {
                    name.insert(Caption::CategoryRule);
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
            for (i, title) in ["全部", "消耗品", "材料"].iter().enumerate() {
                button(
                    ui,
                    f,
                    [26. + 151. * i as f32, 77., 146., 34.],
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
    button(ui, f, [346., 153., 130., 38.], Action::CategoryRule, "");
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
    for (y, title) in [(0., "按类别"), (166., "按品质")] {
        ui.spawn(at([0., y, 140., 31.]))
            .with_child(label(f, title, 19., GOLD));
    }
    ui.spawn(at([153., 0., 323., 31.])).with_child(label(
        f,
        "两项均开启时，物品才会自动入包",
        16.,
        MUTED,
    ));
    for (i, title) in TYPES.into_iter().chain(GRADES).enumerate() {
        let y = if i < CATEGORIES.len() {
            40. + (i / 2) as f32 * 56.
        } else {
            206.
        };
        button(
            ui,
            f,
            [243. * (i % 2) as f32, y, 233., 48.],
            Action::Toggle(i),
            title,
        );
    }
    ui.spawn((
        Node {
            border: UiRect::left(px(3.)),
            ..at([0., 277., 476., 103.])
        },
        BorderColor::all(JADE),
        BackgroundColor(INK),
    ))
    .with_children(|info| {
        caption(info, f, [15., 8., 454., 32.], Caption::Focus, 17., JADE);
        info.spawn(at([15., 41., 454., 26.])).with_child(label(
            f,
            "新物品沿用筛选规则，任务物品只记进度，不占行囊。",
            15.,
            PAPER,
        ));
        caption(info, f, [15., 67., 454., 26.], Caption::Manual, 15., MUTED);
    });
    button(ui, f, [0., 401., 475., 42.], Action::Reset, "");
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, draw);
}

fn description(item: Item, bag: &Bag, progress: &Progress, life: i32, stats: &Stats) -> String {
    let owned = bag.count(item);
    if Item::JUNK.contains(&item) {
        let price = item.sell_price().unwrap();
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
            None => "武器已达 +100，多余的淬锋砂可卖给行商。".into(),
        },
        Item::Quest => "任务物品记入任务进度，不占行囊。".into(),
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
    // 只遍历背包里占用的格位，物品目录扩展不会增加这里的开销。
    let mut counts = std::collections::BTreeMap::new();
    for stack in &bag.slots {
        *counts.entry(stack.item).or_insert(0usize) += 1;
    }
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
    let leaders = ranked
        .into_iter()
        .take(3)
        .map(|(item, count)| format!("{} {} 格", item.name(), count))
        .collect::<Vec<_>>()
        .join("   ·   ");
    format!("占格最多    {leaders}")
}

fn filter_hint(bag: &Bag) -> String {
    let active = |i: &usize| rule_enabled(bag, *i);
    let categories = (0..CATEGORIES.len()).filter(active).count();
    let qualities = (CATEGORIES.len()..CATEGORIES.len() + QUALITIES.len())
        .filter(active)
        .count();
    if categories == 0 || qualities == 0 {
        return "自动拾取已暂停，至少开启一个类别和一种品质".into();
    }
    if !bag.filter.allows(Item::Quest) {
        return "任务物品已被过滤，需手动拾取".into();
    }
    format!(
        "已开启    {categories} / {} 类    ·    {qualities} / {} 种品质",
        CATEGORIES.len(),
        QUALITIES.len()
    )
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

type BagPlayer<'a> = (Ref<'a, Bag>, Ref<'a, Progress>, &'a Hero);

#[allow(clippy::too_many_arguments)]
fn draw(
    settings: Res<crate::settings::Settings>,
    panels: Res<Panels>,
    state: Res<Selection>,
    local: Single<BagPlayer, With<LocalPlayer>>,
    window: Single<&Window>,
    art: Res<icons::Icons>,
    mut ui: BagWidgets,
    mut last_drawn: Local<Option<i32>>,
) {
    let opened = panels.bag_open();
    let visible = |yes| if yes { Display::Flex } else { Display::None };
    if ui.sheet.display != visible(opened) {
        ui.sheet.display = visible(opened);
    }
    if !opened {
        *last_drawn = None;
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
    let (bag, progress, hero) = local.into_inner();
    let life = hero.combat.life;
    let mut occupied = state.visible(&bag);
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
            Action::Toggle(i) => (rule_enabled(&bag, i), state.rule == i, false),
            Action::Equip => (item == Some(bag.quick), false, !medicine),
            Action::Lock => (locked, false, item.is_none()),
            Action::CategoryRule => (false, false, item.is_none()),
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
    if *last_drawn == Some(life)
        && !panels.is_changed()
        && !state.is_changed()
        && !settings.is_changed()
        && !bag.is_changed()
        && !progress.is_changed()
    {
        return;
    }
    *last_drawn = Some(life);
    let bag = &*bag;
    let progress = &*progress;
    let shortcuts = Shortcuts::new(&settings);
    let hotkey = |key, label| shortcuts.local(key, label).1;
    let stock = bag.count(bag.quick);
    let stats = progress.stats();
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
            Caption::CategoryRule => {
                tint = if item.is_some() { PAPER } else { MUTED };
                format!("{}  类别规则", hotkey(KeyF, "F"))
            }
            Caption::Balance => format!("{}  金", bag.gold),
            Caption::Sort => format!("{}   一键整理", hotkey(KeyZ, "Z")),
            Caption::Reset => format!("{}   全部开启", hotkey(KeyR, "R")),
            Caption::Title => item.map_or_else(
                || "空格位".into(),
                |i| match i.sell_price() {
                    Some(price) if !Item::JUNK.contains(&i) => {
                        format!("{}    行商 {price} 金/件", i.name())
                    }
                    _ => i.name().to_owned(),
                },
            ),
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
                |i| description(i, bag, progress, life, &stats),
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
            Caption::Focus => filter_hint(bag),
            Caption::Manual => format!(
                "野外按 {} 仍可手动拾取，已有物品不受影响。",
                settings.key_label(11)
            ),
            Caption::RuleState(i) => {
                if rule_enabled(bag, i) {
                    tint = JADE;
                    "开启".into()
                } else {
                    tint = MUTED;
                    "关闭".into()
                }
            }
            Caption::Keys => {
                let tab = hotkey(Tab, "Tab");
                let note = shortcuts.help(&settings);
                if state.filtering {
                    let check = hotkey(Enter, "Enter");
                    format!("方向键 选择规则     {check} 开关     {tab} 返回物品与用药{note}")
                } else {
                    format!(
                        "1–3 分类     方向键 选格     {tab} 自动拾取     点选药品设为快捷药{note}"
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
mod tests;
