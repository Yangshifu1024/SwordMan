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
fn personal_edits_merge_short_gaps_and_preserve_exact_bytes() {
    // 两个改动之间保留 8 字节，合并后只读一次距离、删除长度和写入长度。
    let patch = diff_personal("1,abcdef,2", "3,abcdef,4").unwrap();
    assert_eq!(&patch[..3], &[0, 10, 10]);
    assert_eq!(&patch[3..], b"3,abcdef,4");
    for n in [0, 1, 7, 8, 9, 63, 254, 255, 300] {
        let unchanged = "x".repeat(n);
        let a = format!("甲,1,2,{unchanged},-1.00,0,99,甲,乙,尾");
        let b = format!("申,11,,{unchanged},-1.01,10,1,串,乙,尾,新增");
        for (old, new) in [(&a, &b), (&b, &a)] {
            let patch = diff_personal(old, new).unwrap();
            assert_eq!(relative(old, &patch).as_ref(), Some(new));
            for (tag, bytes) in [(1, patch.clone()), (2, compress_to_vec(&patch, 1))] {
                let body = [&[tag], bytes.as_slice()].concat();
                let mut restored = String::new();
                restore_personal_into(old, &body, &mut restored).unwrap();
                assert_eq!(&restored, new);
                assert!(restore_personal_into("", &body, &mut restored).is_none());
            }
        }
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
            durable: "".into(),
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
        durable: "".into(),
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

fn actor_entry(id: u64, name: &str, x: f32) -> String {
    let x = serde_json::to_string(&x).unwrap();
    format!(
        r#"[{id},"{name}",{{"center":[{x},0.1,1.0],"previous":[{x},0.1,1.0],"velocity":[0.0,0.0,0.0],"combat":{{"swing":null,"cooldown":[0,0],"tick":12,"chain_time":0,"ttl":0}},"stride":0.5,"support_y":0.0}}]"#
    )
}

fn crowd_json(ids: &[u64], name_for: impl Fn(u64) -> String) -> String {
    let mut out = String::from("[");
    for (i, &id) in ids.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&actor_entry(id, &name_for(id), id as f32 * 0.25));
    }
    out.push(']');
    out
}

