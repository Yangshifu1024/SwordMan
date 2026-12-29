//! Six online workspaces. Each hit target retains the action that was actually
//! drawn, so an incoming roster reorder can never redirect a click to another name.
use super::*;
use crate::inventory::Item;
use bevy::ui::FocusPolicy;
use game_core::{community::Action as Dir, economy::Action as Order};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Field {
    Name,
    Notice,
    Quantity,
    Price,
    Buyout,
}
#[derive(Default)]
pub(super) struct State {
    pub mode: usize,
    pub name: String,
    notice: String,
    pub focus: Option<Field>,
    page: usize,
    pub(super) confirm: Option<(String, Social)>,
    pub(super) hint: String,
    opened_at: u64,
}
impl State {
    pub fn field<'a>(&'a mut self, f: &'a mut market::Form) -> &'a mut String {
        match self.focus {
            Some(Field::Notice) => &mut self.notice,
            Some(Field::Quantity) => &mut f.quantity,
            Some(Field::Price) => &mut f.price,
            Some(Field::Buyout) => &mut f.buyout,
            _ => &mut self.name,
        }
    }
}
#[derive(Clone)]
pub(super) enum Click {
    Tab(usize),
    Mode(usize),
    Page(usize),
    Close,
    Back,
    Confirm,
    Edit(Field),
    Chat(usize, String),
    Send(Social),
    Ask(String, Social),
    Answer(u64, bool),
    Choose(Item),
    Lot(u64, u64),
    Set(Field, u64),
}
use Click::*;
impl Hall {
    pub(super) fn open_panel(&mut self, i: usize, n: &mut Network) {
        self.select(i);
        self.team = i == 0;
        self.hub.opened_at = n.social.serial;
        self.open = true;
        self.context = None;
        if i == 4 {
            n.operations.push(Operation::Social(Social::Browse(0)));
        }
    }
    pub(super) fn form_filter(&mut self) {
        if self.chat() || self.hub.focus.is_none() {
            return;
        }
        let limit = match self.hub.focus {
            Some(Field::Notice) => 20,
            Some(Field::Name) => 8,
            Some(Field::Quantity) => 3,
            _ => 10,
        };
        let numeric = matches!(
            self.hub.focus,
            Some(Field::Quantity | Field::Price | Field::Buyout)
        );
        let value = self.field();
        if numeric && (value.len() > limit || !value.bytes().all(|b| b.is_ascii_digit())) {
            value.clear();
            self.hub.hint = format!("请输入不超过 {limit} 位的正整数");
            return;
        }
        if let Some((end, _)) = value.char_indices().nth(limit) {
            value.truncate(end);
        }
        if !value.is_empty() {
            self.hub.hint.clear();
        }
    }
    pub(super) fn back(&mut self) {
        if self.hub.confirm.take().is_none() && self.hub.focus.take().is_none() {
            self.close();
        }
        self.preedit.clear();
        self.composing = false;
    }
    fn send(&mut self, op: Social, net: &mut Network) {
        if let Social::Market(nonce, _) = &op {
            if *nonce != net.social.nonce {
                self.hub.hint = "交易已更新，请重新选择".into();
                return;
            }
            self.form = default();
            self.hub.mode = 0;
        }
        if matches!(op, Social::Raid | Social::Host(true) | Social::Warp(_)) {
            self.close();
        }
        net.operations.push(Operation::Social(op));
    }
    pub(super) fn click(&mut self, c: Click, net: &mut Network) {
        self.preedit.clear();
        self.composing = false;
        self.hub.focus = None;
        self.hub.hint.clear();
        if let Send(Social::Invite(name) | Social::Directory(_, name))
        | Ask(_, Social::Directory(_, name)) = &c
            && name.trim().is_empty()
        {
            self.hub.hint = "请先填写内容".into();
            return;
        }
        match c {
            Tab(i) => self.open_panel(i, net),
            Close => self.close(),
            Back => self.back(),
            Mode(i) => {
                self.hub.mode = i;
                self.hub.page = 0;
                self.form = default();
                if self.tab == 4 && i == 0 {
                    self.send(Social::Browse(0), net)
                }
            }
            Page(i) => self.hub.page = i,
            Edit(f) => self.hub.focus = Some(f),
            Chat(channel, name) => {
                self.address(channel, name);
            }
            Answer(id, accept) => {
                if net.social.invite.as_ref().is_some_and(|i| i.0 == id) {
                    self.send(
                        if accept {
                            Social::Accept
                        } else {
                            Social::Reject
                        },
                        net,
                    )
                } else {
                    self.hub.hint = "邀请已变化，请重新确认".into();
                }
            }
            Send(op) => self.send(op, net),
            Ask(label, op) => {
                self.hub.confirm = Some((label, op));
            }
            Confirm => {
                if let Some((_, op)) = self.hub.confirm.take() {
                    self.hub.name.clear();
                    self.send(op, net)
                }
            }
            Choose(item) => {
                self.form.item = Some(item);
                self.form.quantity = "1".into();
                self.form.price.clear();
                self.form.buyout.clear();
            }
            Lot(id, price) => {
                self.form.selected = Some(id);
                self.form.price = price.to_string();
            }
            Set(f, v) => {
                self.hub.focus = Some(f);
                *self.field() = v.to_string();
                self.hub.focus = None;
            }
        }
    }

