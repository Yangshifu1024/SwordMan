//! Native training client. Network I/O lives on a worker thread and only the
//! latest direction is shared with it. No local save or simulation is started.
use bevy::{input::keyboard::KeyboardInput, prelude::*};
use online::Link;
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

pub fn origin() -> String {
    std::env::var("SWORDMAN_ORIGIN")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            option_env!("SWORDMAN_ORIGIN")
                .filter(|s| !s.is_empty())
                .map(String::from)
        })
        .unwrap_or_else(|| "http://127.0.0.1:8080".into())
}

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

pub fn run(addr: String) {
    let url = addr.trim_end_matches('/').to_string();
    let (tx, rx) = mpsc::channel();
    let (feedback, letters) = mpsc::channel();
    let motion = Arc::new(Mutex::new(Motion::default()));
    let shared = motion.clone();
    let server = url.clone();
    std::thread::spawn(move || worker(server, rx, feedback, shared));
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "SwordMan  ·  联网江湖".into(),
                resolution: (870, 570).into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb_u8(9, 30, 36)))
        .insert_resource(Panel {
            server: url,
            tx,
            inbox: Mutex::new(letters),
            motion,
            step: Step::Account,
            user: String::new(),
            password: String::new(),
            name: String::new(),
            roles: vec![],
            notice: String::new(),
        })
        .add_systems(Startup, setup)
        .add_systems(Update, update)
        .run();
}

enum Command {
    Login(String, String),
    Create(u8, String),
    Play(String, Option<i32>),
    Logout,
}
enum Event {
    Roster(Vec<Value>),
    Confirm(String, i32),
    Playing,
    Error(String),
    SignedOut,
}
#[derive(Default)]
struct Motion {
    axis: [i8; 2],
    x: i32,
    z: i32,
    ack: u32,
    leave: bool,
}
type Shared = Arc<Mutex<Motion>>;
type Result<T> = std::result::Result<T, String>;

