//! 只比较当前会话有权看到的两份名册。换线、升职和新增关系本身都不是上线。
use crate::settings::Notifications;
use game_core::community::Roster;
use std::collections::HashSet;

pub(super) fn arrivals(
    previous: &Roster,
    current: &Roster,
    me: &str,
    prefs: Notifications,
) -> Vec<String> {
    let friends = prefs.friend_online && previous.contacts != current.contacts;
    let guild = prefs.guild_online
        && !current.guild.is_empty()
        && previous.guild == current.guild
        && previous.members != current.members;
    if !friends && !guild {
        return Vec::new();
    }

    // 名册里好友状态为「在线」，公会成员带职务前缀。按名号匹配，行序可能变化。
    let mut excluded = HashSet::from([me]);
    excluded.extend(
        current
            .contacts
            .iter()
            .filter_map(|(name, state)| (state == "已屏蔽").then_some(name.as_str())),
    );
    let mut alerts = Vec::new();
    for (enabled, label, before, after) in [
        (friends, "好友", &previous.contacts, &current.contacts),
        (guild, "公会成员", &previous.members, &current.members),
    ] {
        if !enabled {
            continue;
        }
        let offline: HashSet<_> = before
            .iter()
            .filter(|(_, state)| state.rsplit(" · ").next() == Some("离线"))
            .map(|(name, _)| name.as_str())
            .collect();
        for (name, state) in after {
            if state.rsplit(" · ").next() == Some("在线")
                && offline.contains(name.as_str())
                && excluded.insert(name.as_str())
            {
                alerts.push(format!("{label}「{name}」上线了"));
            }
        }
    }
    alerts
}

#[cfg(test)]
#[path = "presence/tests.rs"]
mod tests;
