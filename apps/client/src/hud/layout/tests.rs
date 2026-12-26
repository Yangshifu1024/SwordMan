use super::*;

#[test]
fn online_hud_fits_at_both_chat_limits() {
    for (w, h) in [
        (360., 640.),
        (640., 360.),
        (800., 600.),
        (1024., 768.),
        (1110., 648.),
        (1152., 648.),
        (1429., 648.),
        (1430., 648.),
        (1512., 648.),
        (1920., 1080.),
        (3440., 1440.),
        (3840., 2160.),
    ] {
        for requested in [0., DEFAULT_CHAT, 900.] {
            let b = Bottom::new(vec2(w, h), Some(requested));
            let half = bar::bar_width() as f32 * b.bar_scale / 2.;
            assert!(b.bar_scale >= 0.739 && b.bar_scale <= 1.);
            assert!(b.bar_center - half >= MARGIN - 0.1);
            assert!(b.chat_bottom >= 160. || b.bar_center - half >= MARGIN + b.chat + GAP - 0.1);
            assert!((MIN_CHAT..=MAX_CHAT).contains(&b.chat));
            for i in 0..6 {
                let (x, y) = b.tile(i);
                assert!(x > b.bar_center + half && x + 46. <= b.width && y + 62. <= b.height);
            }
            assert!((b.tile(5).0 + 46. + MARGIN - b.width).abs() < 0.1);
            assert!((b.tile(5).1 + 62. + 8. - b.height).abs() < 0.1);
        }
    }
}
