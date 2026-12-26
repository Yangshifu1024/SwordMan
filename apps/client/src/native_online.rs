//! Native account controls overlay the original game until the first server frame.
use crate::character::School;
use bevy::{input::keyboard::KeyboardInput, prelude::*};
use online::Link;
const CLASSES: &[School] = &[School::Swordsman, School::Archer];
fn class_count() -> usize {
    if crate::character::archer_creation() {
        CLASSES.len()
    } else {
        1
    }
}
mod lobby;
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use tungstenite::{
    Message,
    client::{IntoClientRequest, connect_with_config},
    stream::MaybeTlsStream,
};

// The distribution workflow binds the endpoint at build time. Never read a
// runtime setting, command line address or environment override for credentials.
const ORIGIN: &str = match option_env!("SWORDMAN_ORIGIN") {
    Some(value) => value,
    None => "",
};

fn valid_origin(value: &str) -> bool {
    let Ok(uri) = value.parse::<tungstenite::http::Uri>() else {
        return false;
    };
    if uri.path() != "/" || uri.query().is_some() || value.contains(['@', '#']) {
        return false;
    }
    match uri.host() {
        Some(host) if !host.is_empty() => {
            value.starts_with("https://")
                || (value.starts_with("http://")
                    && matches!(host, "127.0.0.1" | "localhost" | "[::1]"))
        }
        _ => false,
    }
}

#[derive(SystemSet, Hash, Debug, Clone, Eq, PartialEq)]
pub(crate) struct OnlineInput;

pub fn install(app: &mut App) {
    #[cfg(debug_assertions)]
    if std::env::args().any(|s| s == "--archer-replay") {
        replay(app);
        return;
    }
    let (tx, rx) = mpsc::channel();
    let (feedback, letters) = mpsc::channel();
    let leave = Arc::new(Mutex::new(Transport::default()));
    let shared = leave.clone();
    std::thread::spawn(move || worker(rx, feedback, shared));
    app.insert_resource(Bridge(leave))
        .insert_resource(Panel {
            tx,
            inbox: Mutex::new(letters),
            register: false,
            repeat: String::new(),
            step: Step::Account,
            user: String::new(),
            password: String::new(),
            name: String::new(),
            preedit: String::new(),
            roles: vec![],
            class_index: 0,
            notice: if valid_origin(ORIGIN) {
                String::new()
            } else {
                "此版本未接入联网服务，请使用正式客户端。".into()
            },
        })
        .add_systems(PostStartup, lobby::setup)
        .add_systems(Update, lobby::draw)
        .add_systems(
            PreUpdate,
            update
                .in_set(OnlineInput)
                .after(bevy::ui::UiSystems::Focus)
                .after(bevy::ui_widgets::ImeSystems::HandleEvents)
                .before(crate::settings::MenuInput),
        );
}

enum Command {
    Login(String, String, bool),
    Create(u8, String, School),
    Select(String, Option<i32>),
    Logout,
}
enum Event {
    Roster(Vec<Value>),
    Confirm(String, i32),
    Connected,
    AuthFailed(String),
    CreateFailed(u8, String),
    Error(String),
    SignedOut,
}
pub(crate) type WireFrame = (u64, u32, Box<crate::multiplayer::Snapshot>);

#[derive(Default, Clone, Copy)]
struct Latency {
    last: Option<Instant>,
    sample: Option<Instant>,
    ms: f32,
    average: f32,
    jitter: f32,
}
impl Latency {
    fn observe(&mut self, now: Instant, elapsed: Duration) {
        let ms = elapsed.as_secs_f32() * 1000.;
        if self.sample.is_none() {
            self.average = ms;
        } else {
            self.average += (ms - self.average) * 0.25;
            self.jitter += ((ms - self.ms).abs() - self.jitter) * 0.25;
        }
        self.sample = Some(now);
        self.ms = ms;
    }
}
#[derive(Default)]
struct Transport {
    latency: Latency,
    epoch: u32,
    frame: Option<WireFrame>,
    pending: Vec<String>,
    leave: bool,
}
type Shared = Arc<Mutex<Transport>>;
#[derive(Resource)]
pub(crate) struct Bridge(Shared);
impl Bridge {
    pub fn status(&self, details: bool, line: u16) -> Option<(String, Color)> {
        let l = {
            let t = self.0.lock().unwrap();
            if t.epoch == 0 {
                return None;
            }
            t.latency
        };
        let age = l.last?.elapsed().as_secs_f32();
        let (mut text, rgb) = if age > 1. {
            ("连接不稳定".to_string(), [255, 115, 98])
        } else if l.sample.is_none_or(|s| s.elapsed().as_secs() > 5) {
            ("测量中".to_string(), [178, 202, 206])
        } else {
            let color = match l.average.round() as u32 {
                0..=60 => [103, 230, 181],
                61..=120 => [245, 219, 116],
                121..=200 => [255, 165, 80],
                _ => [255, 115, 98],
            };
            (format!("{} 线  ·  {:.0} ms", line, l.average), color)
        };
        if details {
            text.push_str(&format!(
                "\n{}  ·  最近响应 {:.0} ms 前",
                ORIGIN,
                age * 1000.
            ));
            if l.sample.is_some() {
                text.push_str(&format!(
                    "\n实时 {:.0} ms   平均 {:.0} ms   抖动 {:.0} ms",
                    l.ms, l.average, l.jitter
                ));
            }
        }
        Some((text, Color::srgb_u8(rgb[0], rgb[1], rgb[2])))
    }
    pub fn leave(&self) {
        self.0.lock().unwrap().leave = true;
    }
    pub fn frame(&self) -> (u32, Option<WireFrame>) {
        let mut t = self.0.lock().unwrap();
        (t.epoch, t.frame.take())
    }
    pub fn send(&self, msg: String) {
        let mut t = self.0.lock().unwrap();
        if t.epoch > 0 && t.pending.len() < 64 {
            t.pending.push(msg);
        }
    }
}
#[cfg(test)]
impl Bridge {
    pub(crate) fn mock(epoch: u32) -> Self {
        Self(Arc::new(Mutex::new(Transport {
            epoch,
            ..Default::default()
        })))
    }
    pub(crate) fn inject(
        &self,
        epoch: u32,
        tick: u64,
        ack: u32,
        snapshot: crate::multiplayer::Snapshot,
    ) {
        let mut t = self.0.lock().unwrap();
        t.epoch = epoch;
        t.frame = Some((tick, ack, Box::new(snapshot)));
    }
    pub(crate) fn take_pending(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap().pending)
    }
}
type Result<T> = std::result::Result<T, String>;

