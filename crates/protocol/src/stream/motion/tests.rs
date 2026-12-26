use super::*;

#[test]
fn exact_motion_with_new_actor_and_swing() {
    let idle = r#"["甲,乙",{"center":[-0.0,0.1,1.0],"previous":[1.0,2.0,3.0],"velocity":[-7.38138e-7,0.0,5.0],"combat":{"swing":null,"cooldown":[11,0],"tick":91,"chain_time":9,"ttl":2},"stride":0.25,"support_y":0.0030001402}]"#;
    let active = idle
        .replace("null", r#"{"t":1,"frame":0}"#)
        .replace("0.25", "0.125");
    let one = format!("[{idle}]");
    let two = format!("[{active},{idle}]");
    use super::super::{Block, Decoder, Encoder};
    use crate::world::{Save, Update};
    let (mut encoder, mut decoder) = (Encoder::motion(), Decoder::default());
    let moved = one.replace("0.25", "0.125");
    let mut previous = None;
    // Tick 4 skipped tick 3: rebased on tick 2's state, not a full block.
    // Tick 6 is another cell (no prior block) with different membership.
    for (tick, raw, mode, cell) in [
        (1, &one, 5, false),
        (2, &moved, 6, false),
        (3, &one, 0, false),
        (4, &moved, 6, false),
        (5, &one, 6, false),
        (6, &two, 6, true),
        (7, &two, 6, false),
        (8, &one, 6, false),
    ] {
        if cell {
            previous = None;
        }
        let block = if tick == 7 {
            previous.clone().unwrap()
        } else {
            std::sync::Arc::new(Block::new(raw.clone(), previous.as_deref()))
        };
        previous = Some(block.clone());
        if mode == 0 {
            continue;
        }
        let packet = encoder.encode(&Update {
            actor: 1,
            epoch: 9,
            tick,
            ack: 0,
            data: format!("[[],{tick}]"),
            saved: Save {
                school: "Swordsman".into(),
                profile: String::new(),
                gold: 0,
                xp: 0,
                level: 1,
            },
            durable: String::new(),
            block: Some((1, 2, block)),
        });
        assert_eq!(packet[28], mode);
        let mut bad = packet.clone();
        bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decoder.decode(&bad, 9).is_none());
        assert_eq!(
            decoder.decode(&packet, 9),
            Some((tick, format!("[{raw},{tick}]")))
        );
    }
    for (a, b) in [(&one, &two), (&two, &one)] {
        let base = Motion::project(a).unwrap();
        let mut repeat = base.repeat();
        assert_eq!(base.patch(&base).unwrap(), repeat);
        assert!(base.is_repeat(&repeat));
        repeat.pop();
        assert!(!base.is_repeat(&repeat));
        let full = base.full();
        assert_eq!(
            Motion::read_full(&full).unwrap().restore().as_ref(),
            Some(a)
        );
        assert!(Motion::read_full(&full[..12]).is_none());
        let next = Motion::project(b).unwrap();
        let mut patch = next.patch(&base).unwrap();
        assert_eq!(base.apply(&patch).unwrap().restore().as_ref(), Some(b));
        patch.pop();
        assert!(base.apply(&patch).is_none());
    }
    assert!(Motion::project(&one.replace("0.25", "0.2500")).is_none());
    assert!(Motion::project(&one.replace("甲", "\x01")).is_none());
}
