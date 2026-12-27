use super::*;

#[test]
fn channel_switch_keeps_drafts_local_and_private_text_out_of_another_conversation() {
    let mut h = Hall {
        channel: 1,
        text: "约战".into(),
        ..default()
    };
    h.address(3, "山月".into());
    assert!(h.text.is_empty());
    h.text = "私信".into();
    h.switch_feed(1);
    assert_eq!(h.text, "约战");
    h.switch_feed(3);
    assert_eq!(h.text, "私信");
    h.address(3, "归云客".into());
    assert!(h.text.is_empty());
    h.switch_feed(5);
    assert!(h.text.is_empty());
}

#[test]
fn hidden_and_scrolled_logs_preserve_unread_and_anchor_at_capacity() {
    let mut h = Hall {
        channel: 1,
        ..default()
    };
    let mut n = Network::default();
    n.logs[1].extend((0..100).map(|i| i.to_string()));
    n.arrivals[1] = 100;
    h.track(&n, true);
    assert_eq!(h.inbox.unread[1], 0);
    h.history = 4;
    n.logs[1].pop_front();
    n.logs[1].push_back("100".into());
    n.arrivals[1] += 1;
    h.track(&n, true);
    assert_eq!((h.history, h.inbox.unread[1]), (5, 1));
    assert_eq!(feed(&n, 1, h.history, 1, 32), "95");
    h.history = 0;
    h.folded = true;
    h.track(&n, true);
    assert!(h.header(2).contains("未读 1"));
    h.folded = false;
    h.track(&n, false);
    assert_eq!(h.inbox.unread[1], 1);
    h.track(&n, true);
    assert_eq!(h.inbox.unread[1], 0);
}

#[test]
fn combat_log_keeps_its_badge_without_inflating_chat_unread_counts() {
    let mut h = Hall {
        channel: 1,
        ..default()
    };
    let mut n = Network::default();
    n.logs[5].extend((0..100).map(|i| format!("获得经验 {i}")));
    n.arrivals[5] = 100;
    h.track(&n, true);
    assert_eq!(h.inbox.unread[5], 100);
    assert!(h.header(1).ends_with("Enter 聊天"));
    h.folded = true;
    assert!(h.header(1).ends_with("展开"));
    for i in [2, 3, 4] {
        n.logs[i].push_back("出发".into());
        n.arrivals[i] += 1;
    }
    h.track(&n, true);
    assert!(h.header(1).ends_with("未读 3"));
    h.switch_feed(5);
    h.track(&n, true);
    assert_eq!(h.inbox.unread[5], 0);
    assert!(h.header(1).ends_with("未读 3"));
}

#[test]
fn newest_chat_is_at_the_bottom_and_each_wrapped_row_keeps_its_sender() {
    let log = std::collections::VecDeque::from(["一二".to_owned(), "三四五".to_owned()]);
    let lines = logged_lines(&log, 0, 3, 4);
    assert_eq!(lines[0].0, "一二");
    assert_eq!(lines[1].0, "三四");
    assert_eq!(lines[2].0, "五");
    assert_eq!(lines[2].1, "三四五");
}