    pub(super) fn hub_enter_action(
        &self,
        s: &Community,
        bag: Option<&Bag>,
        v: &Visit,
        hero: Option<&Hero>,
        level: u16,
        from_price_field: bool,
    ) -> Option<Click> {
        if self.hub.confirm.is_some() {
            return Some(Confirm);
        }
        match self.tab {
            0 if self.hub.mode == 0 => {
                if let Some((token, _, false)) = s.proposal {
                    Some(Send(Social::Ready(token, true)))
                } else if let Some((id, _)) = &s.invite {
                    Some(Answer(*id, true))
                } else if s.party.first().is_none_or(|m| m.1 == s.name)
                    && s.party.len() < 4
                    && !self.hub.name.trim().is_empty()
                {
                    Some(Send(Social::Invite(self.hub.name.trim().into())))
                } else {
                    None
                }
            }
            1 => {
                let target = self.hub.name.trim();
                (!target.is_empty()).then(|| Send(Social::Directory(Dir::Request, target.into())))
            }
            2 => {
                let r = &s.roster;
                if r.guild.is_empty() {
                    let name = self.hub.name.trim();
                    if name.is_empty() {
                        None
                    } else if self.hub.mode == 1 {
                        Some(Ask(
                            format!("确定要创建公会「{name}」吗？"),
                            Social::Directory(Dir::Found, name.into()),
                        ))
                    } else {
                        Some(Send(Social::Directory(Dir::Apply, name.into())))
                    }
                } else if self.hub.mode == 2 {
                    let role = r
                        .members
                        .iter()
                        .find(|m| m.0 == s.name)
                        .map_or("", |m| m.1.as_str());
                    let owner = role.starts_with("会长");
                    let manage = owner || role.starts_with("管理");
                    if owner && self.hub.name == r.guild {
                        Some(Ask(
                            format!("确定要解散公会「{}」吗？", r.guild),
                            Social::Directory(Dir::Disband, r.guild.clone()),
                        ))
                    } else if manage && !self.hub.notice.trim().is_empty() {
                        Some(Send(Social::Directory(
                            Dir::Notice,
                            self.hub.notice.trim().into(),
                        )))
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            3 => {
                if s.run.as_ref().is_some_and(|r| r.raid) {
                    Some(Close)
                } else if let Some(hero) = hero
                    && level >= 200
                    && v.in_town()
                    && hero.grounded
                    && hero.combat.life > 0
                    && !s.hosting
                {
                    Some(Ask(
                        format!("进入 {} 线风雷原，挑战天衡执令使？", s.line),
                        Social::Raid,
                    ))
                } else {
                    None
                }
            }
            4 if v.in_town() && !s.hosting => {
                if self.hub.mode == 0 {
                    let mut lines = s.market.lines();
                    lines.next();
                    let lot = lines
                        .filter_map(market::Listing::parse)
                        .take(3)
                        .find(|l| Some(l.id) == self.form.selected)?;
                    if lot.kind == "我的" {
                        return Some(Ask(
                            format!("确认撤回 {}？", lot.goods),
                            Social::Market(s.nonce, Order::Cancel(lot.id)),
                        ));
                    }
                    let valid_bid = (lot.kind == "拍卖")
                        .then(|| market::amount(&self.form.price))
                        .flatten()
                        .filter(|&bid| bid >= lot.price && (lot.buyout == 0 || bid < lot.buyout));
                    if from_price_field && let Some(bid) = valid_bid {
                        Some(Ask(
                            format!("为 {} 出价 {bid} 金？", lot.goods),
                            Social::Market(s.nonce, Order::Bid(lot.id, bid)),
                        ))
                    } else if lot.buyout > 0 {
                        Some(Ask(
                            format!("支付 {} 金买下 {}？", lot.buyout, lot.goods),
                            Social::Market(s.nonce, Order::Buy(lot.id)),
                        ))
                    } else {
                        valid_bid.map(|bid| {
                            Ask(
                                format!("为 {} 出价 {bid} 金？", lot.goods),
                                Social::Market(s.nonce, Order::Bid(lot.id, bid)),
                            )
                        })
                    }
                } else {
                    let bag = bag?;
                    let direct = self.hub.mode == 2;
                    let item = self
                        .form
                        .item
                        .filter(|i| bag.count(*i) > 0 && !bag.locked.contains(i))?;
                    let op = self
                        .form
                        .offer(direct.then_some(&self.hub.name), bag.count(item))?;
                    let detail = if direct {
                        format!("面交给 {} · 60 秒内买断", self.hub.name)
                    } else {
                        format!(
                            "拍卖 24 小时 · 一口价 {}",
                            if self.form.buyout.is_empty() {
                                "未设"
                            } else {
                                &self.form.buyout
                            }
                        )
                    };
                    Some(Ask(
                        format!(
                            "{detail}\n{} × {}    总价 {} 金",
                            item.name(),
                            self.form.quantity,
                            self.form.price
                        ),
                        Social::Market(s.nonce, op),
                    ))
                }
            }
            5 => {
                if s.hosting {
                    Some(Send(Social::Host(false)))
                } else if let (Some(bag), Some(hero), crate::scene::Scene::Field(r)) =
                    (bag, hero, v.scene)
                    && s.remaining > 0
                    && hero.combat.life > 0
                {
                    Some(Ask(
                        format!(
                            "在{}开启自动巡猎？\n{} × {}，补药可能花费金币。\n断线后自动停止。",
                            r.name(),
                            bag.quick.name(),
                            bag.count(bag.quick)
                        ),
                        Social::Host(true),
                    ))
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
#[derive(Component)]
pub(super) struct Frame;
#[derive(Component)]
pub(super) struct Backplate;
#[derive(Component)]
pub(super) struct TabIcon;
#[derive(Component)]
pub(super) struct Cell {
    index: usize,
    pub action: Option<Click>,
}
const W: f32 = 700.;
const H: f32 = 480.;
const MAX: usize = 64;
const GOLD: u32 = 0xffdb98;
const PAPER: u32 = 0xe5efe7;
const MUTED: u32 = 0x9dbbb9;
const JADE: u32 = 0x70e0ba;
const DARK: u32 = 0x0d2831;
const PANEL: u32 = 0x143740;
const ACTIVE: u32 = 0x146961;
const RED: u32 = 0x853e38;
fn color(n: u32) -> Color {
    Color::srgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub(super) fn setup(
    mut cmd: Commands,
    ink: Res<crate::hud::Ink>,
    mut images: ResMut<Assets<Image>>,
) {
    cmd.spawn((
        Backplate,
        GlobalZIndex(29),
        Visibility::Hidden,
        FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgba_u8(1, 13, 22, 155)),
    ));
    cmd.spawn((
        Frame,
        RelativeCursorPosition::default(),
        GlobalZIndex(30),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: px(W),
            height: px(H),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(9)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(color(0x081e27)),
        BorderColor::all(color(0xa68652)),
    ))
    .with_children(|p| {
        for (x, y, w, height) in [(18, 54, 662, 1), (160, 64, 1, 350), (18, 424, 662, 1)] {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(x),
                    top: px(y),
                    width: px(w),
                    height: px(height),
                    ..default()
                },
                BackgroundColor(color(0x29434a)),
                FocusPolicy::Pass,
                TabIcon,
            ));
        }
        for index in 0..MAX {
            p.spawn((
                Cell {
                    index,
                    action: None,
                },
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(px(4)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor::default(),
            ))
            .with_child((
                Text::default(),
                TextLayout::no_wrap(),
                TextFont::from_font_size(15.).with_font(ink.body.clone()),
                TextColor::default(),
                FocusPolicy::Pass,
            ));
        }
        for i in 0..6 {
            p.spawn((
                TabIcon,
                ImageNode::new(images.add(crate::hud::online_icon(i))),
                FocusPolicy::Pass,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(25 + 98 * i),
                    top: px(17),
                    width: px(26),
                    height: px(26),
                    ..default()
                },
            ));
        }
    });
}

struct Piece {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    fg: u32,
    bg: u32,
    size: f32,
    label: String,
    action: Option<Click>,
}
#[derive(Default)]
struct PageView(Vec<Piece>);
impl PageView {
    fn line(&mut self, x: i32, y: i32, w: i32, label: impl Into<String>, fg: u32) {
        self.0.push(Piece {
            x,
            y,
            w,
            h: 32,
            fg,
            bg: 0,
            size: 15.,
            label: label.into(),
            action: None,
        });
    }
    fn title(&mut self, x: i32, y: i32, w: i32, label: impl Into<String>) {
        self.line(x, y, w, label, GOLD);
        self.0.last_mut().unwrap().size = 20.;
    }
    fn button(&mut self, x: i32, y: i32, w: i32, label: impl Into<String>, action: Click) {
        self.0.push(Piece {
            x,
            y,
            w,
            h: 32,
            fg: PAPER,
            bg: PANEL,
            size: 15.,
            label: label.into(),
            action: Some(action),
        });
    }
    fn accent(&mut self, bg: u32) {
        let last = self.0.last_mut().unwrap();
        last.bg = bg;
        last.fg = GOLD;
    }
    fn bar(&mut self, x: i32, y: i32, w: i32, ratio: f32) {
        self.line(x, y, w, "", MUTED);
        let r = self.0.last_mut().unwrap();
        r.h = 6;
        r.bg = PANEL;
        let n = (w as f32 * ratio.clamp(0., 1.)) as i32;
        if n > 0 {
            self.line(x, y, n, "", JADE);
            let r = self.0.last_mut().unwrap();
            r.h = 6;
            r.bg = 0x41b797;
        }
    }
    fn field(&mut self, rect: [i32; 3], f: Field, value: &str, h: &Hall, placeholder: &str) {
        let [x, y, w] = rect;
        let active = h.hub.focus == Some(f);
        let shown = if active {
            format!("{}{}│", value, h.preedit)
        } else if value.is_empty() {
            placeholder.into()
        } else {
            value.into()
        };
        self.button(x, y, w, tail(&shown, ((w - 12) / 15) as usize), Edit(f));
        let r = self.0.last_mut().unwrap();
        r.bg = if active { 0x205651 } else { DARK };
        r.fg = if active {
            GOLD
        } else if value.is_empty() {
            MUTED
        } else {
            PAPER
        };
    }
    fn modes(&mut self, h: &Hall, labels: &[&str]) {
        for (i, label) in labels.iter().enumerate() {
            self.button(18, 108 + 42 * i as i32, 132, *label, Mode(i));
            if h.hub.mode == i {
                self.accent(ACTIVE)
            }
        }
    }
    fn pager(&mut self, requested: usize, len: usize, per: usize) -> usize {
        let pages = len.div_ceil(per).max(1);
        let page = requested.min(pages - 1);
        if pages > 1 {
            if page > 0 {
                self.button(18, 350, 62, "上页", Page(page - 1));
            }
            if page + 1 < pages {
                self.button(88, 350, 62, "下页", Page(page + 1));
            }
            self.line(
                25,
                388,
                125,
                format!("第 {} / {} 页", page + 1, pages),
                MUTED,
            );
        }
        page * per
    }
    fn header(&mut self, h: &Hall, s: &Community) {
        for (i, label) in TABS.iter().enumerate() {
            self.button(18 + i as i32 * 98, 14, 92, *label, Tab(i));
            if i == h.tab {
                self.accent(ACTIVE)
            }
        }
        self.button(614, 14, 66, "关闭", Close);
        self.line(18, 62, 140, format!("青墨镇一区 · {}线", s.line), GOLD);
        let msg = s
            .messages
            .iter()
            .rev()
            .take(s.serial.saturating_sub(h.hub.opened_at) as usize)
            .find(|line| !line.starts_with('〔'))
            .map_or("Enter 确认   ·   Esc 返回", String::as_str);
        self.line(
            18,
            432,
            662,
            tail(
                if h.hub.hint.is_empty() {
                    msg
                } else {
                    &h.hub.hint
                },
                42,
            ),
            MUTED,
        );
    }
}

type Element<'a> = (
    &'a mut Cell,
    &'a mut Node,
    &'a RelativeCursorPosition,
    &'a mut BackgroundColor,
    &'a Children,
);
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn draw(
    mut icons: Query<&mut Visibility, With<TabIcon>>,
    mut backdrop: Single<&mut Visibility, (With<Backplate>, Without<TabIcon>)>,
    h: Res<Hall>,
    net: Res<Network>,
    window: Single<&Window>,
    frame: Single<(&mut Node, &mut UiTransform), With<Frame>>,
    mut cells: Query<Element, Without<Frame>>,
    mut texts: Query<(&mut Text, &mut TextColor, &mut TextFont), Without<Label>>,
    player: Single<(&Character, &Bag, &Visit, &Hero, &Progress, &Quests), With<LocalPlayer>>,
    (travel, arenas): (Res<crate::waypoints::Travel>, Res<crate::scene::Arenas>),
    names: Query<(&Label, &Text)>,
    peers: Query<&Other>,
) {
    let (root, transform) = frame.into_inner();
    let (mut root, mut transform) = (root, transform);
    let show = h.open && !h.chat() && net.epoch != 0 && net.social.line != 0;
    backdrop.set_if_neq(if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if !show {
        root.display = Display::None;
        return;
    }
    let size = window.resolution.size();
    let (width, height) = if h.hub.confirm.is_some() {
        (580., 286.)
    } else {
        (W, H)
    };
    root.width = px(width);
    root.height = px(height);
    transform.scale = Vec2::splat(
        ((size.x - 16.) / width)
            .min((size.y - 16.) / height)
            .clamp(0.001, crate::hud::scale(size).max(1.)),
    );
    root.display = Display::Flex;
    root.left = px((size.x - width) * 0.5);
    root.top = px((size.y - height) * 0.5);
    let (actor, bag, v, hero, p, quests) = *player;
    let s = &net.social;
    let mut view = PageView::default();
    for mut icon in &mut icons {
        icon.set_if_neq(if h.hub.confirm.is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if let Some((message, _)) = &h.hub.confirm {
        view.title(30, 22, 514, format!("{}   ·   确认操作", TABS[h.tab]));
        for (i, line) in message.lines().take(4).enumerate() {
            view.line(30, 68 + 34 * i as i32, 520, line, PAPER);
        }
        view.button(30, 222, 244, "返回修改   Esc", Back);
        view.accent(ACTIVE);
        view.button(302, 222, 244, "确认执行   Enter", Confirm);
        view.accent(RED);
    } else {
        view.header(&h, s);
        match h.tab {
            0 => {
                let mut nearby = Vec::new();
                if h.hub.mode == 1 {
                    nearby.extend(names.iter().filter_map(|(l, t)| {
                        let other = peers.get(l.0).ok()?;
                        Some((
                            t.0.clone(),
                            other.progress.level,
                            hero.feet(1.).distance(other.hero.feet(1.)),
                        ))
                    }));
                    nearby.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
                }
                let local_pos = v.position(hero);
                let mates = net.party_mates();
                let caller = WarpCaller {
                    line: net.line(),
                    scene: v.scene,
                    pos: local_pos,
                    hero,
                    level: p.level,
                    north_open: quests.north_open(),
                    combat: travel.combat,
                    in_boss_fight: crate::recall::in_boss_fight(hero, arenas.get(v.scene)),
                };
                view.team(&h, s, &nearby, v.in_town(), |who| {
                    if who == s.name {
                        return Some(social::TeamInfo {
                            id: actor.id.0,
                            level: p.level,
                            ratio: hero.combat.life as f32 / p.stats().max_life.max(1) as f32,
                            detail: String::new(),
                            can_warp: false,
                        });
                    }
                    let mate = mates.iter().find(|m| m.name.as_ref() == who)?;
                    let detail = dock::mate_location(mate, net.line(), v.scene, local_pos);
                    let can_warp = mate.can_warp_from(caller);
                    Some(social::TeamInfo {
                        id: mate.id,
                        level: mate.level,
                        ratio: mate.life as f32 / mate.max_life.max(1) as f32,
                        detail,
                        can_warp,
                    })
                });
            }
            1 => view.friends(&h, s),
            2 => view.guild(&h, s),
            3 => view.raid(s, p.level, v.in_town(), hero),
            4 => view.market(&h, s, bag, v.in_town()),
            _ => view.host(s, bag, v, hero),
        }
    }
    debug_assert!(view.0.len() <= MAX);
    for (mut cell, mut node, rel, mut bg, children) in &mut cells {
        let Some(c) = view.0.get_mut(cell.index) else {
            node.display = Display::None;
            cell.action = None;
            continue;
        };
        node.display = Display::Flex;
        node.left = px(c.x);
        node.top = px(c.y);
        node.width = px(c.w);
        node.height = px(c.h);
        node.padding.left = px(if matches!(c.action, Some(Tab(_))) && c.y == 14 {
            26
        } else {
            0
        });
        node.justify_content = if c.action.is_some() {
            JustifyContent::Center
        } else {
            JustifyContent::Start
        };
        bg.0 = if c.action.is_some() && rel.cursor_over {
            color(if c.bg == RED { 0xae4a39 } else { 0x297c77 })
        } else if c.bg == 0 {
            Color::NONE
        } else {
            color(c.bg)
        };
        cell.action = c.action.take();
        if let Ok((mut text, mut fg, mut font)) = texts.get_mut(children[0]) {
            if text.0 != c.label {
                text.0 = std::mem::take(&mut c.label);
            }
            fg.set_if_neq(TextColor(color(c.fg)));
            if font.font_size != bevy::text::FontSize::Px(c.size) {
                font.font_size = bevy::text::FontSize::Px(c.size);
            }
        }
    }
}

#[path = "hub/activities.rs"]
mod activities;
#[path = "hub/social.rs"]
mod social;
#[cfg(test)]
#[path = "hub/tests.rs"]
mod tests;
#[path = "hub/trade.rs"]
mod trade;
