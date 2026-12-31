#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! 青墨行管理中心。所有网络与 OpenSSH I/O 由独立工作线程完成。
mod connection;
mod forms;
use connection::{Book, Profile, Worker};
use forms::{FIELDS, PAGES, actions, labels, text, title};
use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Root, Theme, ThemeMode, h_flex,
    input::{Input, InputState},
    v_flex,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const RELEASES: &str = "https://github.com/Yangshifu1024/SwordMan/releases/latest";
type Field = Entity<InputState>;
struct Console {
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
    detail: Value,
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
        .hover(|d| d.bg(rgb(0x226e69)).text_color(rgb(0xffffff)))
        .on_click(cx.listener(move |this, _, window, cx| {
            cb(this, window, cx);
            cx.notify()
        }))
}
impl Console {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let book = Book::load();
        let mut this = Self {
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
            search: field("搜索账号、名号或功能", "", w, cx),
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
            detail: Value::Null,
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
    fn load(&self, p: &Profile, w: &mut Window, cx: &mut App) {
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
        self.detail = Value::Null;
        self.params.clear();
        self.preview = Value::Null;
        set(&self.search, "", w, cx);
        set(&self.target, "", w, cx);
        set(&self.reason, "", w, cx);
        set(&self.verify, "", w, cx);
        self.notice = "已断开".into();
    }
    fn connect(&mut self, w: &mut Window, cx: &mut App) {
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
        self.disconnect(w, cx);
        self.book.profiles.retain(|q| q.name != p.name);
        self.book.profiles.insert(0, p.clone());
        if let Err(e) = self.book.save() {
            self.notice = e.to_string();
            return;
        }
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
    fn query(&mut self, cx: &App) {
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
        self.send(json!({"op":op,"line":self.line,"minutes":self.minutes,"offset":self.offset,"metric":self.metric,"live_only":live_only,"data":{"tab":tab,"page":self.page,"q":value(&self.search,cx),"filter":if self.tab==4{1}else{self.filter}}}));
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
        self.tab = n;
        self.page = 0;
        self.filter = 0;
        self.rows.clear();
        self.total = 0;
        self.sort.clear();
        self.selected = Value::Null;
        self.preview = Value::Null;
        self.action = None;
        self.detail = Value::Null;
        self.params.clear();
        set(&self.search, "", w, cx);
        self.query(cx);
    }
    fn poll(&mut self, cx: &mut Context<Self>) {
        while let Some((op, v, view)) = self.worker.as_ref().and_then(|w| w.rx.try_recv().ok()) {
            if view.is_some_and(|view| view != self.view) {
                continue;
            }
            cx.notify();
            if let Some(e) = v["error"].as_str() {
                self.notice = e.to_owned();
                self.waiting = false;
                self.preview = Value::Null;
                continue;
            }
            match op.as_str() {
                "offline" => {
                    self.online = false;
                    self.waiting = false;
                    self.preview = Value::Null;
                    self.notice = text(&v);
                }
                "fingerprint" => {
                    self.fingerprint = Some(text(&v));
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
                    self.preview = v;
                    self.notice = "请核对操作范围与变更".into();
                }
                "confirm" | "result" => {
                    self.notice = format!("操作完成  {}", text(&v["key"]));
                    self.detail = v;
                    self.preview = Value::Null;
                    self.action = None;
                    self.params.clear();
                    self.query(cx)
                }
                "detail" => self.detail = v,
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
                    self.page = v["page"].as_u64().unwrap_or_default() as u32;
                }
            }
        }
        if self.refresh.elapsed()
            >= Duration::from_secs(if matches!(self.tab, 5 | 8) { 1 } else { 5 })
            && self.action.is_none()
        {
            self.query(cx)
        }
    }
    fn begin(&mut self, label: &'static str, op: &'static str, w: &mut Window, cx: &mut App) {
        if self.tab == 5 && !matches!(self.selected["类型"].as_str(), Some("首领" | "怪物")) {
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
                self.send(json!({"op":"detail","target":n}))
            } else {
                self.notice = "请先选中角色".into()
            }
            return;
        }
        // 切换表单时丢弃上一表单仍在传输的预览。
        self.view += 1;
        self.waiting = false;
        self.action = Some((label, op));
        self.detail = Value::Null;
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
                    "账号" => self.selected["username"].as_str(),
                    "原操作编号" => self.selected["操作编号"].as_str(),
                    _ => None,
                };
                field(key, default.unwrap_or(""), w, cx)
            })
            .collect()
    }
    fn connect_view(&self, cx: &mut Context<Self>) -> Div {
        let mut left = v_flex()
            .w(px(240.))
            .gap_2()
            .child(div().text_lg().child("我的服务器"));
        for (i, profile) in self.book.profiles.iter().enumerate() {
            let p = profile.clone();
            left = left.child(button(
                cx,
                ("saved", i),
                p.name.clone(),
                self.online && i == 0,
                move |this, w, cx| this.load(&p, w, cx),
            ))
        }
        left = left
            .child(button(
                cx,
                "auto",
                if self.book.auto {
                    "✓ 启动时自动连接"
                } else {
                    "○ 启动时自动连接"
                },
                false,
                |this, _, _| {
                    this.book.auto = !this.book.auto;
                    if let Err(e) = this.book.save() {
                        this.notice = e.to_string()
                    }
                },
            ))
            .child(button(
                cx,
                "release",
                "GitHub Releases ↗",
                false,
                |_, _, cx| cx.open_url(RELEASES),
            ));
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
        if let Some(fp) = &self.fingerprint {
            right = right.child(fp.clone()).child(button(
                cx,
                "trust",
                "已核实指纹，信任此主机",
                true,
                |this, _, _| {
                    this.fingerprint = None;
                    this.send(json!({"op":"trust"}))
                },
            ));
        }
        right = right.child(
            h_flex()
                .gap_2()
                .child(button(
                    cx,
                    "connect",
                    "保存并连接",
                    true,
                    |this, w, cx| this.connect(w, cx),
                ))
                .child(button(cx, "disconnect", "断开", false, |this, w, cx| {
                    this.disconnect(w, cx)
                })),
        );
        h_flex()
            .items_start()
            .gap_8()
            .p_5()
            .child(left)
            .child(right)
    }
    fn form(&self, label: &'static str, op: &'static str, cx: &mut Context<Self>) -> Div {
        let mut f = v_flex()
            .p_4()
            .gap_3()
            .bg(cx.theme().sidebar)
            .rounded_lg()
            .child(div().text_lg().child(label));
        if self.preview.is_null() {
            if !matches!(
                op,
                "mail"
                    | "reward"
                    | "notice"
                    | "activity"
                    | "daily"
                    | "create"
                    | "undo"
                    | "setting"
                    | "open"
                    | "restart"
                    | "shutdown"
                    | "maintenance"
            ) {
                f = f.child("目标 ID").child(Input::new(&self.target))
            }
            for (k, input) in labels(op).iter().zip(&self.params) {
                f = f.child(
                    v_flex()
                        .gap_1()
                        .child(div().text_sm().child(*k))
                        .child(Input::new(input)),
                )
            }
            if matches!(op, "mail" | "notice" | "activity" | "reward" | "daily") {
                f = f.child(button(
                    cx,
                    "import-actors",
                    "导入名单 · 单列角色 ID",
                    false,
                    |this, w, cx| {
                        let paths = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: None,
                        });
                        let input = this.params[2].clone();
                        let weak = cx.weak_entity();
                        w.spawn(cx, async move |cx| {
                            let Ok(Ok(Some(paths))) = paths.await else {
                                return;
                            };
                            let Some(path) = paths.first() else {
                                return;
                            };
                            let result = forms::import_list(path);
                            let _ = cx.update(|window, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    if this.params.get(2) != Some(&input) {
                                        return;
                                    }
                                    match result {
                                        Ok(ids) => {
                                            set(
                                                &input,
                                                &ids.iter()
                                                    .map(i64::to_string)
                                                    .collect::<Vec<_>>()
                                                    .join(","),
                                                window,
                                                cx,
                                            );
                                            this.notice = format!(
                                                "已导入 {} 个不同角色 ID，实际人数以预览为准",
                                                ids.len()
                                            );
                                        }
                                        Err(error) => {
                                            set(&input, "", window, cx);
                                            this.notice = error;
                                        }
                                    }
                                    cx.notify();
                                });
                            });
                        })
                        .detach();
                    },
                ));
            }
            if op == "punish" {
                f=f.child("频道 world 世界、team 队伍、near 附近、guild 公会、private 私信。全频道禁言使用 mute");
            }
            if matches!(op, "item" | "mail" | "reward" | "daily")
                && let Some(items) = self.items.as_object()
            {
                let mut options = h_flex().flex_wrap().gap_1();
                let n = if op == "item" { 0 } else { 5 };
                for (i, (name, code)) in items.iter().enumerate() {
                    let code = text(code);
                    options = options.child(button(
                        cx,
                        ("item", i),
                        name.clone(),
                        false,
                        move |this, w, cx| set(&this.params[n], &code, w, cx),
                    ));
                }
                f = f.child("点选物品填入代码").child(options);
            }
            f = f.child(Input::new(&self.reason)).child(button(
                cx,
                "preview",
                "预览影响",
                true,
                move |this, _, cx| {
                    let fields = this.params.iter().map(|v| value(v, cx)).collect::<Vec<_>>();
                    match forms::request(
                        op,
                        &value(&this.target, cx),
                        &fields,
                        &value(&this.reason, cx),
                    ) {
                        Ok(req) => this.send(req),
                        Err(e) => this.notice = e,
                    }
                },
            ));
        } else {
            let key = text(&self.preview["key"]);
            f = f
                .child(format!(
                    "L{}   ·   {}",
                    self.preview["risk"],
                    text(&self.preview["server"])
                ))
                .child(serde_json::to_string_pretty(&self.preview["summary"]).unwrap_or_default());
            if self.preview["risk"] == 3 {
                f = f.child(Input::new(&self.verify))
            }
            f = f.child(button(
                cx,
                "confirm",
                "确认执行",
                true,
                move |this, _, cx| {
                    this.send(json!({"op":"confirm","key":key,"server":value(&this.verify,cx)}));
                    this.action = None;
                    this.params.clear();
                    this.preview = Value::Null;
                    this.notice = format!("正在核对结果  {key}");
                },
            ));
        }
        f.child(button(cx, "cancel", "取消", false, |this, _, _| {
            this.view += 1;
            this.waiting = false;
            this.preview = Value::Null;
            this.params.clear();
            this.action = None
        }))
    }
    fn sorted(&self, cx: &App) -> Vec<Value> {
        let mut rows = self.rows.clone();
        if !matches!(self.tab, 1..=4) {
            let q = value(&self.search, cx).to_lowercase();
            if !q.is_empty() {
                rows.retain(|row| row.to_string().to_lowercase().contains(&q))
            }
        }
        if self.tab == 5 && !self.scene.is_empty() {
            rows.retain(|r| r["场景"] == self.scene);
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
    fn table(&self, cx: &mut Context<Self>) -> Div {
        let mut table = v_flex().flex_none();
        let data = self.sorted(cx);
        let Some(first) = data.first().and_then(Value::as_object) else {
            return table.child(div().p_8().text_color(cx.theme().muted_foreground).child(
                if self.waiting {
                    "正在读取…"
                } else {
                    "暂无记录"
                },
            ));
        };
        let columns = first.keys().cloned().collect::<Vec<_>>();
        let mut header = h_flex().bg(cx.theme().list_head).py_1().flex_none();
        for (i, k) in columns.iter().enumerate() {
            let name = k.clone();
            header = header.child(div().w(px(self.width)).flex_none().child(button(
                cx,
                ("column", i),
                title(k).to_owned(),
                self.sort == *k,
                move |this, _, _| {
                    this.desc = this.sort == name && !this.desc;
                    this.sort = name.clone();
                },
            )));
        }
        table = table.child(header);
        for (i, row) in data.into_iter().enumerate() {
            let highlight = row == self.selected;
            let mut line = h_flex()
                .id(("data", i))
                .cursor_pointer()
                .flex_none()
                .h(px(42.))
                .bg(if highlight {
                    cx.theme().list_active
                } else if i % 2 == 0 {
                    cx.theme().list
                } else {
                    cx.theme().list_even
                })
                .hover(|s| s.bg(rgb(0x296963)).text_color(rgb(0xffffff)));
            for k in &columns {
                line = line.child(
                    div()
                        .w(px(self.width))
                        .px_2()
                        .flex_none()
                        .truncate()
                        .child(text(&row[k])),
                )
            }
            let selected = row.clone();
            table = table.child(
                line.on_click(cx.listener(move |this, _, _, cx| {
                    this.selected = selected.clone();
                    this.detail = selected.clone();
                    if this.tab == 8
                        && let Some(name) = selected["name"].as_str()
                    {
                        this.metric = name.to_string();
                        this.request_history(cx);
                    }
                    cx.notify()
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, _, cx| {
                        this.selected = row.clone();
                        this.detail = row.clone();
                        cx.notify()
                    }),
                ),
            );
        }
        table
    }
    fn change_line(&mut self, direction: i32, cx: &App) {
        self.line = self.line.saturating_add_signed(direction).clamp(1, 20);
        self.scene.clear();
        self.rows.clear();
        self.detail = Value::Null;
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
    fn workspace(&self, cx: &mut Context<Self>) -> Div {
        let mut main = v_flex().gap_3().flex_1().min_w_0();
        if self.tab == 1 {
            let mut stats = h_flex().gap_3();
            for (i, name) in ["玩家账号", "角色总数", "在线角色", "停用账号"]
                .iter()
                .enumerate()
            {
                stats = stats.child(
                    v_flex()
                        .id(("stat", i))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.visit([2, 3, 4, 2][i], w, cx);
                            if i == 3 {
                                this.filter = 2;
                                this.waiting = false;
                                this.view += 1;
                                this.query(cx);
                            }
                        }))
                        .gap_2()
                        .flex_1()
                        .rounded_lg()
                        .bg(cx.theme().sidebar)
                        .p_4()
                        .child(div().text_color(cx.theme().muted_foreground).child(*name))
                        .child(
                            div()
                                .text_2xl()
                                .font_weight(FontWeight::BOLD)
                                .child(text(&self.counts[i])),
                        ),
                )
            }
            main = main.child(stats).child("最近注册")
        }
        if self.tab == 5 {
            let mut selector = h_flex()
                .gap_2()
                .items_center()
                .child(button(cx, "back-line", "‹", false, |this, _, cx| {
                    this.change_line(-1, cx)
                }))
                .child(format!("第 {} 线", self.line))
                .child(button(cx, "forward-line", "›", false, |this, _, cx| {
                    this.change_line(1, cx)
                }));
            let scenes = self
                .rows
                .iter()
                .filter_map(|row| row["场景"].as_str())
                .collect::<std::collections::BTreeSet<_>>();
            let selected = if scenes.contains(self.scene.as_str()) {
                Some(self.scene.as_str())
            } else {
                scenes.first().copied()
            };
            for (i, scene) in scenes.into_iter().enumerate() {
                let title = scene.to_owned();
                selector = selector.child(button(
                    cx,
                    ("scene", i),
                    title.clone(),
                    Some(scene) == selected,
                    move |this, _, _| this.scene = title.clone(),
                ));
            }
            let mut map = div()
                .relative()
                .h(px(230.))
                .w_full()
                .flex_none()
                .bg(rgb(0x102a31))
                .rounded_lg()
                .overflow_hidden();
            let visible = self
                .rows
                .iter()
                .filter(|r| r["场景"].as_str() == selected)
                .collect::<Vec<_>>();
            let coordinate = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
            let range = |k: &str| {
                visible
                    .iter()
                    .map(|v| coordinate(v, k))
                    .fold((-10_f32, 10_f32), |(min, max), x| (min.min(x), max.max(x)))
            };
            let (left, right) = range("X");
            let (top, bottom) = range("Z");
            for (i, actor) in visible.into_iter().enumerate() {
                let x = 0.04 + 0.91 * (coordinate(actor, "X") - left) / (right - left);
                let y = 0.07 + 0.83 * (coordinate(actor, "Z") - top) / (bottom - top);
                let (color, size) = match actor["类型"].as_str() {
                    Some("玩家") => (0x62ecc7, 10.),
                    Some("首领") => (0xffc477, 14.),
                    _ => (0xe88780, 6.),
                };
                let row = actor.clone();
                map = map.child(
                    div()
                        .id(("point", i))
                        .absolute()
                        .left(relative(x))
                        .top(relative(y))
                        .rounded_full()
                        .size(px(size))
                        .bg(rgb(color))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected = row.clone();
                            this.detail = row.clone();
                            cx.notify();
                        })),
                );
            }
            main=main.child(div().id("scenes").overflow_x_scroll().flex_none().child(selector)).child(map)
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child("青色 玩家      红色 怪物      金色 首领      ·      点击标记查看位置与气血"));
        }
        if self.tab == 6 && self.totals.is_array() {
            main = main.child(format!(
                "可用金币 {}    托管 {}    近 24 小时成交 {}    大额记录 {}",
                text(&self.totals[0]),
                text(&self.totals[1]),
                text(&self.totals[2]),
                text(&self.totals[3])
            ));
        }
        if self.tab == 9 {
            main = main.child(button(
                cx,
                "audit-type",
                if self.connections {
                    "查看操作审计"
                } else {
                    "查看连接日志"
                },
                false,
                |this, _, cx| {
                    this.connections = !this.connections;
                    this.rows.clear();
                    this.waiting = false;
                    this.view += 1;
                    this.query(cx);
                },
            ));
        }
        if self.tab == 8 {
            let mut bar = h_flex().gap_2();
            for (i, label) in ["在线", "日活", "金币"].into_iter().enumerate() {
                bar = bar.child(button(
                    cx,
                    ("trend", i),
                    label,
                    self.metric.is_empty() && self.trend == i,
                    move |this, _, _| {
                        this.trend = i;
                        this.metric.clear();
                    },
                ));
            }
            for (i, (label, n)) in [
                ("1 小时", 60),
                ("24 小时", 1440),
                ("7 天", 10080),
                ("30 天", 43200),
            ]
            .into_iter()
            .enumerate()
            {
                bar = bar.child(button(
                    cx,
                    ("period", i),
                    label,
                    n == self.minutes,
                    move |this, _, cx| {
                        this.minutes = n;
                        this.offset = 0;
                        this.request_history(cx);
                    },
                ));
            }
            bar = bar
                .flex_wrap()
                .child(button(
                    cx,
                    "prev-period",
                    "上一时段",
                    false,
                    |this, _, cx| {
                        this.offset = (this.offset + this.minutes).min(43200 - this.minutes);
                        this.request_history(cx);
                    },
                ))
                .child(button(
                    cx,
                    "now-period",
                    "最近",
                    self.offset == 0,
                    |this, _, cx| {
                        this.offset = 0;
                        this.request_history(cx);
                    },
                ))
                .child(button(
                    cx,
                    "history-csv",
                    "导出趋势",
                    false,
                    |this, _, _| {
                        let mut rows = this.history.clone();
                        for row in &mut rows {
                            if let Some(obj) = row.as_object_mut()
                                && let Some(v) = obj.remove("指标")
                                && !this.metric.is_empty()
                            {
                                obj.insert(format!("{} P95", this.metric), v);
                            }
                        }
                        this.export(&rows, "历史趋势")
                    },
                ));
            main = main.child(bar);
        }
        if self.tab == 8 && !self.history.is_empty() {
            let series = if self.metric.is_empty() {
                ["在线", "日活", "金币"][self.trend]
            } else {
                "指标"
            };
            let name = if self.metric.is_empty() {
                series.to_owned()
            } else {
                format!("{} P95", self.metric)
            };
            let begin = text(&self.history.last().unwrap()["时间"]);
            let end = text(&self.history[0]["时间"]);
            let max = self
                .history
                .iter()
                .filter_map(|v| v[series].as_u64())
                .max()
                .unwrap_or(0)
                .max(1);
            let mut chart = h_flex().h(px(110.)).items_end().gap_1();
            for row in self.history.iter().rev() {
                let h = row[series].as_u64().unwrap_or_default() as f32 / max as f32;
                chart = chart.child(
                    div()
                        .flex_1()
                        .rounded_sm()
                        .bg(rgb(0x218e7d))
                        .h(px(2. + h * 104.)),
                )
            }
            main = main
                .child(format!(
                    "{name}峰值 {max}    {begin} 至 {end} 北京时间    ·    点选下方指标查看历史"
                ))
                .child(chart)
        }
        let mut tools = h_flex().flex_wrap().gap_2();
        for (i, &(label, op)) in actions(self.tab).iter().enumerate() {
            tools = tools.child(button(
                cx,
                ("action", i),
                label,
                false,
                move |this, w, cx| this.begin(label, op, w, cx),
            ))
        }
        if matches!(self.tab, 2 | 3) {
            tools = tools.child(button(
                cx,
                "filter",
                match (self.tab, self.filter) {
                    (_, 0) => "全部状态",
                    (2, 1) => "启用",
                    (2, _) => "停用",
                    (_, 1) => "在线",
                    _ => "离线",
                },
                self.filter != 0,
                |this, _, cx| {
                    this.filter = (this.filter + 1) % 3;
                    this.page = 0;
                    this.query(cx)
                },
            ))
        }
        let mut body = h_flex().items_start().flex_1().min_h_0().gap_3();
        body = body.child(
            div()
                .id("grid")
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_scroll()
                .text_sm()
                .child(self.table(cx)),
        );
        if let Some((label, op)) = self.action {
            body = body.child(
                div()
                    .id("form")
                    .w(px(340.))
                    .h_full()
                    .overflow_y_scroll()
                    .child(self.form(label, op, cx)),
            )
        } else if !self.detail.is_null() {
            body = body.child(
                div()
                    .id("detail")
                    .w(px(330.))
                    .h_full()
                    .overflow_y_scroll()
                    .child(
                        v_flex()
                            .bg(cx.theme().sidebar)
                            .rounded_lg()
                            .p_4()
                            .gap_2()
                            .child(button(
                                cx,
                                "close-info",
                                "关闭详情",
                                false,
                                |this, _, _| this.detail = Value::Null,
                            ))
                            .child(div().text_sm().child(
                                serde_json::to_string_pretty(&self.detail).unwrap_or_default(),
                            )),
                    ),
            )
        }
        let mut footer = h_flex().gap_2().child(format!("共 {} 条", self.total));
        if matches!(self.tab, 2..=4) {
            footer = footer
                .child(button(cx, "prev", "上一页", false, |this, _, cx| {
                    this.page = this.page.saturating_sub(1);
                    this.query(cx)
                }))
                .child(format!("{}", self.page + 1))
                .child(button(cx, "next", "下一页", false, |this, _, cx| {
                    if u64::from(this.page + 1) * 10 < this.total {
                        this.page += 1;
                        this.query(cx)
                    }
                }))
        }
        footer = footer
            .child(div().flex_1())
            .child(button(cx, "narrow", "列宽 −", false, |this, _, _| {
                this.width = (this.width - 20.).max(78.)
            }))
            .child(button(cx, "wide", "列宽 +", false, |this, _, _| {
                this.width = (this.width + 20.).min(480.)
            }))
            .child(button(
                cx,
                "csv",
                "导出本页 CSV",
                false,
                |this, _, cx| {
                    this.export(&this.sorted(cx), PAGES[this.tab]);
                },
            ));
        main.child(tools).child(body).child(footer)
    }
}
impl Render for Console {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut nav = v_flex()
            .gap_1()
            .p_3()
            .w(px(174.))
            .h_full()
            .flex_none()
            .bg(cx.theme().sidebar)
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .py_3()
                    .px_2()
                    .child("青墨行  /  管理"),
            );
        for (i, name) in PAGES.iter().enumerate() {
            if matches!(i, 2 | 5 | 8 | 12) {
                nav = nav.child(div().my_1().h(px(1.)).bg(cx.theme().border))
            }
            nav = nav.child(button(
                cx,
                ("page", i),
                *name,
                self.tab == i,
                move |this, w, cx| this.visit(i, w, cx),
            ))
        }
        let mut tabs = h_flex().gap_1().flex_wrap();
        for &n in &self.tabs {
            tabs = tabs.child(button(
                cx,
                ("tab", n),
                PAGES[n],
                self.tab == n,
                move |this, w, cx| this.visit(n, w, cx),
            ));
            if n != 0 {
                tabs = tabs.child(button(cx, ("x", n), "×", false, move |this, w, cx| {
                    this.tabs.retain(|i| *i != n);
                    if this.tab == n {
                        this.visit(0, w, cx)
                    }
                }))
            }
        }
        let label = if self.online {
            format!("●  {}   /   {}", self.book.profiles[0].name, self.server)
        } else {
            "○  未连接".to_owned()
        };
        let top = h_flex()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(if self.online {
                        rgb(0xd5843b)
                    } else {
                        rgb(0x7b9490)
                    })
                    .child(label),
            )
            .child(div().flex_1())
            .child(div().w(px(250.)).child(Input::new(&self.search)))
            .child(button(cx, "go", "搜索", false, |this, w, cx| {
                let q = value(&this.search, cx);
                if let Some(i) = PAGES.iter().position(|s| !q.is_empty() && s.contains(&q)) {
                    this.visit(i, w, cx)
                } else {
                    this.page = 0;
                    this.query(cx)
                }
            }))
            .child(button(cx, "refresh", "刷新", false, |this, _, cx| {
                this.query(cx)
            }))
            .child(button(cx, "theme", "明暗", false, |_, w, cx| {
                Theme::change(
                    if cx.theme().is_dark() {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    },
                    Some(w),
                    cx,
                )
            }));
        let mut body = v_flex()
            .size_full()
            .min_w_0()
            .p_5()
            .gap_4()
            .child(top)
            .child(tabs);
        if self.tab == 0 {
            body = body.child(
                div()
                    .id("connection")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(self.connect_view(cx)),
            )
        } else {
            body = body.child(self.workspace(cx))
        }
        h_flex()
            .size_full()
            .items_start()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                if event.keystroke.key == "k"
                    && (event.keystroke.modifiers.control || event.keystroke.modifiers.platform)
                {
                    this.search.update(cx, |s, cx| s.focus(w, cx))
                }
            }))
            .child(
                div()
                    .id("nav")
                    .h_full()
                    .flex_none()
                    .overflow_y_scroll()
                    .child(nav),
            )
            .child(
                body.child(
                    div()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .pt_3()
                        .text_sm()
                        .child(self.notice.clone()),
                ),
            )
    }
}
fn main() {
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    velopack::VelopackApp::build()
        .set_auto_apply_on_startup(false)
        .run();
    Application::new().run(|cx| {
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(1260.), px(830.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("青墨行 · 管理中心");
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