fn test_frame(tick: u64, ack: u32, block: Arc<Block>) -> Update {
    let data = format!(r#"["我","x",{tick}]"#);
    Update {
        durable: "".into(),
        actor: 1,
        epoch: 11,
        tick,
        ack,
        saved: Save {
            school: "Swordsman".into(),
            profile: String::new(),
            level: 1,
            xp: 0,
            gold: 0,
        },
        block: Some((data.find("\"x\"").unwrap(), 3, block)),
        data,
    }
}

#[test]
fn hundred_actor_realignment_keeps_sm03_and_sm04_compact() {
    let all: Vec<u64> = (10..110).collect();
    let drop_head: Vec<u64> = all[1..].to_vec();
    let drop_mid: Vec<u64> = all.iter().copied().filter(|&id| id != 60).collect();
    let drop_tail: Vec<u64> = all[..99].to_vec();
    let drop_two: Vec<u64> = all
        .iter()
        .copied()
        .filter(|&id| id != 10 && id != 60)
        .collect();
    let base_98: Vec<u64> = all
        .iter()
        .copied()
        .filter(|&id| id != 15 && id != 65)
        .collect();
    let add_two: Vec<u64> = [5_u64, 59_u64]
        .into_iter()
        .chain(base_98.iter().copied())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let seq = [
        all.clone(),
        drop_head,
        all.clone(),
        drop_mid,
        all.clone(),
        drop_tail,
        all.clone(),
        drop_two,
        base_98,
        add_two,
    ];
    for (name, mut encoder, delta_mode) in [
        ("SM03", Encoder::fields(), 4),
        ("SM04", Encoder::motion(), 6),
    ] {
        let mut decoder = Decoder::default();
        let mut prev: Option<Arc<Block>> = None;
        let full_len = crowd_json(&seq[0], |id| format!("侠客{id}")).len();
        for (i, ids) in seq.iter().enumerate() {
            let tick = (i + 1) as u64;
            let raw = crowd_json(ids, |id| format!("侠客{id}"));
            let block = Arc::new(Block::new(raw.clone(), prev.as_deref()));
            prev = Some(block.clone());
            let packet = encoder.encode(&test_frame(tick, tick as u32, block));
            if i > 0 {
                assert_eq!(
                    encoder.fallback(),
                    None,
                    "{name} step {i} unexpectedly fell back"
                );
                assert_eq!(packet[28], delta_mode, "{name} step {i} mode mismatch");
                assert!(
                    packet.len() < full_len / 5,
                    "{name} step {i} delta too large: {} vs full {full_len}",
                    packet.len()
                );
            }
            assert_eq!(
                decoder.decode(&packet, 11),
                Some((tick, format!(r#"["我",{raw},{tick}]"#))),
                "{name} step {i} decode mismatch"
            );
        }
    }
}

#[test]
fn special_actor_names_roundtrip_without_corruption() {
    let weird = [
        (1, r#"甲,乙"#),
        (2, r#"[123,丙]"#),
        (3, r#"a,[123,b]"#),
        (4, r#"[[99,丁]]"#),
    ];
    let raw_a = crowd_json(&[1, 2, 4], |id| {
        weird.iter().find(|(k, _)| *k == id).unwrap().1.to_owned()
    });
    let raw_b = crowd_json(&[1, 2, 3, 4], |id| {
        weird.iter().find(|(k, _)| *k == id).unwrap().1.to_owned()
    });
    let raw_c = crowd_json(&[2, 3, 4], |id| {
        weird.iter().find(|(k, _)| *k == id).unwrap().1.to_owned()
    });
    for mut encoder in [Encoder::fields(), Encoder::motion()] {
        let mut decoder = Decoder::default();
        let mut prev: Option<Arc<Block>> = None;
        for (i, raw) in [&raw_a, &raw_b, &raw_c, &raw_b].into_iter().enumerate() {
            let tick = (i + 1) as u64;
            let block = Arc::new(Block::new(raw.clone(), prev.as_deref()));
            prev = Some(block.clone());
            let packet = encoder.encode(&test_frame(tick, tick as u32, block));
            assert_eq!(
                decoder.decode(&packet, 11),
                Some((tick, format!(r#"["我",{raw},{tick}]"#)))
            );
        }
    }
}

#[test]
fn decode_step_batches_assemble_and_tracks_peers_revision() {
    let raw_1 = crowd_json(&[1, 2], |id| format!("角{id}"));
    let raw_2 = crowd_json(&[1, 2, 3], |id| format!("角{id}"));
    let b1 = Arc::new(Block::new(raw_1.clone(), None));
    let b2 = Arc::new(Block::new(raw_2.clone(), Some(&b1)));
    let mut enc = Encoder::motion();
    let p1 = enc.encode(&test_frame(1, 10, b1.clone()));
    let p2 = enc.encode(&test_frame(2, 11, b1.clone()));
    let p3 = enc.encode(&test_frame(3, 12, b2));
    let p4 = enc.encode(&Update {
        durable: "".into(),
        actor: 1,
        epoch: 11,
        tick: 4,
        ack: 13,
        saved: Save {
            school: "Swordsman".into(),
            profile: String::new(),
            level: 1,
            xp: 0,
            gold: 0,
        },
        block: None,
        data: r#"["我",[],4]"#.into(),
    });

    let mut step_dec = Decoder::default();
    let mut full_dec = Decoder::default();
    assert_eq!(step_dec.peers_revision(), 0);

    assert_eq!(step_dec.decode_step(&p1, 11), Some(1));
    let rev1 = step_dec.peers_revision();
    assert!(rev1 > 0);
    let f1 = full_dec.decode(&p1, 11).unwrap();
    assert_eq!(step_dec.assemble(false), Some(f1.1));
    assert_eq!(step_dec.assemble(true), Some(r#"["我",null,1]"#.into()));

    // Repeated held block keeps peers_revision unchanged.
    assert_eq!(step_dec.decode_step(&p2, 11), Some(2));
    assert_eq!(step_dec.peers_revision(), rev1);
    let f2 = full_dec.decode(&p2, 11).unwrap();
    assert_eq!(step_dec.assemble(false), Some(f2.1));
    assert_eq!(step_dec.assemble(true), Some(r#"["我",null,2]"#.into()));

    // Changed peers advances peers_revision and final assemble matches decode.
    assert_eq!(step_dec.decode_step(&p3, 11), Some(3));
    let rev3 = step_dec.peers_revision();
    assert_ne!(rev3, rev1);
    let f3 = full_dec.decode(&p3, 11).unwrap();
    assert_eq!(step_dec.assemble(false), Some(f3.1));

    // Mode 0 frame updates revision and returns personal payload directly.
    assert_eq!(step_dec.decode_step(&p4, 11), Some(4));
    assert_ne!(step_dec.peers_revision(), rev3);
    let f4 = full_dec.decode(&p4, 11).unwrap();
    assert_eq!(step_dec.assemble(false).as_deref(), Some(f4.1.as_str()));
    assert_eq!(step_dec.assemble(true).as_deref(), Some(f4.1.as_str()));
}

#[test]
fn decoder_scratch_reuse_preserves_state_on_malformed_packets() {
    let r1 = crowd_json(&[1, 2, 3], |id| format!("侠{id}"));
    let r2 = crowd_json(&[1, 2, 3, 4], |id| format!("侠{id}"));
    let r3 = crowd_json(&[1, 2, 4], |id| format!("侠{id}"));
    let b1 = Arc::new(Block::new(r1.clone(), None));
    let b2 = Arc::new(Block::new(r2.clone(), Some(&b1)));
    let b3 = Arc::new(Block::new(r3.clone(), Some(&b2)));
    for mut enc in [
        Encoder::default(),
        Encoder::sparse(),
        Encoder::fields(),
        Encoder::motion(),
    ] {
        let mut dec = Decoder::default();
        let p1 = enc.encode(&test_frame(1, 10, b1.clone()));
        let p2 = enc.encode(&test_frame(2, 11, b2.clone()));
        let p3 = enc.encode(&test_frame(3, 12, b3.clone()));
        assert_eq!(dec.decode(&p1, 11), Some((1, format!(r#"["我",{r1},1]"#))));
        let rev1 = dec.peers_revision();
        let mut bad = p2.clone();
        bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(dec.decode(&bad, 11).is_none());
        assert_eq!(dec.ack(), 10);
        assert_eq!(dec.peers_revision(), rev1);
        assert_eq!(dec.assemble(false), Some(format!(r#"["我",{r1},1]"#)));
        assert_eq!(dec.decode(&p2, 11), Some((2, format!(r#"["我",{r2},2]"#))));
        let mut bad_tail = p3.clone();
        if let Some(last) = bad_tail.last_mut() {
            *last ^= 0xff;
        }
        assert!(dec.decode(&bad_tail, 11).is_none());
        assert_eq!(dec.ack(), 11);
        assert_eq!(dec.assemble(false), Some(format!(r#"["我",{r2},2]"#)));
        assert_eq!(dec.decode(&p3, 11), Some((3, format!(r#"["我",{r3},3]"#))));
    }
}
