//! Native account controls overlay the original game until the first server frame.
use crate::character::School;
use bevy::{input::keyboard::KeyboardInput, prelude::*};
use online::Link;
const CLASSES: &[School] = &[School::Swordsman];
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

pub fn install(app: &mut App) {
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
                .after(bevy::ui::UiSystems::Focus)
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
    Error(String),
    SignedOut,
}
pub(crate) type WireFrame = (u64, u32, Box<crate::multiplayer::Snapshot>);

#[derive(Default)]
struct Transport {
    epoch: u32,
    frame: Option<WireFrame>,
    pending: Vec<String>,
    leave: bool,
}
type Shared = Arc<Mutex<Transport>>;
#[derive(Resource)]
pub(crate) struct Bridge(Shared);
impl Bridge {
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
        loop {
            match ws.read() {
                Ok(message @ (Message::Text(_) | Message::Binary(_))) => {
                    match message {
                        Message::Text(text) => link.receive(text.as_str())?,
                        Message::Binary(packet) => link.binary(&packet)?,
                        _ => unreachable!(),
                    }
                    last = Instant::now();
                    if !ready {
                        *leave.lock().unwrap() = Transport::default();
                        ws.send(Message::text(r#"{"kind":"EnterMotion"}"#))
                            .map_err(|_| closed)?;
                        ready = true;
                    }
                    let data = link.take_frame();
                    if !data.is_empty() {
                        // Decode on the transport thread, outside the critical
                        // section. Only the newest complete picture crosses into ECS.
                        let parsed =
                            match serde_json::from_str::<crate::multiplayer::Snapshot>(&data) {
                                Ok(frame) => Box::new(frame),
                                Err(e) => {
                                    error!("World frame rejected: {e}");
                                    continue;
                                }
                            };
                        let mut t = leave.lock().unwrap();
                        if t.epoch == 0 {
                            out.send(Event::Connected).map_err(|_| closed)?;
                        }
                        t.epoch = link.epoch;
                        let obsolete = t.frame.replace((link.tick, link.ack, parsed));
                        drop(t);
                        drop(obsolete);
                    }
                }
                Ok(Message::Close(_)) => return Err(closed.into()),
                Ok(_) => (),
                Err(tungstenite::Error::Io(e))
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => return Err(closed.into()),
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
            if heartbeat.elapsed() >= Duration::from_secs(3) {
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
        let event = match api.execute(cmd, &tx, &leave) {
            Ok(event) => event,
            Err(reason) => {
                let restore = if api.cookie.is_empty() {
                    Event::SignedOut
                } else {
                    api.roster().unwrap_or(Event::SignedOut)
                };
                let _ = tx.send(restore);
                Event::Error(reason)
            }
        };
        *leave.lock().unwrap() = Transport::default();
        if tx.send(event).is_err() {
            break;
        }
    }
}

#[derive(Clone, PartialEq)]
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
    roles: Vec<Value>,
    class_index: usize,
    notice: String,
}
impl Panel {
    fn send(&mut self, cmd: Command) {
        self.step = Step::Waiting;
        self.notice.clear();
        if self.tx.send(cmd).is_err() {
            self.notice = "连接线程已退出，请重启客户端".into();
        }
    }
    fn input(&mut self, key: KeyCode, chars: &str) {
        use KeyCode::*;
        match self.step.clone() {
            Step::Account | Step::Password | Step::Repeat | Step::Create(_) => {
                if key == Enter || key == NumpadEnter || key == Tab {
                    match self.step {
                        Step::Account => self.step = Step::Password,
                        Step::Password if self.register => self.step = Step::Repeat,
                        Step::Password | Step::Repeat if key == Tab => self.step = Step::Account,
                        Step::Repeat if self.password != self.repeat => {
                            self.notice = "两次密码不一致，请重新输入".into();
                            self.repeat.clear();
                        }
                        Step::Password | Step::Repeat => {
                            self.repeat.clear();
                            let password = std::mem::take(&mut self.password);
                            self.send(Command::Login(self.user.clone(), password, self.register));
                        }
                        Step::Create(_) if key == Tab => {
                            self.class_index = (self.class_index + 1) % CLASSES.len()
                        }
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
                    self.step = if matches!(self.step, Step::Create(_)) {
                        Step::Pick
                    } else {
                        Step::Account
                    };
                    self.password.clear();
                    self.repeat.clear();
                    self.register = false;
                    return;
                }
                let field = match self.step {
                    Step::Account => &mut self.user,
                    Step::Password => &mut self.password,
                    Step::Repeat => &mut self.repeat,
                    _ => &mut self.name,
                };
                if key == Backspace {
                    field.pop();
                } else if field.len() < 512 {
                    field.extend(chars.chars().filter(|c| !c.is_control()));
                }
            }
            Step::Pick => {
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
                    self.class_index = 0;
                    self.notice.clear();
                    self.step = Step::Create(slot)
                }
            }
            Step::Confirm(id, epoch) => match key {
                Enter => self.send(Command::Select(id, Some(epoch))),
                Escape => self.step = Step::Pick,
                _ => (),
            },
            _ => (),
        }
    }
}
#[derive(bevy::ecs::system::SystemParam)]
struct Keyboard<'w, 's> {
    events: MessageReader<'w, 's, KeyboardInput>,
    ime: MessageReader<'w, 's, bevy::window::Ime>,
    composing: Local<'s, bool>,
}
fn update(
    mut panel: ResMut<Panel>,
    mut keyboard: Keyboard,
    mut window: Single<&mut Window>,
    buttons: Query<(&lobby::Control, &bevy::ui::RelativeCursorPosition)>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
) {
    let messages: Vec<_> = panel.inbox.lock().unwrap().try_iter().collect();
    for msg in messages {
        panel.notice.clear();
        match msg {
            Event::SignedOut => {
                panel.step = Step::Account;
                panel.register = false;
                panel.roles.clear()
            }
            Event::Connected => panel.step = Step::Connected,
            Event::Confirm(id, epoch) => panel.step = Step::Confirm(id, epoch),
            Event::Roster(rows) => {
                panel.roles = rows;
                panel.step = Step::Pick
            }
            Event::Error(e) => panel.notice = e,
        }
    }
    use bevy::window::Ime;
    let editing = matches!(panel.step, Step::Create(_) | Step::Password | Step::Repeat);
    if panel.step != Step::Connected && window.ime_enabled != editing {
        window.ime_enabled = editing;
        window.ime_position = Vec2::new(145., 230.);
        *keyboard.composing = false;
    }
    let mut composing = *keyboard.composing;
    for event in keyboard.ime.read() {
        match event {
            Ime::Commit { value, .. } if editing => {
                panel.input(KeyCode::Space, value);
                composing = true;
                *keyboard.composing = false;
            }
            Ime::Preedit { value, .. } => {
                *keyboard.composing = !value.is_empty();
                composing |= *keyboard.composing;
            }
            Ime::Disabled { .. } => *keyboard.composing = false,
            _ => (),
        }
    }
    for ev in keyboard
        .events
        .read()
        .filter(|e| !composing && e.state.is_pressed() && !e.repeat)
    {
        panel.input(ev.key_code, ev.text.as_deref().unwrap_or_default());
    }
    if panel.step != Step::Connected {
        if mouse.just_pressed(MouseButton::Left)
            && let Some((control, _)) = buttons.iter().find(|(_, c)| c.cursor_over)
        {
            panel.click(*control);
        }
        keys.reset_all();
        mouse.reset_all();
    }
}
