use super::*;

#[test]
fn only_one_character_can_bind_to_a_connection() {
    let mut link = Link::new();
    let welcome = r#"{"kind":"Welcome","version":2,"epoch":8,"actor":"12"}"#;
    assert!(link.receive(r#"{"kind":"Pong","nonce":1}"#).is_err());
    link.receive(welcome).unwrap();
    assert_eq!(link.actor(), "12");
    assert!(link.receive(welcome).is_err());
    link.receive(r#"{"kind":"Pong","nonce":2}"#).unwrap();
    assert_eq!(link.pong, 2);
}

#[test]
fn json_and_binary_frames_propagate_tick_and_ack_and_ignore_stale_ticks() {
    let mut link = Link::new();
    link.receive(r#"{"kind":"Welcome","version":2,"epoch":4,"actor":"9"}"#)
        .unwrap();
    let frame = |tick: u64, ack: u32, data: &str| {
        serde_json::to_string(&Reply::Frame {
            epoch: 4,
            tick,
            ack,
            data: data.into(),
        })
        .unwrap()
    };
    link.receive(&frame(10, 5, r#"{"x":1}"#)).unwrap();
    assert_eq!((link.tick, link.ack), (10, 5));
    // Stale tick leaves tick and ack untouched.
    link.receive(&frame(10, 99, r#"{"x":2}"#)).unwrap();
    assert_eq!((link.tick, link.ack), (10, 5));
    link.receive(&frame(9, 88, r#"{"x":3}"#)).unwrap();
    assert_eq!((link.tick, link.ack), (10, 5));

    let mut enc = protocol::stream::Encoder::motion();
    let packet = enc.encode(&protocol::world::Update {
        actor: 9,
        epoch: 4,
        tick: 12,
        ack: 17,
        saved: protocol::world::Save {
            school: "Swordsman".into(),
            profile: String::new(),
            level: 1,
            xp: 0,
            gold: 0,
        },
        durable: String::new(),
        block: None,
        data: r#"{"x":4}"#.into(),
    });
    link.binary(&packet).unwrap();
    assert_eq!((link.tick, link.ack), (12, 17));
    assert_eq!(link.take_frame(), r#"{"x":4}"#);
    assert!(link.binary(&packet).is_err());
    assert_eq!((link.tick, link.ack), (12, 17));
}
