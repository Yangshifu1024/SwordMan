use super::*;

#[test]
fn default_chat_and_navigation_flank_the_actions_at_full_hd_and_above() {
    for (w, h) in [
        (1920., 1080.),
        (2560., 1440.),
        (3440., 1440.),
        (3840., 2160.),
    ] {
        let b = Bottom::new(vec2(w, h), Some(DEFAULT_CHAT));
        assert_eq!(b.chat_bottom, BASE);
        let half = f32::from(bar::bar_width()) * b.bar_scale * 0.5;
        assert!(b.bar_center - half >= MARGIN + b.chat + GAP - 0.1);
        assert!(b.bar_center + half <= b.width - MARGIN - dock_width(true) - GAP + 0.1);
        // 托管右边只留一格交互按钮。
        let end = b.tile(5).0 + TILE + GUTTER + TILE + PAD + MARGIN;
        assert!((end - b.width).abs() < 0.1);
    }
}

#[test]
fn action_bar_never_covers_the_dock_or_chat() {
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
        for requested in [None, Some(0.), Some(DEFAULT_CHAT), Some(900.)] {
            let b = Bottom::new(vec2(w, h), requested);
            assert!((MIN_CHAT..=MAX_CHAT).contains(&b.chat));
            let width = f32::from(bar::bar_width()) * b.bar_scale;
            let left = b.bar_center - width / 2.;
            let right = b.bar_center + width / 2.;
            assert!(left >= MARGIN - 0.1);
            assert!(width >= f32::from(bar::bar_width()) * 0.74);
            assert!(right < b.width - MARGIN - dock_width(requested.is_some()));
            if requested.is_some() {
                let action_top = BASE + f32::from(bar::ACTION_HEIGHT) * b.bar_scale;
                assert!(
                    b.chat_bottom >= action_top + PROMPT_SPACE - 0.1
                        || left >= MARGIN + b.chat + GAP - 0.1
                );
                for i in 0..6 {
                    let (x, y) = b.tile(i);
                    assert!(x > right && x + TILE < b.width - MARGIN - TILE);
                    assert!(y + TILE_HEIGHT + PAD <= b.height - BASE + 0.1);
                }
            }
        }
    }
}