struct Api {
    agent: ureq::Agent,
    cookie: String,
}
impl Api {
    fn request(&mut self, route: &str, body: Option<Value>) -> Result<Value> {
        if !valid_origin(ORIGIN) {
            return Err("此版本未接入联网服务，请使用正式客户端。".into());
        }
        let url = format!("{ORIGIN}/api/{route}");
        let mut r = if let Some(data) = body {
            self.agent
                .post(&url)
                .header("cookie", &self.cookie)
                .header("x-swordman", "1")
                .send_json(data)
        } else {
            self.agent.get(&url).header("cookie", &self.cookie).call()
        }
        .map_err(|_| "无法连接服务器")?;
        if let Some(cookie) = r
            .headers()
            .get("set-cookie")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(';').next())
        {
            self.cookie = cookie.to_owned();
        }
        if r.status().as_u16() == 401 {
            self.cookie.clear();
        }
        let value: Value = r.body_mut().read_json().map_err(|_| "服务器响应格式错误")?;
        if !r.status().is_success() {
            return Err(value["error"].as_str().unwrap_or("请求失败").into());
        }
        Ok(value)
    }
    fn execute(
        &mut self,
        cmd: Command,
        out: &mpsc::Sender<Event>,
        leave: &Shared,
    ) -> Result<Event> {
        match cmd {
            Command::Login(username, password, register) => {
                self.request(
                    if register { "register" } else { "login" },
                    Some(json!({ "username":username, "password":password })),
                )?;
            }
            Command::Logout => {
                self.request("logout", Some(json!({})))?;
                self.cookie.clear();
                return Ok(Event::SignedOut);
            }
            Command::Create(slot, name, school) => {
                self.request(
                    "characters",
                    Some(json!({"slot":slot,"name":name,"school":school})),
                )?;
            }
            Command::Select(id, confirm) => {
                let pass = self.request("play", Some(json!({"id":id,"confirm":confirm})))?;
                if let Some(epoch) = pass["confirm"].as_i64() {
                    return Ok(Event::Confirm(id, epoch as i32));
                }
                let ticket = pass["ticket"].as_str().ok_or("缺少连接票据")?;
                self.connect(ticket, out, leave)?;
            }
        }
        self.roster()
    }
    fn roster(&mut self) -> Result<Event> {
        let data = self.request("characters", None)?;
        Ok(Event::Roster(
            serde_json::from_value(data).map_err(|_| "无法读取名册")?,
        ))
    }
    fn connect(&self, ticket: &str, out: &mpsc::Sender<Event>, leave: &Shared) -> Result<()> {
        let mut req = format!("{}/ws", ORIGIN.replacen("http", "ws", 1))
            .into_client_request()
            .map_err(|_| "服务地址错误")?;
        req.headers_mut()
            .insert("cookie", self.cookie.parse().map_err(|_| "请重新登录")?);
        let (mut ws, _) = connect_with_config(req, None, 0).map_err(|_| "无法建立联机连接")?;
        let stream = match ws.get_mut() {
            MaybeTlsStream::Plain(t) => t,
            MaybeTlsStream::Rustls(t) => &t.sock,
            _ => return Err("不支持的连接".into()),
        };
        stream.set_nodelay(true).map_err(|_| "连接错误")?;
        stream
            .set_read_timeout(Some(Duration::from_millis(4)))
            .map_err(|_| "连接错误")?;
        stream
            .set_write_timeout(Some(Duration::from_secs(3)))
            .map_err(|_| "连接错误")?;
        let mut link = Link::new();
        let closed = "连接中断，请重新选择角色";
        ws.send(Message::text(link.join(ticket.into())))
            .map_err(|_| closed)?;
        let mut ready = false;
        let mut last = Instant::now();
        let mut nonce = 0u32;
        let mut heartbeat = last;
        let mut awaiting = false;
        let set_nonblocking =
            |ws: &mut tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>, nb: bool| {
                match ws.get_mut() {
                    MaybeTlsStream::Plain(t) => t.set_nonblocking(nb),
                    MaybeTlsStream::Rustls(t) => t.sock.set_nonblocking(nb),
                    _ => Ok(()),
                }
            };
        loop {
            let mut latest_frame = String::new();
            let mut draining = false;
            for i in 0..32 {
                match ws.read() {
                    Ok(message @ (Message::Text(_) | Message::Binary(_))) => {
                        match message {
                            Message::Text(text) => link.receive(text.as_str())?,
                            Message::Binary(packet) => link.binary(&packet)?,
                            _ => unreachable!(),
                        }
                        last = Instant::now();
                        if awaiting && link.pong == nonce {
                            awaiting = false;
                            leave
                                .lock()
                                .unwrap()
                                .latency
                                .observe(last, last.duration_since(heartbeat));
                        }
                        if !ready {
                            if draining {
                                let _ = set_nonblocking(&mut ws, false);
                                draining = false;
                            }
                            *leave.lock().unwrap() = Transport::default();
                            ws.send(Message::text(r#"{"kind":"EnterMotion"}"#))
                                .map_err(|_| closed)?;
                            ready = true;
                            break;
                        }
                        let data = link.take_frame();
                        if !data.is_empty() {
                            latest_frame = data;
                        }
                        if i == 0 {
                            set_nonblocking(&mut ws, true).map_err(|_| closed)?;
                            draining = true;
                        }
                    }
                    Ok(Message::Close(_)) => return Err(closed.into()),
                    Ok(_) => {
                        if !draining {
                            break;
                        }
                    }
                    Err(tungstenite::Error::Io(e))
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        break;
                    }
                    Err(_) => return Err(closed.into()),
                }
            }
            if draining {
                set_nonblocking(&mut ws, false).map_err(|_| closed)?;
            }
            if !latest_frame.is_empty() {
                // Decode on the transport thread, outside the critical section.
                // Only the newest complete picture in a burst crosses into ECS.
                match serde_json::from_str::<crate::multiplayer::Snapshot>(&latest_frame) {
                    Ok(frame) => {
                        let parsed = Box::new(frame);
                        let mut t = leave.lock().unwrap();
                        if t.epoch == 0 {
                            out.send(Event::Connected).map_err(|_| closed)?;
                        }
                        t.latency.last = Some(last);
                        t.epoch = link.epoch;
                        let obsolete = t.frame.replace((link.tick, link.ack, parsed));
                        drop(t);
                        drop(obsolete);
                    }
                    Err(e) => error!("World frame rejected: {e}"),
                }
            }
            if last.elapsed() > Duration::from_secs(8) {
                return Err("连接超时".into());
            }
            if !ready {
                continue;
            }
            let (stop, pending) = {
                let mut t = leave.lock().unwrap();
                (t.leave, std::mem::take(&mut t.pending))
            };
            for msg in pending {
                ws.send(Message::text(msg)).map_err(|_| closed)?;
            }
            if stop {
                let _ = ws.close(None);
                return Ok(());
            }
            if nonce == 0
                || heartbeat.elapsed() >= Duration::from_secs(if awaiting { 4 } else { 1 })
            {
                awaiting = true;
                nonce = nonce.wrapping_add(1);
                ws.send(Message::text(link.ping(nonce)))
                    .map_err(|_| closed)?;
                heartbeat = Instant::now();
            }
        }
    }
}

