//! Native account controls overlay the original game until the first server frame.
use crate::character::School;
use crate::character::creation_schools as classes;
use crate::login::{Control as RoleControl, roster};
use bevy::{input::keyboard::KeyboardInput, prelude::*};
use online::Link;
fn class_count() -> usize {
    classes().len()
}
mod lobby;
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use transport::{Frame, Reader, tls::Client};
// The distribution workflow binds the endpoint at build time. Never read a
// runtime setting, command line address or environment override for credentials.
const ORIGIN: &str = match option_env!("SWORDMAN_ORIGIN") {
    Some(value) => value,
    None => "",
};

fn valid_origin(value: &str) -> bool {
    transport::tls::endpoint(value).is_some()
}

pub(crate) fn server_origin() -> Option<&'static str> {
    valid_origin(ORIGIN).then_some(ORIGIN)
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
            selected: 0,
            class_index: 0,
            delete_confirm: false,
            notice: if valid_origin(ORIGIN) {
                String::new()
            } else {
                "此版本未接入联网服务，请使用正式客户端。".into()
            },
        })
        .add_systems(PostStartup, lobby::setup)
        .add_systems(
            Last,
            crate::diagnostics::scene.run_if(|panel: Res<Panel>| panel.step == Step::Connected),
        )
        .add_systems(
            Update,
            (
                lobby::draw,
                lobby::switch_page,
                lobby::draw_roster,
                lobby::draw_mail,
            ),
        )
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
    Mail {
        actor: i64,
        op: &'static str,
        task: i64,
        before: i64,
    },
    Login(String, String, bool),
    Create(u8, String, School),
    Select(String, Option<i32>),
    Delete {
        id: String,
        revision: String,
    },
    Refresh,
    Logout,
}
enum Event {
    Mail(Mailbox),
    Bulletin(String),
    Roster(Vec<Value>),
    Confirm(String, i32),
    Connected,
    AuthFailed(String),
    CreateFailed(u8, String),
    Error(String),
    SignedOut,
}
pub(crate) type WireFrame = (u64, u32, u64, Box<crate::multiplayer::Snapshot>);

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
    applied_peers_rev: u64,
    frames: std::collections::VecDeque<WireFrame>,
    pending: Vec<String>,
    reconnecting: bool,
    leave: bool,
}
const OUTBOX_LIMIT: usize = 64;
const FRAME_QUEUE_LIMIT: usize = 8;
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
            if t.reconnecting {
                return Some(("连接中断，正在重连…".into(), Color::srgb_u8(255, 165, 80)));
            }
            if t.pending.len() >= OUTBOX_LIMIT {
                return Some(("发送拥堵，操作排队中".into(), Color::srgb_u8(255, 165, 80)));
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
    pub fn drain_frames(&self) -> (u32, std::collections::VecDeque<WireFrame>) {
        let mut t = self.0.lock().unwrap();
        (t.epoch, std::mem::take(&mut t.frames))
    }
    pub fn set_applied_peers_rev(&self, epoch: u32, rev: u64) {
        let mut t = self.0.lock().unwrap();
        if t.epoch == epoch {
            t.applied_peers_rev = rev;
        }
    }
    // 检查代次和容量后才消费输入，避免网络线程在检查与入队之间替换连接。
    pub fn try_send<T>(
        &self,
        epoch: u32,
        build: impl FnOnce() -> Option<(String, T)>,
    ) -> Option<T> {
        let mut t = self.0.lock().unwrap();
        if epoch == 0
            || t.epoch != epoch
            || t.leave
            || t.reconnecting
            || t.pending.len() >= OUTBOX_LIMIT
        {
            return None;
        }
        let (message, sent) = build()?;
        t.pending.push(message);
        Some(sent)
    }
}
type Result<T> = std::result::Result<T, String>;

struct SessionDrop {
    message: String,
    code: Option<protocol::ErrorCode>,
    had_welcome: bool,
    entered_world: bool,
    active_epoch: u32,
}

