//! tools/test-scale.py 的本机 SM04 百人负载端。会话只从匿名管道读取。
//! 每条连接还原个人流，第一条连接另用游戏解码器还原整格人群。
use protocol::stream::{Decoder, restore_personal_into};
use protocol::{Intent, Request};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use std::{
    io,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    net::{
        TcpStream,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
    task::JoinSet,
    time::sleep,
};
use transport::{ACCOUNT, Frame, GAME, RESULT, SNAPSHOT};

#[derive(Default)]
struct Player {
    tick: u64,
    received: Option<Instant>,
    line: u32,
    field: bool,
    x: f32,
    z: f32,
    bytes: usize,
    waiting: Option<(u32, Instant)>,
    elapsed: Option<Duration>,
    measuring: bool,
    observations: usize,
    arrows: usize,
}
#[derive(Deserialize)]
struct Location {
    scene: Value,
}
#[derive(Deserialize)]
struct Hero {
    center: [f32; 3],
}
#[derive(Deserialize)]
struct Social {
    line: u32,
    #[serde(default)]
    flights: Vec<IgnoredAny>,
}
type State = (
    IgnoredAny,
    Location,
    Hero,
    IgnoredAny,
    Vec<IgnoredAny>,
    IgnoredAny,
    Social,
);
type Shared = Arc<Mutex<Player>>;

async fn read(
    mut socket: OwnedReadHalf,
    epoch: u32,
    observer: bool,
    shared: Shared,
) -> io::Result<()> {
    let mut decoder = Decoder::default();
    let mut base = String::new();
    let mut scratch = String::new();
    loop {
        let packet = Frame::read(&mut socket, protocol::MAX_FRAME).await?;
        let received = Instant::now();
        if packet.kind == GAME {
            assert_eq!(packet.value()?["kind"], "Pong");
            continue;
        }
        let data = &packet.body;
        assert!(packet.kind == SNAPSHOT && data.len() >= 29 && data.starts_with(b"SM04"));
        let word = |i| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
        assert_eq!(word(4), epoch);
        let tick = u64::from_le_bytes(data[8..16].try_into().unwrap());
        let ack = word(16);
        let end = 29 + word(24) as usize;
        let picture;
        let state = if observer {
            picture = decoder.decode(data, epoch).expect("共享帧解码失败").1;
            &picture
        } else {
            restore_personal_into(&base, &data[29..end], &mut scratch).expect("个人帧解码失败");
            std::mem::swap(&mut base, &mut scratch);
            &base
        };
        let mut p = shared.lock().unwrap();
        assert!(tick > p.tick);
        p.tick = tick;
        p.received = Some(received);
        p.bytes += transport::HEADER + data.len();
        let acknowledged = p.waiting.is_some_and(|(seq, _)| seq == ack);
        if observer || !p.measuring || acknowledged {
            let (_, visit, hero, _, crowd, _, social): State = serde_json::from_str(state)?;
            p.line = social.line;
            p.field = visit.scene.get("Field").is_some_and(|v| v == "Chama");
            assert!(p.field || visit.scene == "Town");
            p.x = hero.center[0];
            p.z = hero.center[2];
            if observer && p.measuring {
                assert_eq!(crowd.len(), 100, "人群不完整");
                p.observations += 1;
                p.arrows = p.arrows.max(social.flights.len());
            }
        }
        if acknowledged {
            p.elapsed = Some(p.waiting.take().unwrap().1.elapsed());
        }
    }
}

struct Seat {
    socket: OwnedWriteHalf,
    epoch: u32,
    player: Shared,
    id: u64,
}
impl Seat {
    fn intent(&self, sequence: u32, axis: [i8; 2]) -> Intent {
        Intent {
            version: protocol::VERSION,
            epoch: self.epoch,
            sequence,
            axis,
            pressed: 0,
            held: 0,
            released: 0,
            cancel: false,
            jump: false,
            medicine: false,
            travel: None,
        }
    }

    async fn send(&mut self, message: Request) -> io::Result<()> {
        self.id += 1;
        Frame::new(GAME, self.id, &message)?
            .send(&mut self.socket)
            .await
    }
}
async fn connect(port: u16, session: Value, actor: Value) -> io::Result<(Seat, OwnedReadHalf)> {
    let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
    socket.set_nodelay(true)?;
    let mut ticket = Value::Null;
    for (id, op, data) in [
        (1, "resume", json!({"session":session})),
        (2, "play", json!({"id":actor})),
    ] {
        Frame::new(ACCOUNT, id, &json!({"op":op,"data":data}))?
            .send(&mut socket)
            .await?;
        let reply = Frame::read(&mut socket, protocol::MAX_FRAME).await?;
        assert_eq!((reply.kind, reply.id), (RESULT, id));
        let mut value = reply.value()?;
        assert!(value.get("error").is_none(), "账号操作失败");
        if id == 2 {
            ticket = value["ticket"].take();
        }
    }
    Frame::new(
        GAME,
        3,
        &Request::Join {
            version: protocol::JOIN_VERSION,
            ticket: ticket.as_str().unwrap().into(),
        },
    )?
    .send(&mut socket)
    .await?;
    let welcome = Frame::read(&mut socket, 4096).await?.value()?;
    assert_eq!(welcome["kind"], "Welcome");
    let epoch = welcome["epoch"].as_u64().unwrap() as u32;
    Frame::new(GAME, 4, &Request::EnterMotion)?
        .send(&mut socket)
        .await?;
    let (rx, tx) = socket.into_split();
    Ok((
        Seat {
            socket: tx,
            epoch,
            player: Shared::default(),
            id: 4,
        },
        rx,
    ))
}

fn total(seats: &[Seat]) -> usize {
    seats.iter().map(|s| s.player.lock().unwrap().bytes).sum()
}

#[derive(Deserialize)]
struct Setup {
    port: u16,
    users: Vec<(Value, Value)>,
    field: bool,
    hold: f64,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let Setup {
        port,
        users,
        field,
        hold,
    } = serde_json::from_reader(io::stdin())?;
    assert!(users.len() == 100 && hold >= 15.);
    let mut seats = Vec::new();
    let mut readers = JoinSet::new();
    for batch in users.chunks(25) {
        let mut tasks = Vec::new();
        for (session, actor) in batch {
            tasks.push(tokio::spawn(connect(port, session.clone(), actor.clone())));
        }
        for task in tasks {
            let (seat, rx) = task.await??;
            readers.spawn(read(rx, seat.epoch, seats.is_empty(), seat.player.clone()));
            seats.push(seat);
        }
    }
    let check = |readers: &mut JoinSet<io::Result<()>>| {
        if let Some(result) = readers.try_join_next() {
            panic!("读取连接中断 {result:?}");
        }
    };
    let mut sequence = 0u32;
    for _ in 0..100 {
        check(&mut readers);
        if seats.iter().all(|s| {
            let p = s.player.lock().unwrap();
            p.tick > 0 && p.field == field
        }) {
            break;
        }
        if field && seats.iter().all(|s| s.player.lock().unwrap().tick > 0) {
            sequence += 1;
            for s in &mut seats {
                let (entered, gate) = {
                    let p = s.player.lock().unwrap();
                    (p.field, p.z >= 54.)
                };
                if !entered {
                    let mut command = s.intent(sequence, [0, i8::from(!gate)]);
                    command.travel = gate.then_some(game_core::Travel::Interact);
                    s.send(Request::Intent(command)).await?;
                }
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
    for seat in &seats {
        let mut p = seat.player.lock().unwrap();
        assert!(p.tick > 0 && p.line == 1 && p.field == field);
        p.measuring = true;
    }
    let mut samples = Vec::new();
    // 最近帧可能比循环边界早一至数步。频率用同一对帧的步号与到达时间，
    // 输入延迟和带宽仍按整段负载计，两个采样区间都必须达到指定时长。
    let observer = seats[0].player.clone();
    let observed = || {
        let first = observer.lock().unwrap();
        (first.tick, first.received.unwrap())
    };
    let (tick, first_rx) = observed();
    let bytes = total(&seats);
    let start = Instant::now();
    let mut ping = start;
    while start.elapsed().as_secs_f64() < hold
        || observed().1.duration_since(first_rx).as_secs_f64() < hold
        || samples.len() < 400
    {
        let now = Instant::now();
        sequence += 1;
        for (i, s) in seats.iter_mut().enumerate() {
            let mut dx = [1, 0, -1, 0][(sequence as usize - 1) % 4];
            let x = s.player.lock().unwrap().x;
            if field && dx != 0 && x.abs() > 14. {
                dx = if x > 0. { -1 } else { 1 };
            }
            let dz = i8::from(field && start.elapsed().as_secs() < 3);
            let (held, pressed, released) = if field && i < 50 {
                let phase = (sequence as usize + i) % 12;
                (
                    if phase < 7 { 2 } else { 1 },
                    if phase == 0 { 2 } else { u8::from(phase == 7) },
                    if phase == 7 { 2 } else { u8::from(phase == 0) },
                )
            } else {
                (u8::from(field), u8::from(field), 0)
            };
            s.player.lock().unwrap().waiting = Some((sequence, Instant::now()));
            s.send(Request::Intent(Intent {
                held,
                pressed,
                released,
                ..s.intent(sequence, [dx, dz])
            }))
            .await?;
        }
        while seats
            .iter()
            .any(|s| s.player.lock().unwrap().waiting.is_some())
        {
            check(&mut readers);
            assert!(now.elapsed().as_secs() < 15, "等待输入确认超时");
            sleep(Duration::from_millis(50)).await;
        }
        for s in &seats {
            let mut p = s.player.lock().unwrap();
            samples.push(p.elapsed.take().unwrap().as_nanos() as u64);
            assert!(p.field == field && p.line == 1);
        }
        if ping.elapsed().as_secs() >= 4 {
            for s in &mut seats {
                s.send(Request::Ping { nonce: 1 }).await?;
            }
            ping = Instant::now();
        }
        sleep(
            Duration::from_millis(280)
                .saturating_sub(now.elapsed())
                .max(Duration::from_millis(200)),
        )
        .await;
    }
    check(&mut readers);
    let elapsed = start.elapsed().as_secs_f64();
    let received = total(&seats) - bytes;
    let p = seats[0].player.lock().unwrap();
    assert!(p.observations > 0 && (!field || p.arrows > 0));
    println!(
        "{}",
        json!({
            "elapsed":elapsed, "samples_ns":samples, "bytes":received, "ticks":p.tick-tick,
            "tick_span":p.received.unwrap().duration_since(first_rx).as_secs_f64(),
            "frames":p.observations, "arrows":p.arrows
        })
    );
    Ok(())
}