fn worker(rx: mpsc::Receiver<Command>, tx: mpsc::Sender<Event>, leave: Shared) {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .build();
    let mut api = Api {
        agent: config.into(),
        cookie: String::new(),
    };
    for cmd in rx {
        let auth_request = matches!(cmd, Command::Login(..));
        let create_slot = match cmd {
            Command::Create(slot, ..) => Some(slot),
            _ => None,
        };
        let event = match api.execute(cmd, &tx, &leave) {
            Ok(event) => event,
            Err(reason) => {
                if auth_request {
                    Event::AuthFailed(reason)
                } else if let Some(slot) = create_slot
                    && !api.cookie.is_empty()
                {
                    Event::CreateFailed(slot, reason)
                } else {
                    let restore = if api.cookie.is_empty() {
                        Event::SignedOut
                    } else {
                        api.roster().unwrap_or(Event::SignedOut)
                    };
                    let _ = tx.send(restore);
                    Event::Error(reason)
                }
            }
        };
        *leave.lock().unwrap() = Transport::default();
        if tx.send(event).is_err() {
            break;
        }
    }
}

pub(super) fn valid_username(raw: &str) -> std::result::Result<String, &'static str> {
    let name = raw.trim();
    if !(3..=32).contains(&name.len())
        || !name
            .bytes()
            .all(|v| v.is_ascii_alphanumeric() || matches!(v, b'-' | b'_'))
    {
        return Err("账号须为 3–32 位英文字母、数字、_ 或 -");
    }
    Ok(name.to_owned())
}

pub(super) fn valid_password(raw: &str) -> bool {
    (12..=128).contains(&raw.chars().count()) && !raw.trim().is_empty()
}

pub(super) fn ime_position(window_size: Vec2, name: &str, preedit: &str) -> Vec2 {
    let w = window_size.x.max(1.0);
    let h = window_size.y.max(1.0);
    let u = w.min(h) / 756.0;
    let x0 = 0.08 * w;
    let y0 = (h - 586.0 * u) * 0.5;
    let cols: f32 = name
        .chars()
        .chain(preedit.chars())
        .map(|c| if c.is_ascii() { 0.55 } else { 1.0 })
        .sum();
    Vec2::new(x0 + (100.0 + cols * 20.0).min(360.0) * u, y0 + 294.0 * u)
}

