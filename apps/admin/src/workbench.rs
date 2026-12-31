use super::*;
const GROUPS: &[(&str, &[usize])] = &[
    ("工作台", &[1, 0]),
    ("玩家管理", &[2, 3, 4, 10, 11]),
    ("世界与运营", &[5, 6, 7]),
    ("系统与安全", &[8, 9, 12]),
];
const DESC: [&str; 13] = [
    "管理本机与 SSH 连接，私钥和证书仅保存路径。",
    "实时概况、近期操作与最新注册。",
    "管理账号、登录权限与处罚。",
    "按角色或账号查找，选择行内操作调整角色。",
    "查看已连接角色，直接发起单人操作。",
    "选择分线与场景，点击标记查看实时位置和气血。",
    "查看可用资产与最近 500 条经济事件。",
    "管理投递、活动和按角色发放的奖励。",
    "点击指标查看 P95 历史趋势。",
    "查询操作编号、执行结果及管理连接。",
    "查看限制范围与有效期限。",
    "恢复近 30 天删除的角色，保留原领取记录。",
    "全服设置和维护操作需要核对服务器名称。",
];
#[derive(Clone)]
pub(super) struct PageState {
    pub page: u32,
    pub filter: u8,
    pub query: String,
    pub sort: String,
    pub desc: bool,
    pub width: f32,
}
impl Default for PageState {
    fn default() -> Self {
        Self {
            page: 0,
            filter: 0,
            query: String::new(),
            sort: String::new(),
            desc: false,
            width: 112.,
        }
    }
}
pub(super) struct Desk {
    pub pages: [PageState; 13],
    pub facets: [Option<(String, String)>; 13],
    pub sizes: [usize; 13],
    pub scroll: [ScrollHandle; 13],
    pub query: String,
    pub global: Field,
    pub accounts: Vec<Value>,
    pub roles: Vec<Value>,
    pub history: Vec<Value>,
    pub recent: Vec<Value>,
    pub tasks: Value,
    pub root: FocusHandle,
    pub tab_scroll: ScrollHandle,
    pub editing: Option<String>,
    pub loaded: Option<chrono::DateTime<chrono::Utc>>,
    pub requested: Option<Value>,
    pub committing: bool,
    pub raw: bool,
    pub audience: usize,
    pub conditions: Vec<Field>,
    pub stop: Option<u64>,
}
impl Desk {
    pub fn new(w: &mut Window, cx: &mut App) -> Self {
        Self {
            pages: Default::default(),
            facets: Default::default(),
            sizes: [10; 13],
            scroll: Default::default(),
            query: String::new(),
            global: field("账号、角色或功能名称", "", w, cx),
            accounts: vec![],
            roles: vec![],
            history: vec![],
            recent: vec![],
            tasks: Value::Null,
            root: cx.focus_handle(),
            tab_scroll: ScrollHandle::new(),
            editing: None,
            loaded: None,
            requested: None,
            committing: false,
            raw: false,
            audience: 0,
            conditions: vec![],
            stop: None,
        }
    }
}
pub(super) fn panel(cx: &App) -> Div {
    v_flex()
        .bg(cx.theme().background)
        .border_1()
        .border_color(cx.theme().border)
        .rounded_lg()
        .flex_none()
}
pub(super) fn accent(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        rgb(0x69d5ba).into()
    } else {
        rgb(0x087967).into()
    }
}
pub(super) fn link(
    cx: &mut Context<Console>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    cb: impl Fn(&mut Console, &mut Window, &mut Context<Console>) + 'static,
) -> Stateful<Div> {
    let fg = accent(cx);
    button(cx, id, label, false, cb)
        .bg(transparent_black())
        .text_color(fg)
        .px_2()
        .py_1()
}
fn ico(n: usize) -> Svg {
    svg()
        .text_color(rgb(0xc6e6e4))
        .path(format!("nav-{n}"))
        .size(px(17.))
}
impl Console {
    pub(super) fn reload(&mut self, cx: &App) {
        self.view += 1;
        self.waiting = false;
        self.selected = Value::Null;
        self.last_history = None;
        self.query(cx)
    }
    pub(super) fn jump(&mut self, n: usize, q: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.close_dialog();
        if n == 9 {
            self.connections = false;
        }
        self.visit(n, w, cx);
        if self.tab != n {
            return;
        }
        set(&self.search, q, w, cx);
        self.desk.query = q.into();
        self.page = 0;
        self.filter = 0;
        self.desk.facets[n] = None;
        self.desk.scroll[n] = ScrollHandle::new();
        self.reload(cx)
    }
    pub(super) fn lookup(&mut self, cx: &App) {
        let q = value(&self.desk.global, cx).trim().to_string();
        self.view += 1;
        self.waiting = false;
        self.desk.roles.clear();
        self.desk.accounts.clear();
        if self.online && !q.is_empty() {
            for (i, key) in ["accounts-found", "roles-found"].into_iter().enumerate() {
                self.send(json!({"op":"overview","_route":key,"data":{"tab":i,"q":q}}))
            }
        }
    }
    fn open_search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog_open() {
            return;
        }
        self.show_detail("全局搜索", json!({}));
        self.lookup(cx);
        let input = self.desk.global.clone();
        w.on_next_frame(move |w, cx| input.update(cx, |s, cx| s.focus(w, cx)))
    }
    pub(super) fn search_body(&self, cx: &mut Context<Self>) -> Div {
        let q = value(&self.desk.global, cx).trim().to_owned();
        let mut out = v_flex().gap_2().child(
            h_flex()
                .gap_2()
                .child(div().flex_1().child(Input::new(&self.desk.global)))
                .child(button(cx, "search-all", "查找", true, |this, _, cx| {
                    this.lookup(cx)
                })),
        );
        for (n, name) in PAGES.iter().enumerate() {
            let matched = actions(n).iter().find(|(label, _)| label.contains(&q));
            if name.contains(&q) || matched.is_some() {
                let label = if q.is_empty() {
                    name.to_string()
                } else {
                    format!("{}　{}", name, matched.map(|x| x.0).unwrap_or(""))
                };
                out = out.child(button(cx, ("goto", n), label, false, move |this, w, cx| {
                    this.close_dialog();
                    this.visit(n, w, cx)
                }));
            }
        }
        for (n, rows, k) in [
            (2, &self.desk.accounts, "username"),
            (3, &self.desk.roles, "name"),
        ] {
            for (i, row) in rows.iter().enumerate() {
                let name = text(&row[k]);
                out = out.child(button(
                    cx,
                    ("hit", n * 100 + i),
                    format!("{}　{}　#{}", PAGES[n], name, row_id(row)),
                    false,
                    move |this, w, cx| this.jump(n, &name, w, cx),
                ));
            }
        }
        out.child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("按回车查询账号与角色，每组最多显示 10 条。"),
        )
    }
    fn nav(&self, small: bool, cx: &mut Context<Self>) -> Div {
        let mut menu = v_flex().gap_1().p_2();
        for &(name, pages) in GROUPS {
            menu = menu.child(
                div()
                    .px_3()
                    .pt_3()
                    .pb_1()
                    .text_xs()
                    .text_color(rgb(0x99babb))
                    .child(if small { "" } else { name }),
            );
            for &n in pages {
                let active = self.tab == n;
                let mut row = h_flex()
                    .id(("nav", n))
                    .gap_3()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .bg(if active {
                        rgb(0x12675f).into()
                    } else {
                        transparent_black()
                    })
                    .text_color(if active { rgb(0xffffff) } else { rgb(0xd4e4e5) })
                    .hover(|s| s.bg(rgb(0x20504e)))
                    .child(ico(n))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.visit(n, w, cx);
                        cx.notify()
                    }));
                if !small {
                    row = row.child(PAGES[n]);
                    if n == 4 && !self.counts.is_null() {
                        row = row
                            .child(div().flex_1())
                            .child(div().text_xs().child(text(&self.counts[2])))
                    }
                }
                menu = menu.child(row);
            }
        }
        v_flex().flex_none().h_full().w(px(if small{60.}else{194.})).bg(rgb(0x102b30)).text_color(rgb(0xffffff))
