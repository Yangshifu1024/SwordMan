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
        // 只读的「信息」频道保留自己的未读标记，不占用聊天标题的未读数。
        let count = self.inbox.unread[..5].iter().sum::<usize>();
        let hint = if self.history > 0 {
            "回到最新".to_owned()
        } else if self.folded || (!self.open && count > 0) {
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

#[cfg(test)]
#[path = "chat/tests.rs"]
mod tests;