fn can_auto_reconnect(code: Option<protocol::ErrorCode>, had_welcome: bool) -> bool {
    use protocol::ErrorCode::*;
    match code {
        None | Some(Timeout | Unavailable) => true,
        Some(Expired) => !had_welcome,
        Some(ExpectedJoin | Version | Malformed | InvalidIntent | Unsupported | RateLimit) => false,
    }
}

fn check_reconnect_takeover(confirm_epoch: i64, last_active_epoch: u32) -> Result<i32> {
    if last_active_epoch > 0 && confirm_epoch == i64::from(last_active_epoch) {
        Ok(confirm_epoch as i32)
    } else {
        Err("连接已失效或角色已被接管，请重新选择角色。".into())
    }
}

fn wait_reconnect_backoff(leave: &Shared, delay: Duration, deadline: Instant) -> bool {
    let end = (Instant::now() + delay).min(deadline);
    while Instant::now() < end {
        if leave.lock().unwrap().leave {
            return false;
        }
        std::thread::sleep(
            Duration::from_millis(100).min(end.saturating_duration_since(Instant::now())),
        );
    }
    !leave.lock().unwrap().leave
}

const RECONNECT_WINDOW: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Api {
    connection: Option<Client>,
    session: String,
    serial: u64,
}
fn rpc(stream: &mut Client, id: u64, op: &str, body: Value) -> std::io::Result<Value> {
    Frame::new(transport::ACCOUNT, id, &json!({"op":op,"data":body}))?.write(&mut *stream)?;
    let reply = Reader::default().read(&mut *stream)?;
    if reply.kind != transport::RESULT || reply.id != id {
        return Err(std::io::Error::other("请求编号或类型不匹配"));
    }
    reply.value()
}
pub(crate) fn mode(origin: &str) -> Option<Value> {
    rpc(&mut Client::connect(origin).ok()?, 1, "mode", Value::Null).ok()
}
impl Api {
    fn request(&mut self, route: &str, body: Option<Value>) -> Result<Value> {
        let origin = server_origin().ok_or("此版本未接入联网服务，请使用正式客户端。")?;
        if matches!(route, "register" | "login") {
            self.session.clear();
            self.connection = None;
        }
        let mut socket = match self.connection.take() {
            Some(s) => s,
            None => {
                let mut s = Client::connect(origin).map_err(|_| "无法连接游戏服务器")?;
                if !self.session.is_empty() {
                    self.serial += 1;
                    let r = rpc(
                        &mut s,
                        self.serial,
                        "resume",
                        json!({"session":self.session}),
                    )
                    .map_err(|_| "连接中断")?;
                    if r["error"].is_string() {
                        self.session.clear();
                        return Err("请重新登录".into());
                    }
                }
                s
            }
        };
        self.serial += 1;
        let result = rpc(&mut socket, self.serial, route, body.unwrap_or(Value::Null))
            .map_err(|_| "连接中断，请刷新确认操作结果")?;
        self.connection = Some(socket);
        if let Some(err) = result["error"].as_str() {
            if result["code"] == "UNAUTHORIZED" {
                self.session.clear()
            }
            return Err(err.to_owned());
        }
        if let Some(token) = result["session"].as_str() {
            self.session = token.into()
        }
        Ok(result)
    }
    fn execute(
        &mut self,
        cmd: Command,
        out: &mpsc::Sender<Event>,
        leave: &Shared,
    ) -> Result<Event> {
        match cmd {
            Command::Login(username, password, register) => {
                crate::diagnostics::step("请求登录");
                self.request(
                    if register { "register" } else { "login" },
                    Some(json!({ "username":username, "password":password })),
                )?;
            }
            Command::Mail {
                actor,
                op,
                task,
                before,
            } => {
                let request = json!({"actor":actor,"task":task});
                if op != "inbox" {
                    self.request(op, Some(request))?;
                }
                let mut rows = self.request("inbox", Some(json!({"actor":actor,"task":before})))?;
                let rows = rows.as_array_mut().ok_or("邮箱数据有误")?;
                let index = rows
                    .iter()
                    .position(|r| r["id"] == task)
                    .unwrap_or_default();
                return Ok(Event::Mail(Mailbox {
                    actor,
                    before,
                    rows: std::mem::take(rows).into(),
                    index,
                    offset: 0,
                }));
            }
            Command::Logout => {
                self.request("logout", Some(json!({})))?;
                self.session.clear();
                return Ok(Event::SignedOut);
            }
            Command::Create(slot, name, school) => {
                self.request(
                    "create",
                    Some(json!({"slot":slot,"name":name,"school":school})),
                )?;
            }
            Command::Delete { id, revision } => {
                self.request("delete", Some(json!({"id": id, "revision": revision})))?;
            }
            Command::Refresh => {}
            Command::Select(id, confirm) => {
                crate::diagnostics::step("选择角色");
                let pass = self.request("play", Some(json!({"id": &id, "confirm": confirm})))?;
                if let Some(epoch) = pass["confirm"].as_i64() {
                    return Ok(Event::Confirm(id, epoch as i32));
                }
                let mut ticket = pass["ticket"].as_str().ok_or("缺少连接票据")?.to_owned();
                crate::diagnostics::step("建立游戏连接");
                self.run_session(&id, &mut ticket, out, leave)?;
            }
        }
        self.roster()
    }
    fn run_session(
        &mut self,
        id: &str,
        ticket: &mut String,
        out: &mpsc::Sender<Event>,
        leave: &Shared,
    ) -> Result<()> {
        let mut entered_world = false;
        let mut last_active_epoch = 0u32;
        let mut reconnect_until = None;
        loop {
            match self.connect(ticket, out, leave, reconnect_until.is_some()) {
                Ok(()) => return Ok(()),
                Err(drop_info) => {
                    entered_world |= drop_info.entered_world;
                    if drop_info.active_epoch > 0 {
                        last_active_epoch = drop_info.active_epoch;
                    }
                    if leave.lock().unwrap().leave {
                        return Ok(());
                    }
                    if !entered_world
                        || self.session.is_empty()
                        || !can_auto_reconnect(drop_info.code, drop_info.had_welcome)
                    {
                        return Err(drop_info.message);
                    }
                    if drop_info.entered_world {
                        reconnect_until = None;
                    }
                    leave.lock().unwrap().reconnecting = true;
                    let deadline =
                        *reconnect_until.get_or_insert_with(|| Instant::now() + RECONNECT_WINDOW);
                    let mut delay = Duration::from_millis(500);
                    let mut last_err = drop_info.message;
                    let mut acquired = false;
                    while Instant::now() < deadline {
                        if !wait_reconnect_backoff(leave, delay, deadline) {
                            return Ok(());
                        }
                        if Instant::now() >= deadline {
                            break;
                        }
                        delay = (delay * 2).min(Duration::from_secs(4));
                        let mut pass =
                            match self.request("play", Some(json!({"id": id, "confirm": null}))) {
                                Ok(v) => v,
                                Err(e) => {
                                    last_err = e;
                                    if self.session.is_empty() {
                                        return Err(last_err);
                                    }
                                    continue;
                                }
                            };
                        if let Some(confirm_epoch) = pass["confirm"].as_i64() {
                            let own = check_reconnect_takeover(confirm_epoch, last_active_epoch)?;
                            pass = match self
                                .request("play", Some(json!({"id": id, "confirm": own})))
                            {
                                Ok(v) => v,
                                Err(e) => {
                                    last_err = e;
                                    if self.session.is_empty() {
                                        return Err(last_err);
                                    }
                                    continue;
                                }
                            };
                        }
                        if let Some(next_ticket) = pass["ticket"].as_str() {
                            ticket.clear();
                            ticket.push_str(next_ticket);
                            acquired = true;
                            break;
                        }
                    }
                    if !acquired {
                        return Err(last_err);
                    }
                }
            }
        }
    }
    fn roster(&mut self) -> Result<Event> {
        let data = self.request("list", None)?;
        Ok(Event::Roster(
            serde_json::from_value(data).map_err(|_| "无法读取名册")?,
        ))
    }
    fn connect(
        &mut self,
        ticket: &str,
        out: &mpsc::Sender<Event>,
        leave: &Shared,
        is_reconnect: bool,
    ) -> std::result::Result<(), SessionDrop> {
        let early = |msg: &str| SessionDrop {
            message: msg.into(),
            code: None,
            had_welcome: false,
            entered_world: false,
            active_epoch: 0,
        };
        let closed = "连接中断，请重新选择角色";
        let mut socket = self.connection.take().ok_or_else(|| early(closed))?;
        let mut reader = Reader::default();
        let mut link = Link::new();
        let send = |s: &mut Client, text: String| -> std::io::Result<()> {
            let value: Value = serde_json::from_str(&text)?;
            Frame::new(transport::GAME, 0, &value)?.write(s)
        };
        socket
            .socket()
            .set_write_timeout(Some(Duration::from_secs(15)))
            .map_err(|_| early("连接错误"))?;
        socket
            .socket()
            .set_read_timeout(Some(Duration::from_millis(4)))
            .map_err(|_| early("连接错误"))?;
        let mut entered_world = false;
        let fail = |msg: String, link: &Link, entered_world: bool| SessionDrop {
            message: msg,
            code: link.error_code(),
            had_welcome: link.epoch > 0,
            entered_world,
            active_epoch: link.epoch,
        };
        send(&mut socket, link.join(ticket.into()))
            .map_err(|_| fail(closed.into(), &link, entered_world))?;
        let mut ready = false;
        let mut last = Instant::now();
        let mut nonce = 0u32;
        let mut heartbeat = last;
        let mut awaiting = false;
        let mut raw_burst: Vec<(u64, u32, u64, String)> = Vec::new();
        loop {
            raw_burst.clear();
            let mut draining = false;
            let applied_rev = if is_reconnect && !entered_world {
                0
            } else {
                leave.lock().unwrap().applied_peers_rev
            };
            for i in 0..32 {
                match reader.read(&mut socket) {
                    Ok(msg) => {
                        let res = match msg.kind {
                            transport::GAME => msg
                                .parse()
                                .map_err(|_| "游戏消息错误".to_string())
                                .and_then(|reply| link.reply(reply)),
                            transport::SNAPSHOT => link.binary_step(&msg.body),
                            transport::EVENT if ready => {
                                if let Ok(v) = msg.value()
                                    && let Some(text) = v["text"].as_str()
                                {
                                    let _ = out.send(Event::Bulletin(text.to_string()));
                                }
                                last = Instant::now();
                                continue;
                            }
                            _ => Err("游戏帧类型错误".into()),
                        };
                        if let Err(err) = res {
                            return Err(fail(err, &link, entered_world));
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
                                let _ = socket.socket().set_nonblocking(false);
                                draining = false;
                            }
                            if leave.lock().unwrap().leave {
                                let _ = send(&mut socket, r#"{"kind":"Leave"}"#.into());
                                return Ok(());
                            }
                            if !is_reconnect {
                                *leave.lock().unwrap() = Transport::default();
                            }
                            send(&mut socket, r#"{"kind":"EnterMotion"}"#.into())
                                .map_err(|_| fail(closed.into(), &link, entered_world))?;
                            ready = true;
                            break;
                        }
                        let (frame_text, peers_rev) = link.take_frame_with_baseline(applied_rev);
                        if !frame_text.is_empty() {
                            if raw_burst.len() >= FRAME_QUEUE_LIMIT {
                                raw_burst.remove(0);
                            }
                            raw_burst.push((link.tick, link.ack, peers_rev, frame_text));
                        }
                        if i == 0 {
                            socket
                                .socket()
                                .set_nonblocking(true)
                                .map_err(|_| fail(closed.into(), &link, entered_world))?;
                            draining = true;
                        }
                    }
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) =>
                    {
                        break;
                    }
                    Err(_) => {
                        if draining {
                            let _ = socket.socket().set_nonblocking(false);
                        }
                        return Err(fail(closed.into(), &link, entered_world));
                    }
                }
            }
            if draining {
                socket
                    .socket()
                    .set_nonblocking(false)
                    .map_err(|_| fail(closed.into(), &link, entered_world))?;
            }
            if !raw_burst.is_empty() {
                // Decode on the transport thread, outside the critical section.
                let mut decoded = Vec::with_capacity(raw_burst.len());
                for (tick, ack, peers_rev, raw) in raw_burst.drain(..) {
                    match serde_json::from_str::<crate::multiplayer::Snapshot>(&raw) {
                        Ok(frame) => decoded.push((tick, ack, peers_rev, Box::new(frame))),
                        Err(e) => error!("World frame rejected: {e}"),
                    }
                }
                if !decoded.is_empty() {
                    let mut t = leave.lock().unwrap();
                    if t.leave {
                        drop(t);
                        let _ = send(&mut socket, r#"{"kind":"Leave"}"#.into());
                        return Ok(());
                    }
                    if t.epoch == 0 {
                        let first = &decoded[0].3;
                        crate::diagnostics::step("收到首帧");
                        crate::diagnostics::entering(&first.0.progress);
                        out.send(Event::Connected)
                            .map_err(|_| fail(closed.into(), &link, entered_world))?;
                    } else if t.epoch != link.epoch {
                        t.pending.clear();
                        t.frames.clear();
                        t.applied_peers_rev = 0;
                    }
                    entered_world = true;
                    t.reconnecting = false;
                    t.latency.last = Some(last);
                    t.epoch = link.epoch;
                    let mut dropped = Vec::new();
                    for item in decoded {
                        if t.frames.len() >= FRAME_QUEUE_LIMIT
                            && let Some(old) = t.frames.pop_front()
                        {
                            dropped.push(old);
                        }
                        t.frames.push_back(item);
                    }
                    drop(t);
                    drop(dropped);
                }
            }
            if last.elapsed() > Duration::from_secs(25) {
                return Err(fail("连接超时".into(), &link, entered_world));
            }

            let (stop, pending) = {
                let mut t = leave.lock().unwrap();
                let pending = if t.epoch == link.epoch {
                    std::mem::take(&mut t.pending)
                } else {
                    Vec::new()
                };
                (t.leave, pending)
            };
            for msg in pending {
                send(&mut socket, msg).map_err(|_| fail(closed.into(), &link, entered_world))?;
            }
            if stop {
                let _ = send(&mut socket, r#"{"kind":"Leave"}"#.into());
                return Ok(());
            }
            if nonce == 0
                || heartbeat.elapsed() >= Duration::from_secs(if awaiting { 4 } else { 1 })
            {
                awaiting = true;
                nonce = nonce.wrapping_add(1);
                send(&mut socket, link.ping(nonce))
                    .map_err(|_| fail(closed.into(), &link, entered_world))?;
                heartbeat = Instant::now();
            }
        }
    }
}

fn worker(rx: mpsc::Receiver<Command>, tx: mpsc::Sender<Event>, leave: Shared) {
    let mut api = Api::default();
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
                    && !api.session.is_empty()
                {
                    Event::CreateFailed(slot, reason)
                } else {
                    let restore = if api.session.is_empty() {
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
    let x0 = 0.07 * w;
    let y0 = (h - roster::HEIGHT * u) * 0.5;
    let cols: f32 = name
        .chars()
        .chain(preedit.chars())
        .map(|c| if c.is_ascii() { 0.55 } else { 1.0 })
        .sum();
    Vec2::new(
        x0 + (20.0 + cols * 20.0).min(420.0) * u,
        y0 + (roster::DETAIL + 98.) * u,
    )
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
struct Mailbox {
    actor: i64,
    before: i64,
    rows: Arc<[Value]>,
    index: usize,
    offset: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Account,
    Password,
    Repeat,
    Pick,
    Mail(Mailbox),
    Delete,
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
    selected: u8,
    class_index: usize,
    delete_confirm: bool,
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

    fn role(&self, slot: u8) -> Option<&Value> {
        self.roles.iter().find(|r| r["slot"] == slot)
    }

    fn choose(&mut self, slot: u8) {
        if !(1..=6).contains(&slot) {
            return;
        }
        self.notice.clear();
        self.preedit.clear();
        if self.role(slot).is_some() {
            self.selected = slot;
            self.step = Step::Pick;
        } else if self.step != Step::Create(slot) {
            self.name.clear();
            self.class_index = 0;
            self.step = Step::Create(slot);
        }
    }

    fn select_default(&mut self) {
        let slot = if self.role(self.selected).is_some() {
            self.selected
        } else {
            (1..=6).find(|&i| self.role(i).is_some()).unwrap_or(1)
        };
        self.choose(slot);
    }

    fn deletable(&self) -> Option<(&str, &str)> {
        let r = self.role(self.selected)?;
        if r["online"] != false || r["hosted"] != false {
            return None;
        }
        Some((r["id"].as_str()?, r["revision"].as_str()?))
    }

    fn role_click(&mut self, control: RoleControl, seed: usize) {
        use RoleControl::*;
        match (&self.step, control) {
            (Step::Pick | Step::Create(_), Slot(slot)) => self.choose(slot),
            (Step::Create(_), Class(s)) => {
                if let Some(index) = classes().iter().position(|&class| class == s) {
                    self.class_index = index;
                    self.notice.clear();
                }
            }
            (Step::Create(_), Secondary) => {
                let taken = self.taken_names();
                self.name = crate::login::suggestion_excluding(&self.name, &taken, seed).to_owned();
                self.preedit.clear();
                self.notice.clear();
            }
            (Step::Pick | Step::Create(_), Submit) => {
                self.input_with_mods(KeyCode::Enter, "", false, false)
            }
            (Step::Pick | Step::Create(_), Logout) => self.send(Command::Logout),
            (Step::Pick, Secondary) => self.open_mail(),
            (Step::Pick, Refresh) => self.send(Command::Refresh),
            (Step::Pick, Delete) if self.deletable().is_some() => {
                self.notice.clear();
                self.delete_confirm = false;
                self.step = Step::Delete;
            }
            (Step::Delete, Cancel) => {
                self.delete_confirm = false;
                self.step = Step::Pick;
            }
            (Step::Delete, ConfirmDelete) => {
                self.delete_confirm = false;
                if let Some((id, revision)) = self.deletable() {
                    self.send(Command::Delete {
                        id: id.into(),
                        revision: revision.into(),
                    });
                }
            }
            _ => {}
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
            Event::Mail(m) => self.step = Step::Mail(m),
            Event::Bulletin(message) => self.notice = message,
            Event::SignedOut => {
                self.step = Step::Account;
                self.register = false;
                self.password.clear();
                self.repeat.clear();
                self.preedit.clear();
                self.roles.clear();
                self.selected = 0;
                self.name.clear();
            }
            Event::Connected => {
                self.password.clear();
                self.repeat.clear();
                self.preedit.clear();
                self.step = Step::Connected;
            }
            Event::Confirm(id, epoch) => self.step = Step::Confirm(id, epoch),
            Event::Roster(rows) => {
                crate::diagnostics::step("显示角色列表");
                self.password.clear();
                self.repeat.clear();
                self.preedit.clear();
                self.roles = rows;
                self.select_default();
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
            Event::Error(e) => {
                crate::diagnostics::step("联网请求失败或连接中断");
                self.notice = e;
            }
        }
    }

    fn open_mail(&mut self) {
        if let Some(actor) = self
            .role(self.selected)
            .and_then(|r| r["id"].as_str()?.parse().ok())
        {
            self.send(Command::Mail {
                actor,
                op: "inbox",
                task: 0,
                before: 0,
            });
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
                                self.selected = slot;
                                self.send(Command::Create(slot, name, classes()[self.class_index]))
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
                        self.name.clear();
                        self.select_default();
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
                    KeyM => {
                        self.open_mail();
                        return;
                    }
                    Digit1 => 1,
                    Digit2 => 2,
                    Digit3 => 3,
                    Digit4 => 4,
                    Digit5 => 5,
                    Digit6 => 6,
                    Enter | NumpadEnter => {
                        if let Some(id) = self.role(self.selected).and_then(|r| r["id"].as_str()) {
                            self.send(Command::Select(id.into(), None));
                        }
                        return;
                    }
                    Escape => {
                        self.send(Command::Logout);
                        return;
                    }
                    _ => return,
                };
                self.choose(slot);
            }
            Step::Mail(mut mail) if !repeat => {
                let task = mail
                    .rows
                    .get(mail.index)
                    .and_then(|r| r["id"].as_i64())
                    .unwrap_or(0);
                let action = match key {
                    Escape => return self.send(Command::Refresh),
                    KeyA => "claim_all",
                    KeyR if task > 0 => "claim",
                    Enter if task > 0 => "read",
                    Delete if task > 0 => "discard",
                    Home => {
                        mail.before = 0;
                        "inbox"
                    }
                    ArrowRight if mail.index + 1 == 30 => {
                        mail.before = task;
                        "inbox"
                    }
                    ArrowRight if mail.index + 1 < mail.rows.len() => {
                        mail.index += 1;
                        mail.offset = 0;
                        self.step = Step::Mail(mail);
                        return;
                    }
                    ArrowLeft if mail.index > 0 => {
                        mail.index -= 1;
                        mail.offset = 0;
                        self.step = Step::Mail(mail);
                        return;
                    }
                    ArrowUp | ArrowDown => {
                        let max = mail
                            .rows
                            .get(mail.index)
                            .and_then(|v| v["body"].as_str())
                            .map_or(0, |t| t.chars().count().saturating_sub(1) / 100);
                        mail.offset = if key == ArrowUp {
                            mail.offset.saturating_sub(1)
                        } else {
                            (mail.offset + 1).min(max)
                        };
                        self.step = Step::Mail(mail);
                        return;
                    }
                    _ => return,
                };
                self.send(Command::Mail {
                    actor: mail.actor,
                    op: action,
                    task,
                    before: mail.before,
                })
            }
            Step::Delete => {
                if repeat {
                    return;
                }
                match key {
                    Escape => {
                        self.delete_confirm = false;
                        self.step = Step::Pick;
                    }
                    Tab | ArrowUp | ArrowDown | ArrowLeft | ArrowRight => {
                        self.delete_confirm = !self.delete_confirm;
                    }
                    Enter | NumpadEnter => {
                        if self.delete_confirm {
                            self.role_click(RoleControl::ConfirmDelete, 0);
                        } else {
                            self.delete_confirm = false;
                            self.step = Step::Pick;
                        }
                    }
                    _ => (),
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
    roles: Query<(&RoleControl, &bevy::ui::RelativeCursorPosition, &Node)>,
    (mut keys, mut mouse): (
        ResMut<ButtonInput<KeyCode>>,
        ResMut<ButtonInput<MouseButton>>,
    ),
    (time, mut exit): (Res<Time<Real>>, MessageWriter<AppExit>),
) {
    let displayed = panel.step.clone();
    let was_connected = displayed == Step::Connected;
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

    let click = !matches!(panel.step, Step::Mail(_))
        && !ime_busy
        && displayed == panel.step
        && mouse.just_pressed(MouseButton::Left);
    if click
        && let Some((control, _, _)) = buttons.iter().find(|(control, c, node)| {
            node.display != Display::None
                && c.cursor_over
                && !matches!(control, lobby::Control::Hint | lobby::Control::Notice)
        })
    {
        if matches!(*control, lobby::Control::Offline | lobby::Control::Launcher) {
            if panel.step != Step::Waiting {
                let (args, err_text) = if *control == lobby::Control::Launcher {
                    (&["--launcher"][..], "无法返回启动器")
                } else {
                    (&["--offline"][..], "无法启动单机江湖")
                };
                match crate::updater::relaunch(args) {
                    Ok(()) => {
                        exit.write(AppExit::Success);
                    }
                    Err(_) => panel.notice = err_text.into(),
                }
            }
        } else {
            panel.click(*control);
        }
    } else if click
        && let Some((control, _, _)) = roles
            .iter()
            .find(|(_, cursor, node)| cursor.cursor_over && node.display != Display::None)
    {
        panel.role_click(*control, time.elapsed().subsec_nanos() as usize);
    }
    keys.reset_all();
    mouse.reset_all();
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
                bus.frames.clear();
                bus.frames.push_back((
                    *tick,
                    *ack,
                    0,
                    Box::new(serde_json::from_str(data).unwrap()),
                ));
                if n >= 55 {
                    cmd.spawn(Screenshot::primary_window())
                        .observe(save_to_disk(format!("{dir}/{t:03}.png")));
                }
            },
        );
}

#[cfg(test)]
mod tests;
