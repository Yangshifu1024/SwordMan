use super::*;
use crate::{inventory::CAPACITY, progression::Progress};
use bevy::ui::FocusPolicy;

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
struct Icon(Option<usize>);
#[derive(Component)]
enum Caption {
    Balance,
    Usage,
    Title,
    Type,
    Quantity,
    Note,
    Lock,
    Dose,
    Effect,
    Count(usize),
    Focus,
    Keys,
}

// Logical positions use the same 1152 × 648 reference as the game window.
fn u(v: f32) -> Val {
    vmin(v / 6.48)
}
fn at([x, y, w, h]: [f32; 4]) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: u(x),
        top: u(y),
        width: u(w),
        height: u(h),
        align_items: AlignItems::Center,
        ..default()
    }
}
fn label(font: &Handle<Font>, value: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont {
            font: FontSource::Handle(font.clone()),
            font_size: FontSize::VMin(size / 6.48),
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
            border: UiRect::all(u(1.)),
            ..at(rect)
        },
        BorderColor::all(EDGE),
        BackgroundColor(TILE),
    ))
    .with_children(|tile| {
        if let Action::Cell(i) = action {
            tile.spawn((
                Icon(Some(i)),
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
                Action::Lock => {
                    name.insert(Caption::Lock);
                }
                Action::Cycle => {
                    name.insert(Caption::Dose);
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
            Node {
                width: u(1024.),
                height: u(610.),
                flex_shrink: 0.,
                border: UiRect::all(u(1.5)),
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
            caption(ui, f, [193., 0., 165., 62.], Caption::Usage, 18., MUTED);
            caption(ui, f, [368., 0., 310., 62.], Caption::Balance, 19., GOLD);
            button(ui, f, [711., 13., 146., 36.], Action::Sort, "Z   一键整理");
            ui.spawn(at([897., 0., 115., 62.]))
                .with_child(label(f, "Esc  合卷", 17., MUTED));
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
    ui.spawn((at([0., 0., 476., 149.]), BackgroundColor(TILE)));
    ui.spawn((
        Node {
            border: UiRect::all(u(1.)),
            ..at([16., 16., 88., 88.])
        },
        BorderColor::all(EDGE),
        BackgroundColor(INK),
    ));
    ui.spawn((Icon(None), at([19., 19., 82., 82.]), ImageNode::default()));
    caption(ui, f, [125., 11., 320., 35.], Caption::Title, 24., GOLD);
    caption(ui, f, [125., 48., 320., 27.], Caption::Type, 17., JADE);
    caption(ui, f, [125., 76., 320., 26.], Caption::Quantity, 17., PAPER);
    caption(ui, f, [18., 110., 440., 29.], Caption::Note, 17., PAPER);
    button(
        ui,
        f,
        [0., 162., 234., 40.],
        Action::Equip,
        "Enter   设为快捷药品",
    );
    button(ui, f, [242., 162., 234., 40.], Action::Lock, "");
    ui.spawn((at([0., 224., 476., 1.]), BackgroundColor(EDGE)));
    ui.spawn(at([0., 236., 230., 34.]))
        .with_child(label(f, "随 身 药 品", 20., GOLD));
    ui.spawn(at([313., 236., 162., 34.]))
        .with_child(label(f, "共用 3 秒冷却", 17., MUTED));
    button(ui, f, [0., 279., 476., 42.], Action::Cycle, "");
    caption(ui, f, [0., 329., 476., 30.], Caption::Effect, 17., JADE);
    ui.spawn(at([0., 363., 476., 30.])).with_child(label(
        f,
        "气血低于选定比例时自动服药",
        17.,
        MUTED,
    ));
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
    button(ui, f, [0., 401., 475., 42.], Action::Reset, "R   全部开启");
}

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, draw);
}

fn description(item: Item, stats: &crate::progression::Stats) -> String {
    if let Some(price) = item.sell_price() {
        return format!("普通杂物    行商收购价  {price} 金币 / 件");
    }
    match item {
        Item::Sand => "鸣铁铺强化破晓所需的矿砂，无法在店里购买。".to_owned(),
        Item::RareGear => "稀有护具，每件单独占用一格。".to_owned(),
        Item::Quest => "随商队货物留下的凭证，无法出售。".to_owned(),
        _ => format!(
            "恢复 {} 点气血    与其他气血道具共用冷却",
            item.recovery(stats.max_life, stats.healing)
        ),
    }
}

fn draw(
    settings: Res<crate::settings::Settings>,
    panels: Res<Panels>,
    state: Res<Selection>,
    local: Single<(&Bag, &Progress), With<LocalPlayer>>,
    art: Res<icons::Icons>,
    mut sheet: Single<&mut Node, With<Sheet>>,
    mut pages: Query<(&Page, &mut Node), Without<Sheet>>,
    mut controls: Query<(
        &Action,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut captions: Query<(&Caption, &mut Text)>,
    mut icons: Query<(&Icon, &mut ImageNode)>,
) {
    let opened = panels.bag_open();
    let visible = |yes| if yes { Display::Flex } else { Display::None };
    if sheet.display != visible(opened) {
        sheet.display = visible(opened);
    }
    if !opened {
        return;
    }
    for (page, mut node) in &mut pages {
        let display = visible(page.0 == state.filtering);
        if node.display != display {
            node.display = display;
        }
    }
    let (bag, progress) = *local;
    let stats = progress.stats();
    let mut occupied = state.visible(bag);
    let slots: [Option<Stack>; CAPACITY] = std::array::from_fn(|_| occupied.next());
    let selected = slots[state.cell];
    let item = selected.map(|s| s.item);
    let locked = item.is_some_and(|i| bag.locked.contains(&i));
    let medicine = item.is_some_and(|i| i.category() == Category::Consumable);
    for (action, hover, mut surface, mut edge) in &mut controls {
        let (lit, focus, disabled) = match *action {
            Action::Category(i) => (i == state.tab, false, false),
            Action::Filters(active) => (state.filtering == active, false, false),
            Action::Cell(i) => (false, state.cell == i && !state.filtering, false),
            Action::Auto(t) => (bag.auto == t, false, false),
            Action::Toggle(i) => (rule_enabled(bag, i), state.rule == i, false),
            Action::Equip => (item == Some(bag.quick), false, !medicine),
            Action::Lock => (locked, false, item.is_none()),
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
    for (icon, mut image) in &mut icons {
        let entry = match icon.0 {
            Some(i) => slots[i].map(|s| s.item),
            None => item,
        };
        let tint = if entry.is_none() && icon.0.is_some() {
            Color::NONE
        } else {
            Color::WHITE
        };
        if image.color != tint {
            image.color = tint;
        }
        if tint != Color::NONE && image.image != art.0[&entry] {
            image.image = art.0[&entry].clone();
        }
    }
    for (caption, mut text) in &mut captions {
        let value = match *caption {
            Caption::Usage => format!("已用   {} / {CAPACITY} 格", bag.slots.len()),
            Caption::Balance => format!("金币    {}", bag.gold),
            Caption::Title => item.map_or("空格位", Item::name).to_owned(),
            Caption::Type => item.map_or_else(
                || "行囊尚有余地".to_owned(),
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
                    format!("{kind}   ·   {quality}   ·   {filter}")
                },
            ),
            Caption::Quantity => selected.map_or_else(
                || format!("剩余 {} 格", CAPACITY - bag.slots.len()),
                |s| {
                    format!(
                        "本格  {} / {}     合计  {}",
                        s.count,
                        s.item.limit(),
                        bag.count(s.item)
                    )
                },
            ),
            Caption::Note => item.map_or_else(
                || "选择左侧物品查看详情，或切换到自动拾取。".to_owned(),
                |i| description(i, &stats),
            ),
            Caption::Lock => if locked {
                "L   解锁同类物品"
            } else {
                "L   锁定同类物品"
            }
            .to_owned(),
            Caption::Dose => format!(
                "{}   切换        {}   ×  {}",
                settings.key_label(8),
                bag.quick.name(),
                bag.count(bag.quick)
            ),
            Caption::Effect => {
                let status = if bag.count(bag.quick) == 0 {
                    "缺药"
                } else if bag.medicine_cd > 0 {
                    "冷却中"
                } else {
                    "可用"
                };
                format!(
                    "恢复 {} 点气血     ·     {status}",
                    bag.quick.recovery(stats.max_life, stats.healing)
                )
            }
            Caption::Count(i) => slots[i].map_or_else(String::new, |s| s.count.to_string()),
            Caption::Focus => {
                if state.rule >= 7 {
                    let i = ITEMS[state.rule - 7];
                    let behavior = if bag.filter.allows(i) {
                        "自动拾取"
                    } else {
                        "留在地上"
                    };
                    format!("{}    ·    {behavior}", i.name())
                } else {
                    let allowed = ITEMS.iter().filter(|&&i| bag.filter.allows(i)).count();
                    format!("已开启自动拾取的物品    {allowed} / {}", ITEMS.len())
                }
            }
            Caption::Keys => if state.filtering {
                "方向键  选择规则        Enter  开关        Tab  返回物品与用药"
            } else {
                "1–5  分类        方向键  选格        Tab  自动拾取        A  调整自动服药比例"
            }
            .to_owned(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}
