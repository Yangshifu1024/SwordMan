//! Incoming counts are independent of the bounded history. Reading older
//! messages must not cause the scrollbar to jump when the oldest row expires.
use super::*;

#[derive(Default)]
pub(super) struct Inbox {
    observed: [u64; 6],
    pub(super) unread: [usize; 6],
    drafts: [String; 6],
}

#[derive(Component)]
pub(super) struct Dot(pub(super) usize);

impl Hall {
    pub(super) fn switch_feed(&mut self, channel: usize) {
        if self.channel != channel {
            self.inbox.drafts[self.channel] = std::mem::take(&mut self.text);
            self.text = std::mem::take(&mut self.inbox.drafts[channel]);
        }
        self.channel = channel;
        self.history = 0;
        self.folded = false;
        self.select(0);
    }
    pub(super) fn address(&mut self, channel: usize, name: String) {
        self.switch_feed(channel);
        if channel == 3 {
            if self.target != name {
                self.text.clear();
            }
            self.target = name;
            self.editing_target = self.target.is_empty();
        }
    }
    pub(super) fn track(&mut self, net: &Network, visible: bool) {
        for (i, &serial) in net.arrivals.iter().enumerate() {
            let old = std::mem::replace(&mut self.inbox.observed[i], serial);
            let added = serial.saturating_sub(old) as usize;
            let len = net.logs[i].len();
            let unread = &mut self.inbox.unread[i];
            *unread = (*unread + added).min(len);
            if self.channel == i {
                if self.history > 0 {
                    self.history = (self.history + added).min(len.saturating_sub(1));
                }
                if visible && !self.folded && self.history == 0 && (!self.open || self.chat()) {
                    self.inbox.unread[i] = 0;
                }
            }
        }
    }
    pub(super) fn header(&self, line: impl std::fmt::Display) -> String {
        let count = self.inbox.unread.iter().sum::<usize>();
        let hint = if self.history > 0 {
            "回到最新".to_owned()
        } else if self.folded {
            if count > 0 {
                format!("未读 {count}")
            } else {
                "展开".into()
            }
        } else if self.open {
            "收起".into()
        } else {
            "Enter 聊天".into()
        };
        format!("{line} 线  ·  {}    {hint}", CHANNELS[self.channel])
    }
}
pub(super) fn badges(hall: Res<Hall>, mut dots: Query<(&Dot, &mut Visibility)>) {
    for (dot, mut visible) in &mut dots {
        visible.set_if_neq(if hall.inbox.unread[dot.0] > 0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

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
fn newest_chat_is_at_the_bottom_and_each_wrapped_row_keeps_its_sender() {
    let log = std::collections::VecDeque::from(["一二".to_owned(), "三四五".to_owned()]);
    let lines = logged_lines(&log, 0, 3, 4);
    assert_eq!(lines[0].0, "一二");
    assert_eq!(lines[1].0, "三四");
    assert_eq!(lines[2].0, "五");
    assert_eq!(lines[2].1, "三四五");
}