fn push_limited(target: &mut String, text: &str, max_chars: usize) -> bool {
    let current = target.chars().count();
    if current >= max_chars {
        return false;
    }
    let before = target.len();
    target.extend(text.chars().take(max_chars - current));
    target.len() != before
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Modifiers {
    pub(crate) ctrl: bool,
    pub(crate) super_key: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
}

impl Modifiers {
    pub(crate) fn read(
        keys: &ButtonInput<KeyCode>,
        logical: Option<&ButtonInput<bevy::input::keyboard::Key>>,
    ) -> Self {
        use bevy::input::keyboard::Key;
        Self {
            ctrl: keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
                || logical.is_some_and(|l| l.pressed(Key::Control)),
            super_key: keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight])
                || logical.is_some_and(|l| l.pressed(Key::Super)),
            alt: keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight])
                || logical.is_some_and(|l| l.pressed(Key::Alt)),
            shift: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
                || logical.is_some_and(|l| l.pressed(Key::Shift)),
        }
    }

    pub(crate) fn command(self) -> bool {
        if cfg!(target_os = "macos") {
            self.super_key && !self.ctrl
        } else {
            self.ctrl && !self.super_key
        }
    }

    pub(crate) fn shortcut(self) -> bool {
        let alt_gr = self.ctrl && self.alt && !self.super_key;
        (self.ctrl || self.super_key || self.alt) && !alt_gr
    }

    pub(crate) fn is_paste(self, ev: &KeyboardInput) -> bool {
        use bevy::input::keyboard::Key;
        let is_v = ev.key_code == KeyCode::KeyV
            || matches!(&ev.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("v"));
        matches!(ev.logical_key, Key::Paste)
            || (self.command() && !self.alt && is_v)
            || (!cfg!(target_os = "macos")
                && self.shift
                && !self.ctrl
                && !self.alt
                && !self.super_key
                && ev.key_code == KeyCode::Insert)
    }

    pub(crate) fn is_clear(self, ev: &KeyboardInput) -> bool {
        self.command() && ev.key_code == KeyCode::Backspace
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Account,
    Password,
    Repeat,
    Pick,
    Create(u8),
    Confirm(String, i32),
    Waiting,
    Connected,
}

#[derive(Resource)]
struct Panel {
    tx: mpsc::Sender<Command>,
    inbox: Mutex<mpsc::Receiver<Event>>,
    register: bool,
    repeat: String,
    step: Step,
    user: String,
    password: String,
    name: String,
    preedit: String,
    roles: Vec<Value>,
    class_index: usize,
    notice: String,
}

impl Panel {
    fn send(&mut self, cmd: Command) {
        self.preedit.clear();
        self.step = Step::Waiting;
        self.notice.clear();
        if self.tx.send(cmd).is_err() {
            self.notice = "连接线程已退出，请重启客户端".into();
        }
    }

    fn field_mut(&mut self) -> Option<(&mut String, usize, bool)> {
        match self.step {
            Step::Account => Some((&mut self.user, 64, true)),
            Step::Password => Some((&mut self.password, 256, false)),
            Step::Repeat => Some((&mut self.repeat, 256, false)),
            Step::Create(_) => Some((&mut self.name, 32, true)),
            _ => None,
        }
    }

    fn insert(&mut self, raw: &str) {
        let clean = crate::login::strip_controls(raw);
        if clean.is_empty() {
            return;
        }
        let Some((field, limit, _)) = self.field_mut() else {
            return;
        };
        if push_limited(field, &clean, limit) {
            self.notice.clear();
        }
    }

    fn paste(&mut self, raw: &str) {
        let Some((field, limit, trim)) = self.field_mut() else {
            return;
        };
        let normalized = if trim { raw.trim() } else { raw };
        let clean = crate::login::strip_controls(normalized);
        if clean.is_empty() {
            return;
        }
        if push_limited(field, &clean, limit) {
            self.notice.clear();
        }
    }

    fn clear_active_field(&mut self) {
        if let Some((field, _, _)) = self.field_mut()
            && !field.is_empty()
        {
            field.clear();
            self.notice.clear();
        }
    }

    fn tab(&mut self, back: bool) {
        self.step = match self.step {
            Step::Account if self.register && back => Step::Repeat,
            Step::Account => Step::Password,
            Step::Password if back => Step::Account,
            Step::Password if self.register => Step::Repeat,
            Step::Password => Step::Account,
            Step::Repeat if back => Step::Password,
            Step::Repeat => Step::Account,
            Step::Create(_) => {
                self.class_index = (self.class_index + 1) % class_count();
                return;
            }
            _ => return,
        };
    }

    fn submit_auth(&mut self) {
        if self.register {
            if let Err(why) = valid_username(&self.user) {
                self.step = Step::Account;
                self.notice = why.into();
                return;
            }
            if !valid_password(&self.password) {
                self.step = Step::Password;
                self.notice = "密码须为 12–128 位字符".into();
                return;
            }
            if self.repeat.is_empty() {
                self.step = Step::Repeat;
                self.notice = "请再次输入密码进行确认".into();
                return;
            }
            if self.password != self.repeat {
                self.repeat.clear();
                self.step = Step::Repeat;
                self.notice = "两次输入的密码不一致，请重新确认".into();
                return;
            }
            self.send(Command::Login(
                self.user.trim().to_owned(),
                self.password.clone(),
                true,
            ));
        } else {
            if self.user.trim().is_empty() {
                self.step = Step::Account;
                self.notice = "请输入账号".into();
                return;
            }
            if self.password.is_empty() {
                self.step = Step::Password;
                self.notice = "请输入密码".into();
                return;
            }
            self.send(Command::Login(
                self.user.trim().to_owned(),
                self.password.clone(),
                false,
            ));
        }
    }