.child(h_flex().gap_3().px_3().h(px(72.)).flex_none().child(icons::logo().size(px(36.)).flex_none()).when(!small,|d|d.child(v_flex().child(div().text_xl().font_weight(FontWeight::BOLD).child("青墨行")).child(div().text_xs().text_color(rgb(0x9ec4c5)).child("管 理 中 心")))))
.child(div().id("navigation").flex_1().min_h_0().overflow_y_scroll().child(menu))
.child(div().p_2().child(button(cx,"guide",if small{"?"}else{"使用指南"},false,|this,_,_|this.show_detail("使用指南",json!({"查找":"Ctrl / Cmd + K 搜索账号、角色和功能。","操作":"单击选中，双击查看详情，右键打开操作菜单。","确认":"预览核对目标和变更，高风险操作输入服务器名称。","导出":"CSV 文件保存在管理中心配置目录。","管理端版本":env!("CARGO_PKG_VERSION")}))).bg(rgb(0x1b4145)).text_color(rgb(0xe1eeed))))
    }
    fn top(&self, small: bool, cx: &mut Context<Self>) -> Div {
        let group = GROUPS
            .iter()
            .find(|(_, pages)| pages.contains(&self.tab))
            .unwrap()
            .0;
        let mut tabs = h_flex()
            .id("tabs")
            .px_4()
            .overflow_x_scroll()
            .track_scroll(&self.desk.tab_scroll)
            .gap_2()
            .flex_none();
        for &n in &self.tabs {
            let mut item = h_flex()
                .flex_none()
                .border_b_2()
                .border_color(if self.tab == n {
                    accent(cx)
                } else {
                    transparent_black()
                })
                .child(
                    button(cx, ("tab", n), PAGES[n], false, move |this, w, cx| {
                        this.visit(n, w, cx)
                    })
                    .bg(transparent_black())
                    .text_color(if self.tab == n {
                        accent(cx)
                    } else {
                        cx.theme().muted_foreground
                    })
                    .px_2(),
                );
            if self.tabs.len() > 1 {
                item = item.child(link(cx, ("close", n), "×", move |this, w, cx| {
                    this.tabs.retain(|i| *i != n);
                    if this.tab == n {
                        this.visit(
                            if this.online {
                                this.tabs.last().copied().unwrap_or(0)
                            } else {
                                0
                            },
                            w,
                            cx,
                        )
                    }
                    this.desk.pages[n] = Default::default();
                    this.desk.facets[n] = None;
                    this.desk.scroll[n] = ScrollHandle::new();
                }));
            }
            tabs = tabs.child(item);
        }
        let label = if self.online {
            format!("●  {}  /  {}", self.book.profiles[0].name, self.server)
        } else {
            "○ 未连接".into()
        };
        v_flex()
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .flex_none()
            .child(
                h_flex()
                    .gap_2()
                    .px_4()
                    .py_2()
                    .text_sm()
                    .when(!small, |d| {
                        d.child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("{group}　/")),
                        )
                        .child(PAGES[self.tab])
                    })
                    .child(div().flex_1())
                    .child(button(
                        cx,
                        "global",
                        if small {
                            "搜索"
                        } else {
                            "搜索账号、角色或功能　⌘ / Ctrl K"
                        },
                        false,
                        Self::open_search,
                    ))
                    .child(button(cx, "mode", "明暗", false, |_, w, cx| {
                        Theme::change(
                            if cx.theme().is_dark() {
                                ThemeMode::Light
                            } else {
                                ThemeMode::Dark
                            },
                            Some(w),
                            cx,
                        )
                    }))
                    .child(
                        button(cx, "profile", label, false, |this, w, cx| {
                            this.visit(0, w, cx)
                        })
                        .max_w(px(315.))
                        .truncate()
                        .text_color(rgb(0xd28535)),
                    ),
            )
            .child(tabs)
    }
    fn workspace(&self, cx: &mut Context<Self>) -> Div {
        let mut head = h_flex()
            .gap_2()
            .flex_wrap()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .child(PAGES[self.tab]),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(DESC[self.tab]),
                    ),
            )
            .child(div().flex_1());
        if self.tab == 10 {
            head = head.child(button(
                cx,
                "accounts",
                "前往玩家账号",
                true,
                |this, w, cx| this.jump(2, "", w, cx),
            ))
        }
        if self.tab == 2 {
            head = head.child(button(
                cx,
                "create",
                "＋ 发放账号",
                true,
                |this, w, cx| this.launch("发放账号", "create", Value::Null, w, cx),
            ))
        }
        if let Some(last) = self.desk.loaded {
            head = head.child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} 更新",
                        (last + chrono::Duration::hours(8)).format("%H:%M:%S")
                    )),
            )
        }
        if self.tab != 0 {
            head = head.child(button(cx, "refresh", "刷新", false, |this, _, cx| {
                this.reload(cx)
            }))
        }
        let mut contents = v_flex().w_full().flex_none().p_5().gap_4().child(head);
        if self.tab == 0 {
            return contents.child(self.servers(cx));
        }
        if !self.online {
            return contents.child(panel(cx).p_5().child("连接中断，正在尝试重新连接。").child(
                button(cx, "servers", "管理连接", false, |this, w, cx| {
                    this.visit(0, w, cx)
                }),
            ));
        }
        if matches!(self.tab, 1 | 4 | 6 | 8) {
            contents = contents.child(self.cards(cx))
        }
        if self.tab == 6 {
            contents=contents.child(div().text_sm().child(format!("流入与流出按最近 500 条可识别的金币变动统计　·　可用金币 {}　托管角色 {}　24 小时成交 {}　大额记录 {}",text(&self.totals[0]),text(&self.totals[1]),text(&self.totals[2]),text(&self.totals[3]))))
        }
        if self.tab == 1 {
            contents = contents.child(self.overview(cx))
        }
        if matches!(self.tab, 5 | 8 | 9) {
            contents = contents.child(self.panels(cx))
        }
        if self.tab == 7 {
            let mut tools = h_flex().gap_2().flex_wrap();
            for (i, &(name, op)) in actions(7).iter().take(5).enumerate() {
                tools = tools.child(button(cx, ("send", i), name, i == 0, move |this, w, cx| {
                    this.launch(name, op, Value::Null, w, cx)
                }))
            }
            contents = contents.child(tools)
        }
        if self.tab == 12 {
            return contents.child(self.settings(cx));
        }
        contents.child(self.grid(cx))
    }
}
impl Render for Console {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if w.focused(cx).is_none() {
            w.focus(&self.desk.root)
        }
        let small = w.viewport_size().width < px(1010.);
        let modal = self.dialog(w, cx);
        let handle = &self.desk.scroll[self.tab];
        let base = if cx.theme().is_dark() {
            rgb(0x101b20)
        } else {
            rgb(0xf3f6f6)
        };
        let content = h_flex()
            .w_full()
            .flex_1()
            .min_h_0()
            .relative()
            .bg(base)
            .text_color(cx.theme().foreground)
            .items_start()
            .track_focus(&self.desk.root)
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let key = &e.keystroke;
                if key.key == "k"
                    && (key.modifiers.control || key.modifiers.platform)
                    && !this.dialog_open()
                {
                    this.open_search(w, cx);
                    cx.stop_propagation();
                    cx.notify()
                }
                if key.key == "enter" {
                    if this.detail.as_ref().is_some_and(|(t, _)| *t == "全局搜索") {
                        this.lookup(cx);
                        cx.notify()
                    } else if !this.dialog_open() && this.tab != 0 {
                        this.run_search(w, cx);
                        cx.notify()
                    }
                }
            }))
            .child(self.nav(small, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.top(small, cx))
                    .child(
                        div()
                            .relative()
                            .min_h_0()
                            .flex_1()
                            .child(
                                div()
                                    .id(("body", self.tab))
                                    .size_full()
                                    .track_scroll(handle)
                                    .overflow_y_scroll()
                                    .child(self.workspace(cx)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .child(gpui_component::scroll::Scrollbar::vertical(handle)),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .bg(cx.theme().background)
                            .px_4()
                            .py_2()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .gap_3()
                            .child(div().flex_1().truncate().child(self.notice.clone()))
                            .child(if self.waiting {
                                "同步中".into()
                            } else if self.online {
                                format!(
                                    "已连接　·　北京时间　·　管理端 v{}",
                                    env!("CARGO_PKG_VERSION")
                                )
                            } else {
                                "未连接".into()
                            }),
                    ),
            )
            .children(modal);
        // X11 无合成器时 GPUI 会恢复系统边框，避免同时出现两条标题栏。
        let system_bar =
            cfg!(target_os = "linux") && matches!(w.window_decorations(), Decorations::Server);
        v_flex()
            .size_full()
            .when(!system_bar, |root| {
                root.child(
                    TitleBar::new().bg(cx.theme().background).child(
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .text_color(cx.theme().foreground)
                            .child(icons::logo().size(px(20.)))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("青墨行 · 管理中心"),
                            )
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!(" /  {}", PAGES[self.tab])),
                            ),
                    ),
                )
            })
            .child(content)
    }
}