struct Api {
    origin: String,
    agent: ureq::Agent,
    cookie: String,
}
impl Api {
    fn request(&mut self, route: &str, body: Option<Value>) -> Result<Value> {
        if !valid_origin(&self.origin) {
            return Err("请指定 HTTPS 服务器地址或本机回环地址".into());
        }
        let url = format!("{}/api/{route}", self.origin);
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
        motion: &Shared,
    ) -> Result<Event> {
        match cmd {
            Command::Login(username, password) => {
                self.request(
                    "login",
                    Some(json!({ "username":username, "password":password })),
                )?;
            }
            Command::Logout => {
                self.request("logout", Some(json!({})))?;
                self.cookie.clear();
                return Ok(Event::SignedOut);
            }
            Command::Create(slot, name) => {
                self.request("characters", Some(json!({"slot":slot,"name":name})))?;
            }
            Command::Play(id, confirm) => {
                let pass = self.request("play", Some(json!({"id":id,"confirm":confirm})))?;
                if let Some(epoch) = pass["confirm"].as_i64() {
                    return Ok(Event::Confirm(id, epoch as i32));
                }
                let ticket = pass["ticket"].as_str().ok_or("缺少连接票据")?;
                self.play(ticket, out, motion)?;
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
    fn play(&self, ticket: &str, out: &mpsc::Sender<Event>, motion: &Shared) -> Result<()> {
        let mut req = format!("{}/ws", self.origin.replacen("http", "ws", 1))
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
        stream
            .set_read_timeout(Some(Duration::from_millis(100)))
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
        let mut sent = last;
        let mut previous = [0, 0];
        let mut heartbeat = last;
        loop {
            match ws.read() {
                Ok(Message::Text(text)) => {
                    link.receive(text.as_str())?;
                    last = Instant::now();
                    let mut frame = motion.lock().unwrap();
                    if !ready {
                        *frame = Motion::default();
                        out.send(Event::Playing).map_err(|_| closed)?;
                        ready = true;
                    }
                    (frame.x, frame.z, frame.ack) = (link.x, link.z, link.ack);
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
            let (axis, leave) = {
                let frame = motion.lock().unwrap();
                (frame.axis, frame.leave)
            };
            if leave {
                let _ = ws.close(None);
                return Ok(());
            }
            if axis != previous || (axis != [0, 0] && sent.elapsed() >= Duration::from_millis(85)) {
                ws.send(Message::text(link.movement(axis[0], axis[1])?))
                    .map_err(|_| closed)?;
                sent = Instant::now();
                previous = axis;
            }
            if heartbeat.elapsed() >= Duration::from_secs(3) {
                ws.send(Message::text(link.ping(link.tick)))
                    .map_err(|_| closed)?;
                heartbeat = Instant::now();
            }
        }
    }
}

fn worker(origin: String, rx: mpsc::Receiver<Command>, tx: mpsc::Sender<Event>, motion: Shared) {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .build();
    let mut api = Api {
        origin,
        agent: config.into(),
        cookie: String::new(),
    };
    for cmd in rx {
        let event = match api.execute(cmd, &tx, &motion) {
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
        if tx.send(event).is_err() {
            break;
        }
    }
}

#[derive(Clone, PartialEq)]
enum Step {
    Account,
    Password,
    Pick,
    Create(u8),
    Confirm(String, i32),
    Waiting,
    Playing,
}
#[derive(Resource)]
struct Panel {
    server: String,
    tx: mpsc::Sender<Command>,
    inbox: Mutex<mpsc::Receiver<Event>>,
    motion: Shared,
    step: Step,
    user: String,
    password: String,
    name: String,
    roles: Vec<Value>,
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
            Step::Account | Step::Password | Step::Create(_) => {
                if key == Enter || key == NumpadEnter || key == Tab {
                    match self.step {
                        Step::Account => self.step = Step::Password,
                        Step::Password if key == Tab => self.step = Step::Account,
                        Step::Password => {
                            let password = std::mem::take(&mut self.password);
                            self.send(Command::Login(self.user.clone(), password));
                        }
                        Step::Create(slot) => self.send(Command::Create(slot, self.name.clone())),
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
                    return;
                }
                let field = match self.step {
                    Step::Account => &mut self.user,
                    Step::Password => &mut self.password,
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
                    Escape => {
                        self.send(Command::Logout);
                        return;
                    }
                    _ => return,
                };
                if let Some(role) = self.roles.iter().find(|r| r["slot"] == slot) {
                    self.send(Command::Play(
                        role["id"].as_str().unwrap_or_default().into(),
                        None,
                    ))
                } else {
                    self.name.clear();
                    self.step = Step::Create(slot)
                }
            }
            Step::Confirm(id, epoch) => match key {
                Enter => self.send(Command::Play(id, Some(epoch))),
                Escape => self.step = Step::Pick,
                _ => (),
            },
            Step::Playing if key == Escape => {
                self.motion.lock().unwrap().leave = true;
                self.step = Step::Waiting;
            }
            _ => (),
        }
    }
    fn description(&self) -> String {
        let mut body = match self.step {
            Step::Account | Step::Password => format!(
                "封测账号　{} {}\n\n登录密码　{} {}\n\nEnter 下一步或登录　·　Tab 切换输入",
                if self.step == Step::Account {
                    "▶"
                } else {
                    " "
                },
                self.user,
                if self.step == Step::Password {
                    "▶"
                } else {
                    " "
                },
                "•".repeat(self.password.chars().count())
            ),
            Step::Pick => {
                let mut lines = "青墨镇 · 一区　　按数字键选择角色\n\n".to_string();
                for slot in 1..=3 {
                    let label = self.roles.iter().find(|r| r["slot"] == slot).map_or(
                        "创建新角色".to_owned(),
                        |r| {
                            format!(
                                "{}　Lv.{}　{}",
                                r["name"].as_str().unwrap_or_default(),
                                r["level"],
                                if r["online"] == true { "在线" } else { "" }
                            )
                        },
                    );
                    lines += &format!("[ {slot} ]　{label}\n");
                }
                lines + "\nEsc 退出账号"
            }
            Step::Create(slot) => format!(
                "栏位 {slot}　·　新角色\n\n名号　{}\n\nEnter 创建　·　Esc 返回",
                self.name
            ),
            Step::Confirm(_, _) => {
                "角色正在另一客户端使用。\n确认接管后原连接将断开。\n\nEnter 确认接管　·　Esc 取消"
                    .into()
            }
            Step::Waiting => "正在连接…".into(),
            Step::Playing => {
                let m = self.motion.lock().unwrap();
                format!(
                    "联机演武场\n\n横向　{:.2} 米\n纵向　{:.2} 米\n确认序号　{}\n\nWASD 或方向键移动\nEsc 返回角色选择",
                    m.x as f32 / 1000.,
                    m.z as f32 / 1000.,
                    m.ack
                )
            }
        };
        if !self.notice.is_empty() {
            body += &format!("\n\n{}", self.notice);
        }
        format!("剑　／　联网江湖\n{}\n\n{body}", self.server)
    }
}

#[derive(Component)]
struct Dot;
fn setup(mut cmd: Commands, mut fonts: ResMut<Assets<Font>>) {
    cmd.spawn(Camera2d);
    let font = fonts.add(Font::from_bytes(
        include_bytes!("../../../packaging/web/NotoSansSC-Regular.ttf").to_vec(),
    ));
    cmd.spawn((
        Text::default(),
        TextFont {
            font: FontSource::Handle(font),
            font_size: FontSize::Px(20.),
            ..default()
        },
        TextColor(Color::srgb_u8(250, 222, 165)),
        Node {
            position_type: PositionType::Absolute,
            left: px(55.),
            top: px(60.),
            ..default()
        },
    ));
    cmd.spawn((
        Dot,
        Node {
            position_type: PositionType::Absolute,
            right: px(50.),
            top: px(110.),
            width: px(340.),
            height: px(340.),
            border: UiRect::all(px(1.)),
            ..default()
        },
        BorderColor::all(Color::srgb_u8(167, 145, 93)),
        BackgroundColor(Color::srgb_u8(16, 55, 57)),
        Visibility::Hidden,
    ))
    .with_child((
        Marker,
        Node {
            position_type: PositionType::Absolute,
            width: px(12.),
            height: px(12.),
            ..default()
        },
        BackgroundColor(Color::srgb_u8(126, 241, 203)),
    ));
}
#[derive(Component)]
struct Marker;
#[derive(bevy::ecs::system::SystemParam)]
struct Keyboard<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    events: MessageReader<'w, 's, KeyboardInput>,
    ime: MessageReader<'w, 's, bevy::window::Ime>,
    composing: Local<'s, bool>,
}
fn update(
    mut panel: ResMut<Panel>,
    mut keyboard: Keyboard,
    mut window: Single<&mut Window>,
    mut text: Single<&mut Text>,
    mut board: Single<&mut Visibility, With<Dot>>,
    mut marker: Single<&mut Node, With<Marker>>,
) {
    let messages: Vec<_> = panel.inbox.lock().unwrap().try_iter().collect();
    for msg in messages {
        panel.notice.clear();
        match msg {
            Event::SignedOut => {
                panel.step = Step::Account;
                panel.roles.clear()
            }
            Event::Playing => panel.step = Step::Playing,
            Event::Confirm(id, epoch) => panel.step = Step::Confirm(id, epoch),
            Event::Roster(rows) => {
                panel.roles = rows;
                panel.step = Step::Pick
            }
            Event::Error(e) => panel.notice = e,
        }
    }
    use bevy::window::Ime;
    let editing = matches!(panel.step, Step::Create(_) | Step::Password);
    if window.ime_enabled != editing {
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
    board.set_if_neq(if panel.step == Step::Playing {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    if panel.step == Step::Playing {
        use KeyCode::*;
        let keys = &keyboard.keys;
        let held = |a, b| i8::from(window.focused && (keys.pressed(a) || keys.pressed(b)));
        let mut m = panel.motion.lock().unwrap();
        m.axis = [
            held(KeyD, ArrowRight) - held(KeyA, ArrowLeft),
            held(KeyS, ArrowDown) - held(KeyW, ArrowUp),
        ];
        marker.left = px(163. + m.x as f32 * 0.016);
        marker.top = px(163. + m.z as f32 * 0.016);
    }
    text.set_if_neq(Text::new(panel.description()));
}