    fn apply_event(&mut self, msg: Event) {
        self.notice.clear();
        match msg {
            Event::SignedOut => {
                self.step = Step::Account;
                self.register = false;
                self.password.clear();
                self.repeat.clear();
                self.preedit.clear();
                self.roles.clear();
            }
            Event::Connected => {
                self.password.clear();
                self.repeat.clear();
                self.preedit.clear();
                self.step = Step::Connected;
            }
            Event::Confirm(id, epoch) => self.step = Step::Confirm(id, epoch),
            Event::Roster(rows) => {
                self.password.clear();
                self.repeat.clear();
                self.preedit.clear();
                self.roles = rows;
                self.step = Step::Pick;
            }
            Event::AuthFailed(e) => {
                self.preedit.clear();
                if self.register {
                    if e.contains("密码") {
                        self.password.clear();
                        self.repeat.clear();
                        self.step = Step::Password;
                    } else {
                        self.step = Step::Account;
                    }
                } else {
                    self.password.clear();
                    self.step = Step::Password;
                }
                self.notice = e;
            }
            Event::CreateFailed(slot, e) => {
                self.preedit.clear();
                self.step = Step::Create(slot);
                self.notice = e;
            }
            Event::Error(e) => self.notice = e,
        }
    }

    fn input_with_mods(&mut self, key: KeyCode, chars: &str, shift: bool, repeat: bool) {
        use KeyCode::*;
        match self.step.clone() {
            Step::Account | Step::Password | Step::Repeat | Step::Create(_) => {
                if matches!(key, Enter | NumpadEnter | Tab) {
                    if repeat {
                        return;
                    }
                    if key == Tab {
                        self.tab(shift);
                        return;
                    }
                    match self.step {
                        Step::Account => self.step = Step::Password,
                        Step::Password if self.register => self.step = Step::Repeat,
                        Step::Password | Step::Repeat => self.submit_auth(),
                        Step::Create(slot) => match game_core::validate_name(&self.name) {
                            Ok(name) => {
                                self.send(Command::Create(slot, name, CLASSES[self.class_index]))
                            }
                            Err(why) => self.notice = why,
                        },
                        _ => (),
                    }
                    return;
                }
                if key == Escape {
                    if repeat {
                        return;
                    }
                    self.preedit.clear();
                    self.notice.clear();
                    if matches!(self.step, Step::Create(_)) {
                        self.step = Step::Pick;
                    } else {
                        self.step = Step::Account;
                        self.password.clear();
                        self.repeat.clear();
                        self.register = false;
                    }
                    return;
                }
                if key == Backspace {
                    if let Some((field, _, _)) = self.field_mut()
                        && field.pop().is_some()
                    {
                        self.notice.clear();
                    }
                } else {
                    self.insert(chars);
                }
            }
            Step::Pick => {
                if repeat {
                    return;
                }
                let slot = match key {
                    Digit1 => 1,
                    Digit2 => 2,
                    Digit3 => 3,
                    Digit4 => 4,
                    Digit5 => 5,
                    Digit6 => 6,
                    Escape => {
                        self.send(Command::Logout);
                        return;
                    }
                    _ => return,
                };
                if let Some(role) = self.roles.iter().find(|r| r["slot"] == slot) {
                    self.send(Command::Select(
                        role["id"].as_str().unwrap_or_default().into(),
                        None,
                    ))
                } else {
                    self.name.clear();
                    self.preedit.clear();
                    self.class_index = 0;
                    self.notice.clear();
                    self.step = Step::Create(slot);
                }
            }
            Step::Confirm(id, epoch) => {
                if repeat {
                    return;
                }
                match key {
                    Enter | NumpadEnter => self.send(Command::Select(id, Some(epoch))),
                    Escape => self.step = Step::Pick,
                    _ => (),
                }
            }
            _ => (),
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Keyboard<'w, 's> {
    events: MessageReader<'w, 's, KeyboardInput>,
    ime: MessageReader<'w, 's, bevy::window::Ime>,
    logical_keys: Option<Res<'w, ButtonInput<bevy::input::keyboard::Key>>>,
    clipboard: Option<ResMut<'w, bevy::clipboard::Clipboard>>,
    composing: Local<'s, bool>,
}

fn update(
    mut panel: ResMut<Panel>,
    mut keyboard: Keyboard,
    mut window: Single<&mut Window>,
    buttons: Query<(&lobby::Control, &bevy::ui::RelativeCursorPosition, &Node)>,
    (mut keys, mut mouse): (
        ResMut<ButtonInput<KeyCode>>,
        ResMut<ButtonInput<MouseButton>>,
    ),
    (time, mut exit): (Res<Time<Real>>, MessageWriter<AppExit>),
) {
    let was_connected = panel.step == Step::Connected;
    let messages: Vec<_> = panel.inbox.lock().unwrap().try_iter().collect();
    for msg in messages {
        panel.apply_event(msg);
    }
    if panel.step == Step::Connected {
        if !was_connected {
            window.ime_enabled = false;
            panel.preedit.clear();
            *keyboard.composing = false;
            keyboard.ime.clear();
            keyboard.events.clear();
        }
        return;
    }

    use bevy::window::Ime;
    let want_ime = matches!(panel.step, Step::Create(_));
    if window.ime_enabled != want_ime {
        window.ime_enabled = want_ime;
    }
    if want_ime {
        window.ime_position = ime_position(window.resolution.size(), &panel.name, &panel.preedit);
    } else if !panel.preedit.is_empty() || *keyboard.composing {
        panel.preedit.clear();
        *keyboard.composing = false;
    }

    let was_composing = *keyboard.composing || !panel.preedit.is_empty();
    let mut ime_busy = was_composing;
    for event in keyboard.ime.read() {
        match event {
            Ime::Commit { value, .. } if want_ime => {
                panel.preedit.clear();
                *keyboard.composing = false;
                ime_busy = true;
                panel.insert(value);
            }
            Ime::Preedit { value, .. } if want_ime => {
                panel.preedit = crate::login::strip_controls(value);
                *keyboard.composing = !panel.preedit.is_empty();
                ime_busy = true;
            }
            Ime::Disabled { .. } => {
                if *keyboard.composing || !panel.preedit.is_empty() {
                    ime_busy = true;
                }
                panel.preedit.clear();
                *keyboard.composing = false;
            }
            Ime::Enabled { .. } => {
                panel.preedit.clear();
            }
            _ => (),
        }
    }

    let mods = Modifiers::read(&keys, keyboard.logical_keys.as_deref());
    for ev in keyboard.events.read() {
        if ime_busy || !ev.state.is_pressed() {
            continue;
        }
        if mods.is_paste(ev) {
            if !ev.repeat
                && let Some(clipboard) = keyboard.clipboard.as_deref_mut()
                && let Some(Ok(text)) = clipboard.fetch_text().poll_result()
            {
                panel.paste(&text);
            }
            continue;
        }
        if mods.is_clear(ev) {
            panel.clear_active_field();
            continue;
        }
        let chars = if mods.shortcut() {
            ""
        } else {
            ev.text
                .as_deref()
                .or_else(|| match &ev.logical_key {
                    bevy::input::keyboard::Key::Character(s) => Some(s.as_str()),
                    _ => None,
                })
                .unwrap_or_default()
        };
        panel.input_with_mods(ev.key_code, chars, mods.shift, ev.repeat);
    }

    if !ime_busy
        && mouse.just_pressed(MouseButton::Left)
        && let Some((control, _, _)) = buttons.iter().find(|(control, c, node)| {
            node.display != Display::None
                && c.cursor_over
                && !matches!(control, lobby::Control::Hint | lobby::Control::Notice)
        })
    {
        if *control == lobby::Control::Offline {
            if panel.step != Step::Waiting {
                match std::env::current_exe()
                    .and_then(|exe| std::process::Command::new(exe).spawn())
                {
                    Ok(_) => {
                        exit.write(AppExit::Success);
                    }
                    Err(_) => panel.notice = "无法启动单机江湖".into(),
                }
            }
        } else {
            panel.click(*control, time.elapsed().subsec_nanos() as usize);
        }
    }
    keys.reset_all();
    mouse.reset_all();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        input::{ButtonState, InputPlugin, keyboard::Key},
        input_focus::{InputDispatchPlugin, InputFocus, InputFocusPlugin},
        window::{Ime, PrimaryWindow},
    };

    fn test_panel() -> (Panel, mpsc::Receiver<Command>, mpsc::Sender<Event>) {
        let (tx, rx) = mpsc::channel();
        let (etx, erx) = mpsc::channel();
        (
            Panel {
                tx,
                inbox: Mutex::new(erx),
                register: false,
                repeat: String::new(),
                step: Step::Account,
                user: String::new(),
                password: String::new(),
                name: String::new(),
                preedit: String::new(),
                roles: vec![],
                class_index: 0,
                notice: String::new(),
            },
            rx,
            etx,
        )
    }

    fn key_event(
        window: Entity,
        key_code: KeyCode,
        logical_key: Key,
        state: ButtonState,
        text: Option<&str>,
        repeat: bool,
    ) -> KeyboardInput {
        KeyboardInput {
            key_code,
            logical_key,
            state,
            text: text.map(Into::into),
            repeat,
            window,
        }
    }

    #[test]
    fn auth_tab_validation_and_non_destructive_error_recovery() {
        let (mut p, rx, _etx) = test_panel();
        p.register = true;

        // Forward and backward Tab across Account / Password / Repeat.
        p.input_with_mods(KeyCode::Tab, "", false, false);
        assert_eq!(p.step, Step::Password);
        p.input_with_mods(KeyCode::Tab, "", false, false);
        assert_eq!(p.step, Step::Repeat);
        p.input_with_mods(KeyCode::Tab, "", false, false);
        assert_eq!(p.step, Step::Account);
        p.input_with_mods(KeyCode::Tab, "", true, false);
        assert_eq!(p.step, Step::Repeat);
        p.input_with_mods(KeyCode::Tab, "", true, false);
        assert_eq!(p.step, Step::Password);

        // Frontend validation keeps already entered fields and focuses the offending one.
        p.user = "ab".into();
        p.password = "123456789012".into();
        p.repeat = "123456789012".into();
        p.submit_auth();
        assert_eq!(p.step, Step::Account);
        assert!(p.notice.contains("账号"));
        assert_eq!(p.password, "123456789012");

        p.user = "yangshifu".into();
        p.password = "short".into();
        p.submit_auth();
        assert_eq!(p.step, Step::Password);
        assert!(p.notice.contains("密码"));

        p.password = "123456789012".into();
        p.repeat.clear();
        p.submit_auth();
        assert_eq!(p.step, Step::Repeat);
        assert!(p.notice.contains("确认"));

        p.repeat = "123456789013".into();
        p.submit_auth();
        assert_eq!(p.step, Step::Repeat);
        assert!(p.repeat.is_empty());
        assert_eq!(p.password, "123456789012");
        assert!(p.notice.contains("不一致"));

        p.repeat = "123456789012".into();
        p.submit_auth();
        assert_eq!(p.step, Step::Waiting);
        assert!(
            matches!(rx.try_recv(), Ok(Command::Login(u, pw, true)) if u == "yangshifu" && pw == "123456789012")
        );

        // Duplicate account error keeps register mode and entered passwords intact.
        p.apply_event(Event::AuthFailed("账号、角色名或栏位已被使用".into()));
        assert!(p.register);
        assert_eq!(p.step, Step::Account);
        assert_eq!(p.password, "123456789012");
        assert_eq!(p.repeat, "123456789012");

        // Login error stays in login mode, clears password, focuses Password.
        p.register = false;
        p.apply_event(Event::AuthFailed("账号或密码错误".into()));
        assert!(!p.register);
        assert_eq!(p.step, Step::Password);
        assert!(p.password.is_empty());

        // Create failure keeps Create(slot) and the entered Chinese name.
        p.step = Step::Create(3);
        p.name = "青墨剑客".into();
        p.apply_event(Event::CreateFailed(3, "账号、角色名或栏位已被使用".into()));
        assert_eq!(p.step, Step::Create(3));
        assert_eq!(p.name, "青墨剑客");
    }

    #[test]
    fn paste_and_repeat_backspace_and_modifiers_behave_correctly() {
        let (mut p, _rx, _etx) = test_panel();
        p.step = Step::Create(1);
        p.paste("　萧晚照\r\n");
        assert_eq!(p.name, "萧晚照");
        p.input_with_mods(KeyCode::Backspace, "", false, true);
        assert_eq!(p.name, "萧晚");
        p.input_with_mods(KeyCode::Enter, "", false, true);
        assert_eq!(p.step, Step::Create(1));
        p.clear_active_field();
        assert!(p.name.is_empty());

        p.step = Step::Account;
        p.paste("\t sword_01 \r\n");
        assert_eq!(p.user, "sword_01");

        // Password paste keeps intentional internal spaces while stripping CRLF/tabs.
        p.step = Step::Password;
        p.paste("pass word\r\n\t1234");
        assert_eq!(p.password, "pass word1234");

        // Platform paste and clear shortcut checks.
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut logical = ButtonInput::<Key>::default();
        if cfg!(target_os = "macos") {
            keys.press(KeyCode::SuperLeft);
            logical.press(Key::Super);
        } else {
            keys.press(KeyCode::ControlLeft);
            logical.press(Key::Control);
        }
        let mods = Modifiers::read(&keys, Some(&logical));
        let v_ev = key_event(
            Entity::PLACEHOLDER,
            KeyCode::KeyV,
            Key::Character("v".into()),
            ButtonState::Pressed,
            Some("v"),
            false,
        );
        assert!(mods.is_paste(&v_ev));
        assert!(mods.shortcut());

        let bs_ev = key_event(
            Entity::PLACEHOLDER,
            KeyCode::Backspace,
            Key::Backspace,
            ButtonState::Pressed,
            None,
            false,
        );
        assert!(mods.is_clear(&bs_ev));

        // Resetting ButtonInput<KeyCode> (as update does each frame) must preserve held modifier via ButtonInput<Key>.
        keys.reset_all();
        let next_frame_mods = Modifiers::read(&keys, Some(&logical));
        assert!(next_frame_mods.is_paste(&v_ev));
        assert!(next_frame_mods.shortcut());

        // AltGr (Ctrl + Alt without Super) is allowed to produce printable text.
        let mut altgr_keys = ButtonInput::<KeyCode>::default();
        altgr_keys.press(KeyCode::ControlLeft);
        altgr_keys.press(KeyCode::AltLeft);
        assert!(!Modifiers::read(&altgr_keys, None).shortcut());

        let paste_key_ev = key_event(
            Entity::PLACEHOLDER,
            KeyCode::Insert,
            Key::Paste,
            ButtonState::Pressed,
            None,
            false,
        );
        assert!(Modifiers::default().is_paste(&paste_key_ev));
    }

    #[test]
    fn text_input_plugin_does_not_override_ime_and_ime_commit_enters_chinese() {
        let mut app = App::new();
        app.add_plugins((
            bevy::time::TimePlugin,
            InputPlugin,
            InputFocusPlugin,
            InputDispatchPlugin,
            bevy::clipboard::ClipboardPlugin,
            bevy::ui_widgets::TextInputPlugin,
        ))
        .init_resource::<bevy::ui::UiScale>()
        .init_resource::<bevy::picking::events::PointerState>()
        .add_message::<Ime>()
        .add_message::<bevy::picking::events::PointerRelease>()
        .configure_sets(
            PreUpdate,
            bevy::ui::UiSystems::Focus.after(bevy::input::InputSystems),
        );

        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let (mut p, _rx, etx) = test_panel();
        p.step = Step::Create(1);
        app.insert_resource(p);
        app.add_systems(
            PreUpdate,
            update
                .in_set(OnlineInput)
                .after(bevy::ui::UiSystems::Focus)
                .after(bevy::ui_widgets::ImeSystems::HandleEvents),
        );

        // Create step keeps window.ime_enabled == true even with TextInputPlugin running.
        app.update();
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
        assert_eq!(app.world().resource::<InputFocus>().get(), Some(window));

        // Preedit blocks Enter from submitting early and updates panel.preedit.
        app.world_mut().write_message(Ime::Preedit {
            window,
            value: "qingmo".into(),
            cursor: Some((6, 6)),
        });
        app.world_mut().write_message(key_event(
            window,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Pressed,
            Some("\r"),
            false,
        ));
        app.update();
        assert_eq!(app.world().resource::<Panel>().preedit, "qingmo");
        assert_eq!(app.world().resource::<Panel>().step, Step::Create(1));

        // Commit clears preedit, inserts Chinese text, and blocks same-frame Enter.
        app.world_mut().write_message(Ime::Commit {
            window,
            value: "青墨剑客".into(),
        });
        app.world_mut().write_message(key_event(
            window,
            KeyCode::Enter,
            Key::Enter,
            ButtonState::Pressed,
            Some("\r"),
            false,
        ));
        app.update();
        assert_eq!(app.world().resource::<Panel>().name, "青墨剑客");
        assert!(app.world().resource::<Panel>().preedit.is_empty());
        assert_eq!(app.world().resource::<Panel>().step, Step::Create(1));

        // Holding Ctrl on frame 1 and pressing V on frame 2 does not leak 'v' into the name field,
        // and pastes from the OS clipboard when available (e.g. under Xvfb).
        let clipboard_ok = app
            .world_mut()
            .resource_mut::<bevy::clipboard::Clipboard>()
            .set_text("　萧晚照\r\n")
            .is_ok();
        if clipboard_ok {
            app.world_mut().resource_mut::<Panel>().name.clear();
        }
        let (mod_code, mod_key) = if cfg!(target_os = "macos") {
            (KeyCode::SuperLeft, Key::Super)
        } else {
            (KeyCode::ControlLeft, Key::Control)
        };
        app.world_mut().write_message(key_event(
            window,
            mod_code,
            mod_key.clone(),
            ButtonState::Pressed,
            None,
            false,
        ));
        app.update();
        app.world_mut().write_message(key_event(
            window,
            KeyCode::KeyV,
            Key::Character("v".into()),
            ButtonState::Pressed,
            Some("v"),
            false,
        ));
        app.update();
        app.world_mut().write_message(key_event(
            window,
            mod_code,
            mod_key,
            ButtonState::Released,
            None,
            false,
        ));
        app.update();
        if clipboard_ok {
            assert_eq!(app.world().resource::<Panel>().name, "萧晚照");
        } else {
            assert_eq!(app.world().resource::<Panel>().name, "青墨剑客");
        }
        assert!(!app.world().resource::<Panel>().name.contains('v'));

        // Account, Password, Repeat, Pick, and Connected must keep IME disabled.
        for step in [Step::Account, Step::Password, Step::Repeat, Step::Pick] {
            app.world_mut().resource_mut::<Panel>().step = step;
            app.update();
            assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
        }

        app.world_mut().resource_mut::<Panel>().step = Step::Create(1);
        app.update();
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
        etx.send(Event::Connected).unwrap();
        app.update();
        assert_eq!(app.world().resource::<Panel>().step, Step::Connected);
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
    }
}

#[test]
fn connection_badge_uses_measured_rtt_and_expires_stale_frames() {
    let b = Bridge::mock(1);
    assert!(b.status(false, 2).is_none());
    let now = Instant::now();
    {
        let mut t = b.0.lock().unwrap();
        t.latency.last = Some(now);
        t.latency.observe(now, Duration::from_millis(40));
        t.latency.observe(now, Duration::from_millis(80));
    }
    let status = b.status(true, 2).unwrap().0;
    assert!(status.contains("2 线") && status.contains("50 ms") && status.contains("抖动 10 ms"));
    b.0.lock().unwrap().latency.last = Some(now - Duration::from_secs(2));
    assert_eq!(b.status(false, 2).unwrap().0, "连接不稳定");
    b.0.lock().unwrap().epoch = 0;
    assert!(b.status(false, 2).is_none());
}

/// Play locally captured Realm snapshots through the real online decoder and
/// presentation systems, without opening a network or reading the user's account.
#[cfg(debug_assertions)]
fn replay(app: &mut App) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let id = usize::from(std::env::args().any(|s| s == "--observer"));
    let dir = format!("target/archer-{id}");
    std::fs::create_dir_all(&dir).unwrap();
    let raw = std::fs::read(format!("{dir}.json")).unwrap();
    let frames: Vec<(u64, u32, String)> = serde_json::from_slice(&raw).unwrap();
    app.insert_resource(Bridge(default()))
        .insert_resource(crate::demo::Recording::Battle)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            crate::demo::interval(),
        ))
        .add_systems(
            First,
            move |mut cmd: Commands,
                  link: Res<Bridge>,
                  mut step: Local<usize>,
                  pending: Query<(), With<Screenshot>>,
                  mut exit: MessageWriter<AppExit>| {
                let n = *step;
                *step += 1;
                let t = n.saturating_sub(55);
                if t >= 54 {
                    if pending.is_empty() {
                        exit.write(AppExit::Success);
                    }
                    return;
                }
                let (tick, ack, data) = frames
                    .iter()
                    .rev()
                    .find(|(k, _, _)| *k <= t as u64 * 2 + 3)
                    .unwrap_or(&frames[0]);
                let mut bus = link.0.lock().unwrap();
                bus.epoch = 1;
                bus.pending.clear();
                bus.frame = Some((*tick, *ack, Box::new(serde_json::from_str(data).unwrap())));
                if n >= 55 {
                    cmd.spawn(Screenshot::primary_window())
                        .observe(save_to_disk(format!("{dir}/{t:03}.png")));
                }
            },
        );
}
