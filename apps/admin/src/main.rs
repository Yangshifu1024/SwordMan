#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! 青墨行管理中心。所有网络与 OpenSSH I/O 由独立工作线程完成。
mod connection;
mod dialog;
mod forms;
mod grid;
mod icons;
mod panels;
mod presentation;
mod views;
mod workbench;
use connection::{Book, Profile, Worker};
use forms::{FIELDS, PAGES, actions, labels, text, title};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Root, Theme, ThemeMode, TitleBar, h_flex,
    input::{Input, InputState},
    v_flex,
};
use presentation::{caption, display, row_id, row_name};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use workbench::{Desk, PageState};

const RELEASES: &str = "https://github.com/Yangshifu1024/SwordMan/releases";
type Field = Entity<InputState>;
struct Console {
    desk: Desk,
    book: Book,
    profile: Vec<Field>,
    worker: Option<Worker>,
    online: bool,
    server: String,
    items: Value,
    notice: String,
    fingerprint: Option<String>,
    tab: usize,
    tabs: Vec<usize>,
    page: u32,
    search: Field,
    rows: Vec<Value>,
    total: u64,
    counts: Value,
    history: Vec<Value>,
    selected: Value,
    sort: String,
    desc: bool,
    width: f32,
    action: Option<(&'static str, &'static str)>,
    params: Vec<Field>,
    target: Field,
    reason: Field,
    verify: Field,
    preview: Value,
    detail: Option<(&'static str, Value)>,
    dialog_focus: FocusHandle,
    dialog_scroll: ScrollHandle,
    refresh: Instant,
    filter: u8,
    waiting: bool,
    view: u64,
    line: u32,
    scene: String,
    trend: usize,
    minutes: u32,
    offset: u32,
    metric: String,
    last_history: Option<Instant>,
    totals: Value,
    connections: bool,
}
fn field(label: &'static str, value: &str, window: &mut Window, cx: &mut App) -> Field {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(label)
            .default_value(value.to_string())
            .masked(label.starts_with("密码"))
    })
}
fn value(input: &Field, cx: &App) -> String {
    input.read(cx).value().to_string()
}
fn set(input: &Field, v: &str, w: &mut Window, cx: &mut App) {
    input.update(cx, |s, cx| s.set_value(v.to_owned(), w, cx))
}
fn button(
    cx: &mut Context<Console>,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cb: impl Fn(&mut Console, &mut Window, &mut Context<Console>) + 'static,
) -> Stateful<Div> {
    let bg = if active {
        rgb(0x147e72).into()
    } else {
        cx.theme().secondary
    };
    let fg = if active {
        rgb(0xffffff).into()
    } else {
        cx.theme().secondary_foreground
    };
    div()
        .id(id)
        .bg(bg)
        .text_color(fg)
        .px_3()
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .text_sm()
        .child(label.into())
        .hover(move |d| {
            d.bg(if active {
                Hsla::from(rgb(0x09564c))
            } else {
                Hsla::from(gpui::rgba(0x26ae9a33))
            })
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            cb(this, window, cx);
            cx.notify()
        }))
}
impl Console {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let book = Book::load();
        let mut this = Self {
            desk: Desk::new(w, cx),
            profile: FIELDS.iter().map(|label| field(label, "", w, cx)).collect(),
            worker: None,
            online: false,
            server: String::new(),
            items: Value::Null,
            notice: "选择服务器，或配置一个新连接".into(),
            fingerprint: None,
            tab: 0,
            tabs: vec![0],
            page: 0,
            search: field("输入查询关键词", "", w, cx),
            rows: vec![],
            total: 0,
            counts: Value::Null,
            history: vec![],
            selected: Value::Null,
            sort: String::new(),
            desc: false,
            width: 138.,
            action: None,
            params: vec![],
            target: field("目标 ID", "", w, cx),
            reason: field("填写操作原因", "", w, cx),
            verify: field("输入服务器名称", "", w, cx),
            preview: Value::Null,
            detail: None,
            dialog_focus: cx.focus_handle(),
            dialog_scroll: ScrollHandle::new(),
            refresh: Instant::now(),
            filter: 0,
            waiting: false,
            view: 0,
            line: 1,
            scene: String::new(),
            trend: 0,
            minutes: 60,
            offset: 0,
            metric: String::new(),
            last_history: None,
            totals: Value::Null,
            connections: false,
            book,
        };
        let profile = this
            .book
            .profiles
            .first()
            .cloned()
            .unwrap_or_else(|| Profile {
                name: "本机开发".into(),
                port: "22".into(),
                admin: "12345".into(),
                ..Default::default()
            });
        this.load(&profile, w, cx);
        if this.book.auto {
            this.connect(w, cx)
        }
        cx.spawn(async move |this, cx| {
            loop {
                Timer::after(Duration::from_millis(100)).await;
                if this.update(cx, |this, cx| this.poll(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        this
    }
    fn load(&mut self, p: &Profile, w: &mut Window, cx: &mut App) {
        self.desk.editing = Some(p.name.clone());
        for (f, v) in self.profile.iter().zip([
            &p.name,
            &p.host,
            &p.port,
            &p.user,
            &p.identity,
            &p.certificate,
            &p.admin,
        ]) {
            set(f, v, w, cx)
        }
    }
    fn disconnect(&mut self, w: &mut Window, cx: &mut App) {
        if self.desk.committing {
            self.notice = "正在等待操作结果".into();
            return;
        }
        self.desk = Desk::new(w, cx);
        self.view += 1;
        self.connections = false;
        self.sort.clear();
        self.filter = 0;
        self.trend = 0;
        self.total = 0;
        self.worker = None;
        self.server.clear();
        self.tabs = vec![0];
        self.online = false;
        self.waiting = false;
        self.fingerprint = None;
        self.counts = Value::Null;
        self.history.clear();
        self.totals = Value::Null;
        self.offset = 0;
        self.last_history = None;
        self.metric.clear();
        self.line = 1;
        self.scene.clear();
        self.tab = 0;
        self.rows.clear();
        self.page = 0;
        self.selected = Value::Null;
        self.action = None;
        self.detail = None;
        self.params.clear();
        self.preview = Value::Null;
        set(&self.search, "", w, cx);
        set(&self.target, "", w, cx);
        set(&self.reason, "", w, cx);
        set(&self.verify, "", w, cx);
        self.notice = "已断开".into();
    }
    fn connect(&mut self, w: &mut Window, cx: &mut App) {
        self.save_profile(true, w, cx)
    }
    fn save_profile(&mut self, connect: bool, w: &mut Window, cx: &mut App) {
        if self.desk.committing {
            self.notice = "正在等待操作结果".into();
            return;
        }
        let get = |i: usize| value(&self.profile[i], cx).trim().to_owned();
        let p = Profile {
            name: get(0),
            host: get(1),
            port: get(2),
            user: get(3),
            identity: get(4),
            certificate: get(5),
            admin: get(6),
        };
        if p.name.is_empty() {
            self.notice = "请填写名称".into();
            return;
        }
        if let Err(e) = p.validate() {
            self.notice = e.to_string();
            return;
        }
        let editing = self.desk.editing.clone();
        if self
            .book
            .profiles
            .iter()
            .any(|q| q.name == p.name && editing.as_deref() != Some(&p.name))
        {
            self.notice = "连接名称已存在，请更换名称".into();
            return;
        }
        let mut profiles = self.book.profiles.clone();
        let index = profiles
            .iter()
            .position(|q| Some(&q.name) == editing.as_ref());
        if let Some(i) = index {
            profiles.remove(i);
        }
        profiles.insert(
            if connect {
                0
            } else {
                index.unwrap_or(profiles.len())
            },
            p.clone(),
        );
        let next = Book {
            auto: self.book.auto,
            profiles,
        };
        if let Err(e) = next.save() {
            self.notice = e.to_string();
            return;
        }
        self.book = next;
        if !connect {
            self.close_dialog();
            self.notice = "连接配置已保存".into();
            return;
        }
        self.disconnect(w, cx);
        self.desk.editing = Some(p.name.clone());
        self.notice = format!("正在连接 {} …", p.name);
        self.worker = Some(Worker::start(p))
    }
    fn send(&mut self, mut v: Value) {
        if !matches!(v["op"].as_str(), Some("confirm" | "trust")) {
            v["_view"] = self.view.into();
        }
        if self.worker.as_ref().is_none_or(|w| w.tx.send(v).is_err()) {
            self.notice = "请重新连接服务器".into();
        }
    }
    fn query(&mut self, _cx: &App) {
        if !self.online || self.tab == 0 || self.waiting {
            return;
        }
        self.waiting = true;
        self.refresh = Instant::now();
        let op = match self.tab {
            5 => "world",
            7 => "tasks",
            8 => "metrics",
            9 if self.connections => "connections",
            9 => "audit",
            10 => "punishments",
            11 => "recycle",
            12 => "settings",
            _ => "overview",
        };
        let tab = match self.tab {
            3 | 4 => 1,
            6 => 3,
            _ => 0,
        };
        let live_only = self.tab == 8
            && self
                .last_history
                .is_some_and(|last| last.elapsed() < Duration::from_secs(60));
        if self.tab == 1 && !self.dialog_open() {
            self.send(json!({"op":"metrics","_route":"dashboard","minutes":60}));
            self.send(json!({"op":"audit","_route":"recent"}));
            self.send(json!({"op":"tasks","_route":"dashboard-tasks"}));
        }
        self.send(json!({"op":op,"line":self.line,"minutes":self.minutes,"offset":self.offset,"metric":self.metric,"live_only":live_only,"data":{"tab":tab,"page":self.page,"q":self.desk.query.clone(),"filter":if self.tab==4{1}else{self.filter}}}));
    }
    fn visit(&mut self, n: usize, w: &mut Window, cx: &mut App) {
        if n != 0 && !self.online {
            self.notice = "请先连接服务器".into();
            return;
        }
        if !self.tabs.contains(&n) {
            self.tabs.push(n);
        }
        self.view += 1;
        self.waiting = false;
        self.desk.pages[self.tab] = PageState {
            page: self.page,
            filter: self.filter,
            query: self.desk.query.clone(),
            sort: self.sort.clone(),
            desc: self.desc,
            width: self.width,
        };
        self.desk.loaded = None;
        if let Some(i) = self.tabs.iter().position(|&t| t == n) {
            self.desk.tab_scroll.scroll_to_item(i)
        }
        self.tab = n;
        let saved = &self.desk.pages[n];
        self.page = saved.page;
        self.filter = saved.filter;
        self.sort = saved.sort.clone();
        self.desc = saved.desc;
        self.width = saved.width;
        self.desk.query = saved.query.clone();
        self.rows.clear();
        self.total = 0;
        self.selected = Value::Null;
        self.preview = Value::Null;
        self.action = None;
        self.detail = None;
        self.params.clear();
        set(&self.search, &self.desk.query, w, cx);
        self.query(cx);
    }
    fn poll(&mut self, cx: &mut Context<Self>) {
        while let Some((op, v, view)) = self.worker.as_ref().and_then(|w| w.rx.try_recv().ok()) {
            if view.is_some_and(|view| view != self.view) {
                continue;
            }
            cx.notify();
            if let Some(e) = v["error"].as_str() {
                if matches!(op.as_str(), "confirm" | "result") {
                    self.desk.committing = false;
                }
                if matches!(
                    op.as_str(),
                    "dashboard-tasks" | "dashboard" | "recent" | "accounts-found" | "roles-found"
                ) {
                    self.notice = e.into();
                    continue;
                }
                self.notice = e.to_owned();
                self.waiting = false;
                self.preview = Value::Null;
                continue;
            }
            match op.as_str() {
                "dashboard-tasks" => {
                    self.desk.tasks = json!(v.as_array().map(|a| if a.len() == 100 {
                        "100+".into()
                    } else {
                        a.len().to_string()
                    }))
                }
                "dashboard" => {
                    self.desk.history = v["历史"].as_array().cloned().unwrap_or_default()
                }
                "recent" => self.desk.recent = v.as_array().cloned().unwrap_or_default(),

                "accounts-found" => {
                    self.desk.accounts = v["players"].as_array().cloned().unwrap_or_default()
                }
                "roles-found" => {
                    self.desk.roles = v["roles"].as_array().cloned().unwrap_or_default()
                }
                "offline" => {
                    self.desk.committing = false;
                    self.online = false;
                    self.waiting = false;
                    self.preview = Value::Null;
                    self.notice = text(&v);
                }
                "fingerprint" => {
                    self.fingerprint = Some(text(&v));
                    self.show_detail("核对主机指纹", v);
                    self.notice = "请通过可信渠道核对主机指纹后再接受".into();
                }
                "hello" => {
                    self.items = v["items"].clone();
                    self.server = format!("{}   ·   v{}", text(&v["server"]), text(&v["version"]));
                    if !self.online {
                        self.online = true;
                        self.notice = "连接成功".into();
                        if self.tab == 0 {
                            self.tab = 1;
                            if !self.tabs.contains(&1) {
                                self.tabs.push(1)
                            }
                        }
                        self.query(cx);
                    }
                }
                "preview" => {
                    self.dialog_scroll = ScrollHandle::new();
                    self.preview = v;
                    self.notice = "请核对操作范围与变更".into();
                }
                "confirm" | "result" => {
                    self.desk.committing = false;
                    self.notice = format!("操作完成  {}", text(&v["key"]));
                    self.show_detail("操作结果", v);
                    self.preview = Value::Null;
                    self.action = None;
                    self.params.clear();
                    self.query(cx)
                }
                "detail" => {
                    if let Some(row) = self.desk.requested.take() {
                        self.selected = row;
                        self.show_detail("角色详情", v)
                    }
                }
                _ => {
                    self.waiting = false;
                    if v["counts"].is_array() {
                        self.counts = v["counts"].clone()
                    }
                    if v["totals"].is_array() {
                        self.totals = v["totals"].clone();
                    }
                    if v["历史"].is_array() {
                        self.last_history = Some(Instant::now());
                        self.history = v["历史"].as_array().unwrap().clone();
                    }
                    self.rows = if let Some(a) = v.as_array() {
                        a.clone()
                    } else {
                        ["players", "roles", "ledger", "实时"]
                            .iter()
                            .find_map(|k| v[*k].as_array().cloned())
                            .unwrap_or_default()
                    };
                    self.total = v["total"].as_u64().unwrap_or(self.rows.len() as u64);
                    if let Some(page) = v["page"].as_u64() {
                        self.page = page as u32;
                    }
                    if self.tab == 5 && !self.rows.iter().any(|r| r["场景"] == self.scene) {
                        self.scene = self
                            .rows
                            .iter()
                            .filter_map(|r| r["场景"].as_str())
                            .min()
                            .unwrap_or_default()
                            .to_owned();
                    }
                    if self.tab == 6 {
                        for row in &mut self.rows {
                            presentation::ledger(row);
                        }
                    }
                    if self.tab == 12 {
                        self.desk.stop = presentation::stop(&self.rows);
                    }
                    self.desk.loaded = Some(std::time::SystemTime::now().into());
                }
            }
        }
        if self.refresh.elapsed()
            >= Duration::from_secs(
                if matches!(self.tab, 5 | 8) || (self.tab == 12 && self.desk.stop.is_some()) {
                    1
                } else {
                    5
                },
            )
            && !self.dialog_open()
        {
            self.query(cx)
        }
    }
    fn begin(&mut self, label: &'static str, op: &'static str, w: &mut Window, cx: &mut App) {
        if !self.online || self.desk.committing {
            self.notice = "请等待连接或上次操作完成".into();
            return;
        }
        if self.tab == 5
            && op != "recall"
            && !matches!(self.selected["类型"].as_str(), Some("首领" | "怪物"))
        {
            self.notice = "请先选择野外怪物或首领".into();
            return;
        }
        let id = if self.selected["id"].is_null() {
            &self.selected["ID"]
        } else {
            &self.selected["id"]
        };
        let target = if id.is_null() {
            String::new()
        } else {
            text(id)
        };
        if op == "detail" {
            if let Ok(n) = target.parse::<i64>() {
                self.view += 1;
                self.waiting = false;
                self.desk.requested = Some(self.selected.clone());
                self.send(json!({"op":"detail","target":n}))
            } else {
                self.notice = "请先选中角色".into()
            }
            return;
        }
        // 切换表单时丢弃上一表单仍在传输的预览。
        self.view += 1;
        self.waiting = false;
        self.dialog_scroll = ScrollHandle::new();
        self.notice.clear();
        self.desk.raw = false;
        self.desk.audience = 0;
        self.desk.conditions.clear();
        if presentation::delivery(op) {
            self.desk.conditions = [
                "职业代码（可选）",
                "最低等级",
                "最高等级",
                "注册起始日 YYYY-MM-DD",
                "注册截止日（不含）",
            ]
            .map(|k| field(k, "", w, cx))
            .to_vec();
        }
        self.action = Some((label, op));
        self.detail = None;
        self.preview = Value::Null;
        set(&self.target, &target, w, cx);
        set(&self.reason, "", w, cx);
        set(&self.verify, "", w, cx);
        self.params = labels(op)
            .iter()
            .map(|key| {
                if *key == "目标分线" {
                    return field(key, &self.line.to_string(), w, cx);
                }
                let default = match *key {
                    "设置 login / registration / xp / gold / drop / school" => {
                        self.selected["设置"].as_str()
                    }
                    "账号" => self.selected["username"].as_str(),
                    "原操作编号" => self.selected["操作编号"].as_str(),
                    "倒计时秒数" => Some("60"),
                    "总有效期秒数" => Some("3600"),
                    "有效期秒数" => Some("2592000"),
                    "场景 field 野外 / trial 秘境 / boss 首领" => Some("field"),
                    _ if key.contains("倍率 1～10") => Some("1"),
                    _ => None,
                };
                if op == "setting" && key.starts_with("值 ") {
                    return field(key, &self.selected["当前值"].to_string(), w, cx);
                }
                field(key, default.unwrap_or(""), w, cx)
            })
            .collect()
    }
    fn connect_view(&self, cx: &mut Context<Self>) -> Div {
        let mut right = v_flex()
            .flex_1()
            .max_w(px(570.))
            .gap_3()
            .child(div().text_lg().child("连接配置"));
        for (i, f) in self.profile.iter().enumerate() {
            let mut row = h_flex().gap_2().child(div().flex_1().child(Input::new(f)));
            if i == 4 || i == 5 {
                row = row.child(button(
                    cx,
                    ("select", i),
                    "选择文件",
                    false,
                    move |this, w, cx| {
                        let prompt = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: None,
                        });
                        let input = this.profile[i].clone();
                        w.spawn(cx, async move |cx| {
                            if let Ok(Ok(Some(paths))) = prompt.await
                                && let Some(path) = paths.first()
                            {
                                let _ = cx.update(|window, cx| {
                                    set(&input, &path.to_string_lossy(), window, cx)
                                });
                            }
                        })
                        .detach()
                    },
                ))
            }
            right = right.child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(FIELDS[i]),
                    )
                    .child(row),
            );
        }
        right
    }
    fn sorted(&self, _cx: &App) -> Vec<Value> {
        let mut rows = self.rows.clone();
        if !matches!(self.tab, 1..=4) {
            let q = self.desk.query.to_lowercase();
            if !q.is_empty() {
                rows.retain(|row| row.to_string().to_lowercase().contains(&q))
            }
        }
        if self.tab == 5 && !self.scene.is_empty() {
            rows.retain(|r| r["场景"] == self.scene);
        }
        if let Some((key, val)) = &self.desk.facets[self.tab] {
            rows.retain(|r| display(key, &r[key]) == *val)
        }
        if !self.sort.is_empty() {
            rows.sort_by(|a, b| {
                let a = text(&a[&self.sort]);
                let b = text(&b[&self.sort]);
                let ord = match (a.parse::<i128>(), b.parse::<i128>()) {
                    (Ok(l), Ok(r)) => l.cmp(&r),
                    _ => a.cmp(&b),
                };
                if self.desc { ord.reverse() } else { ord }
            })
        }
        rows
    }
    fn change_line(&mut self, direction: i32, cx: &App) {
        self.line = self.line.saturating_add_signed(direction).clamp(1, 20);
        self.scene.clear();
        self.page = 0;
        self.desk.facets[5] = None;
        self.rows.clear();
        self.detail = None;
        self.selected = Value::Null;
        self.waiting = false;
        self.view += 1;
        self.query(cx);
    }
    fn request_history(&mut self, cx: &App) {
        self.last_history = None;
        self.history.clear();
        self.view += 1;
        self.waiting = false;
        self.query(cx);
    }
    fn export(&mut self, rows: &[Value], name: &str) {
        let path = connection::directory().join(format!(
            "{}-{}.csv",
            name,
            std::time::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_millis()
        ));
        self.notice = match std::fs::write(&path, forms::csv(rows)) {
            Ok(_) => format!("已导出到 {}", path.display()),
            Err(e) => e.to_string(),
        };
    }
}
fn main() {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    velopack::VelopackApp::build()
        .set_auto_apply_on_startup(false)
        .run();
    Application::new().with_assets(icons::Icons).run(|cx| {
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(1260.), px(830.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitleBar::title_bar_options()),
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some("SwordManAdmin".into()),
                ..Default::default()
            },
            |window, cx| {
                // 在事件循环接管窗口后再设置系统标题，避免 X11 等待首次外部事件才绘制。
                window
                    .spawn(cx, async move |cx| {
                        let _ = cx.update(|window, _| window.set_window_title("青墨行 · 管理中心"));
                    })
                    .detach();
                let view = cx.new(|cx| Console::new(window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("无法打开管理窗口");
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true)
    })
}
