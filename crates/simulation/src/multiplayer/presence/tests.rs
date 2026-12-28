use super::*;
use game_core::community::{Action::*, Directory};

fn directory() -> Directory {
    let mut d = Directory::default();
    d.names = (1..=6).map(|id| (id, format!("侠{id}"))).collect();
    d.act(1, Found, "白鹭盟").unwrap();
    for id in [2, 3, 4] {
        d.act(id, Apply, "白鹭盟").unwrap();
        d.act(1, Approve, &format!("侠{id}")).unwrap();
    }
    for id in [2, 5] {
        d.act(id, Request, "侠1").unwrap();
        d.act(1, Accept, &format!("侠{id}")).unwrap();
    }
    d.act(1, Block, "侠4").unwrap();
    d.act(6, Request, "侠1").unwrap();
    d.act(6, Apply, "白鹭盟").unwrap();
    d
}

#[test]
fn switches_filter_each_relation_and_shared_members_only_appear_once() {
    let d = directory();
    let old = d.roster(1, |_| false);
    let current = d.roster(1, |_| true);
    let visible = |friend_online, guild_online| {
        arrivals(
            &old,
            &current,
            "侠1",
            Notifications {
                friend_online,
                guild_online,
            },
        )
    };
    let friend = "好友「侠2」上线了";
    let other = "好友「侠5」上线了";
    let guild = "公会成员「侠3」上线了";
    assert_eq!(visible(true, true), [friend, other, guild]);
    assert_eq!(visible(true, false), [friend, other]);
    assert_eq!(visible(false, true), ["公会成员「侠2」上线了", guild]);
    assert!(visible(false, false).is_empty());
}

#[test]
fn accepting_requests_changing_roles_and_switching_guilds_are_silent() {
    let mut d = directory();
    let before = d.roster(1, |_| true);
    d.act(1, Accept, "侠6").unwrap();
    d.act(1, Approve, "侠6").unwrap();
    d.act(1, Promote, "侠3").unwrap();
    let after = d.roster(1, |_| true);
    let check = |old: &Roster, new: &Roster| arrivals(old, new, "侠1", Notifications::default());
    assert!(check(&before, &after).is_empty());
    let mut offline = d.roster(1, |id| id != 3);
    assert!(check(&after, &offline).is_empty());
    assert_eq!(check(&offline, &after), ["公会成员「侠3」上线了"]);
    offline.guild = "旧公会".into();
    assert!(check(&offline, &after).is_empty());
}
