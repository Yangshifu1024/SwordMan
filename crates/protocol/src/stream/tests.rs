use super::*;
use crate::world::Save;
use std::sync::Arc;

fn diff(old: &str, new: &str) -> Option<Vec<u8>> {
    changes_inner(old, new, false, false)
}

#[test]
fn skipped_frames_rebase_and_bad_packets_do_not_advance() {
    for mut encoder in [
        Encoder::default(),
        Encoder::sparse(),
        Encoder::fields(),
        Encoder::motion(),
    ] {
        check(&mut encoder);
    }
}
#[test]
fn fields_restore_decimal_boundaries_dictionary_and_membership() {
    for (a, b) in [
        (0, 63),
        (99, 100),
        (100, 36),
        (100, 37),
        (100, 164),
        (10, 9),
        (77, 0),
    ] {
        let before = format!(r#"["甲,乙",{{"tick":{a},"x":0.000123,"t":"0004"}}]"#);
        let after = format!(r#"["丙,乙",{{"tick":{b},"x":0.001234,"t":"004"}}]"#);
        let patch = changes(&before, &after, true).unwrap();
        assert_eq!(apply_changes(&before, &patch, true).unwrap(), after);
    }
    let actor = serde_json::json!(["甲,乙",{"path": (0..120).collect::<Vec<_>>()}]).to_string();
    let one = format!("[{actor}]");
    let two = format!("[{actor},{actor}]");
    for (a, b) in [(&one, &two), (&two, &one)] {
        let patch = changes(a, b, true).unwrap();
        assert!(patch.len() < 100);
        assert_eq!(apply_changes(a, &patch, true).as_ref(), Some(b));
    }
    for bad in [
        &[0, 128, 0, 1, 0][..],
        &[0, 128, 0, 9, 255, 255],
        &[0, 129],
        &[0, 127],
        &[0, 255, 0, 1],
    ] {
        assert!(apply_changes("1", bad, true).is_none());
    }
}
#[test]
fn relative_unicode_and_bounds() {
    let old = format!("{},甲,东西,99,10", "a".repeat(300));
    let next = old
        .replace("甲", "申")
        .replace("99", "9")
        .replace("10", "100");
    assert_eq!(relative(&old, &diff(&old, &next).unwrap()).unwrap(), next);
    assert!(diff(&old, "a").is_none());
    let idle = r#"["甲,乙",{"swing":null,"life":40,"end":1}]"#;
    let active = r#"["甲,丙",{"swing":{"id":2,"hits":[1,2]},"life":39,"end":1}]"#;
    for (a, b) in [(idle, active), (active, idle)] {
        assert_eq!(relative(a, &diff(a, b).unwrap()).unwrap(), b);
    }
    for malformed in [&[255, 1][..], &[1, 0, 1], &[1, 0, 1, 255], &[0, 20, 0]] {
        assert!(relative("甲", malformed).is_none());
    }
}
#[test]
fn swing_path_can_appear_and_disappear_without_a_full_block() {
    let idle = r#"{"swing":null,"air_count":0,"stop":0}"#;
    let path = vec![[1.0, 2.0, 3.0]; 36];
    let active = serde_json::json!({"swing":{"path":path,"kind":"Light"},"air_count":0,"stop":0});
    let active = format!(r#"{{"swing":{},"air_count":0,"stop":0}}"#, active["swing"]);
    for (old, new) in [(idle, active.as_str()), (active.as_str(), idle)] {
        assert_eq!(relative(old, &diff(old, new).unwrap()).unwrap(), new);
    }
}
#[test]
fn personal_diff_handles_trailing_combat_array_changes() {
    let base = format!(
        r#"[{{"bag":"{}"}},{{"life":100}},[{{"id":1,"hp":20}}]]"#,
        "item".repeat(120)
    );
    let more = format!(
        r#"[{{"bag":"{}"}},{{"life":92}},[{{"id":1,"hp":10}},{{"id":2,"hp":20}}]]"#,
        "item".repeat(120)
    );
    for (old, new) in [(&base, &more), (&more, &base)] {
        let patch = diff_personal(old, new).unwrap();
        assert!(
            patch.len() < old.len() / 4,
            "patch too large: {}",
            patch.len()
        );
        assert_eq!(relative(old, &patch).as_ref(), Some(new));
    }
}
fn check(encoder: &mut Encoder) {
    let mut decoder = Decoder::default();
    let mut prev = None;
    for tick in 1..=5 {
        let mut peers = (0..100).map(|i| format!("甲,{i}")).collect::<Vec<_>>();
        peers[3] = format!("乙,{}", tick.min(4));
        let raw = serde_json::to_string(&peers).unwrap();
        let block = Arc::new(Block::new(raw.clone(), prev.as_deref()));
        prev = Some(block.clone());
        if tick == 3 {
            continue;
        }
        let data = format!(r#"["我","x",{tick}]"#);
        let expected_ack = tick as u32 * 3;
        let frame = Update {
            durable: String::new(),
            actor: 1,
            epoch: 7,
            tick,
            ack: expected_ack,
            saved: Save {
                school: "Swordsman".into(),
                profile: String::new(),
                level: 1,
                xp: 0,
                gold: 0,
            },
            block: Some((data.find("\"x\"").unwrap(), 3, block)),
            data,
        };
        let packet = encoder.encode(&frame);
        assert_eq!(
            packet[28],
            if !encoder.motion && (tick == 2 || tick == 5) {
                if encoder.fields {
                    4
                } else if encoder.sparse {
                    3
                } else {
                    2
                }
            } else {
                1
            }
        );
        let prev_ack = decoder.ack();
        if encoder.sparse && tick == 2 {
            let mut corrupt = packet.clone();
            corrupt[29] = 2; // Raw relative bytes are not DEFLATE.
            assert!(decoder.decode(&corrupt, 7).is_none());
            assert_eq!(decoder.ack(), prev_ack);
            let mut corrupt = packet.clone();
            corrupt[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
            assert!(decoder.decode(&corrupt, 7).is_none());
            assert_eq!(decoder.ack(), prev_ack);
        }
        assert!(decoder.decode(&packet, 8).is_none());
        assert!(decoder.decode(&packet[..28], 7).is_none());
        assert_eq!(decoder.ack(), prev_ack);
        assert_eq!(
            decoder.decode(&packet, 7),
            Some((tick, format!(r#"["我",{raw},{tick}]"#)))
        );
        assert_eq!(decoder.ack(), expected_ack);
        assert!(decoder.decode(&packet, 7).is_none());
        assert_eq!(decoder.ack(), expected_ack);
    }
    // A forced frame between cadence steps repeats the held block.
    let block = prev.unwrap();
    let data = r#"["我","x",6]"#.to_string();
    let frame = Update {
        durable: String::new(),
        actor: 1,
        epoch: 7,
        tick: 6,
        ack: 19,
        saved: Save {
            school: "Swordsman".into(),
            profile: String::new(),
            level: 1,
            xp: 0,
            gold: 0,
        },
        block: Some((data.find("\"x\"").unwrap(), 3, block.clone())),
        data,
    };
    let packet = encoder.encode(&frame);
    if !encoder.motion {
        assert!(packet.len() < 64, "{}", packet.len());
    }
    let raw = &block.raw;
    assert_eq!(
        decoder.decode(&packet, 7),
        Some((6, format!(r#"["我",{raw},6]"#)))
    );
    assert_eq!(decoder.ack(), 19);
    assert!(apply("甲", &[1; 12]).is_none());
}

#[test]
fn long_common_prefix_keeps_byte_alignment_across_utf8_and_tail_edits() {
    for n in [0, 1, 31, 63, 64, 65, 2048] {
        let start = "伞,客".repeat(n);
        for (a, b) in [("", "尾"), ("1,2", "1"), ("松,雨", "柏,云,雪")] {
            let (x, y) = (format!("{start}{a}"), format!("{start}{b}"));
            for fields in [false, true] {
                let patch = changes_inner(&x, &y, fields, true).unwrap();
                assert_eq!(apply_changes(&x, &patch, fields).as_ref(), Some(&y));
            }
        }
    }
}

#[test]
#[ignore = "回放 test-scale 的二进制快照，使用 release 构建单独测解码时间"]
fn replay_recorded_stream() {
    let source = std::env::var_os("SWORDMAN_RECORD_STREAM").expect("SWORDMAN_RECORD_STREAM");
    let bytes = std::fs::read(&source).unwrap();
    let mut remaining = bytes.as_slice();
    let mut packets = Vec::new();
    while !remaining.is_empty() {
        let len = word(remaining, 0).unwrap() as usize;
        let (frame, rest) = remaining[4..].split_at(len);
        packets.push(frame);
        remaining = rest;
    }
    assert!(!packets.is_empty());
    let epoch = word(packets[0], 4).unwrap();
    let mut times = Vec::with_capacity(packets.len() * 5);
    for pass in 0..6 {
        let mut decoder = Decoder::default();
        for &frame in &packets {
            let start = std::time::Instant::now();
            let picture = decoder.decode(frame, epoch).unwrap();
            let elapsed = start.elapsed().as_nanos();
            std::hint::black_box(picture);
            if pass != 0 {
                times.push(elapsed);
            }
        }
    }
    times.sort_unstable();
    let us = |p: usize| times[times.len() * p / 100] as f64 / 1000.;
    eprintln!(
        "{source:?} frames={} decode P50/P95/P99 μs {:.1}/{:.1}/{:.1}",
        packets.len(),
        us(50),
        us(95),
        us(99)
    );
}
