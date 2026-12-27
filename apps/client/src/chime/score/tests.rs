use super::*;

#[test]
fn all_compressed_songs_have_gapless_headers_and_audible_stereo() {
    for &music in TRACKS {
        let mut song = Song::open(music).unwrap_or_else(|| panic!("缺少有效循环信息 {music:?}"));
        assert!(song.remaining > u64::from(HZ) * 80);
        let mut peak = 0f32;
        let mut side = 0f32;
        for _ in 0..HZ / 3 {
            let [l, r] = song.next().unwrap();
            assert!(l.is_finite() && r.is_finite());
            peak = peak.max(l.abs()).max(r.abs());
            side = side.max((l - r).abs());
        }
        assert!(peak > 0.0001 && side > 0.00001, "{music:?} {peak} {side}");
    }
}

#[test]
fn rapid_travel_coalesces_and_reversals_keep_playheads() {
    let mut p = Player::default();
    let mut block = [[0.; 2]; 960];
    p.render(Music::Town, &mut block).unwrap();
    p.render(Music::Path, &mut block).unwrap();
    let remaining = p.prior.as_ref().unwrap().remaining;
    p.render(Music::Town, &mut block).unwrap();
    assert_eq!(
        p.current.as_ref().unwrap().remaining,
        remaining - block.len() as u64
    );
    for _ in 0..6 {
        p.render(Music::Frost, &mut block).unwrap();
    }
    assert_eq!(p.current.as_ref().unwrap().music, Music::Frost);
    for _ in 0..65 {
        p.render(Music::Frost, &mut block).unwrap();
    }
    assert!(p.prior.is_none());
    assert!(
        block
            .iter()
            .flatten()
            .all(|s| s.is_finite() && s.abs() < 1.)
    );
}

// Full-length codec regression. Several thousand seconds of stereo, so run separately.
#[test]
#[ignore]
fn full_bank_wraps_on_exact_frames() {
    for &music in TRACKS {
        let mut song = Song::open(music).unwrap();
        let length = song.remaining;
        let first = song.next().unwrap();
        let mut last = first;
        let mut peak = 0f32;
        for _ in 1..length {
            last = song.next().unwrap_or_else(|| panic!("提前结束 {music:?}"));
            assert!(last[0].is_finite() && last[1].is_finite());
            peak = peak.max(last[0].abs()).max(last[1].abs());
        }
        assert_eq!(song.cursor, song.available);
        assert_eq!(song.next().unwrap(), first);
        assert_eq!(song.remaining, length - 1);
        let jump = (last[0] - first[0]).abs().max((last[1] - first[1]).abs());
        eprintln!("{music:?} {length} frames peak={peak:.4} wrap={jump:.5}");
        assert!(peak < 1. && jump < 0.06, "{music:?}");
    }
}
