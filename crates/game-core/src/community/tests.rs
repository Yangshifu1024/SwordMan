use super::{Action::*, *};
fn book() -> Directory {
    Directory {
        names: (1..=5).map(|i| (i, format!("侠{i}"))).collect(),
        ..Default::default()
    }
}
#[test]
fn mutual_requests_are_unique_and_blocking_is_bidirectional() {
    let mut d = book();
    assert!(d.act(1, Accept, "侠2").is_err());
    d.act(1, Request, "侠2").unwrap();
    assert!(d.act(1, Request, "侠2").is_err());
    assert_eq!(d.roster(2, |_| false).contacts[0].1, "待确认");
    d.act(2, Request, "侠1").unwrap();
    assert_eq!(d.roster(1, |_| true).contacts[0].1, "在线");
    assert_eq!(d.roster(2, |_| false).contacts[0].1, "离线");
    d.act(1, Block, "侠2").unwrap();
    assert!(d.roster(2, |_| true).contacts.is_empty());
    assert!(d.act(2, Request, "侠1").is_err());
    assert!(d.act(1, Request, "侠2").is_err());
    d.act(1, Block, "侠2").unwrap();
    d.act(1, Request, "侠2").unwrap();
    d.act(2, Accept, "侠1").unwrap();
    d.act(1, Remove, "侠2").unwrap();
    assert!(d.roster(2, |_| true).contacts.is_empty());
}
#[test]
fn presence_watchers_match_rosters_that_display_online_status_after_reload() {
    let mut d = book();
    d.act(1, Request, "侠2").unwrap();
    d.act(2, Accept, "侠1").unwrap();
    d.act(1, Request, "侠3").unwrap();
    d.act(4, Block, "侠1").unwrap();
    d.act(5, Found, "青墨").unwrap();
    d.act(1, Apply, "青墨").unwrap();
    let mut d: Directory = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
    assert_eq!(d.watchers(1).collect::<Set>(), Set::from([1, 2]));
    d.act(5, Approve, "侠1").unwrap();
    assert_eq!(d.watchers(1).collect::<Set>(), Set::from([1, 2, 5]));
    d.act(1, Remove, "侠2").unwrap();
    d.act(1, Leave, "").unwrap();
    assert_eq!(d.watchers(1).collect::<Set>(), Set::from([1]));
}

#[test]
fn guild_privileges_follow_membership_not_online_status() {
    let mut d = book();
    d.act(1, Found, "听雪").unwrap();
    assert!(d.act(2, Found, "听雪").is_err());
    for i in 2..=4 {
        d.act(i, Apply, "听雪").unwrap();
    }
    assert!(d.act(2, Approve, "侠3").is_err());
    d.act(1, Approve, "侠2").unwrap();
    assert!(d.act(2, Notice, "越权").is_err());
    d.act(1, Promote, "侠2").unwrap();
    d.act(2, Approve, "侠3").unwrap();
    assert!(d.act(1, Approve, "侠3").is_err());
    d.act(2, Deny, "侠4").unwrap();
    d.act(2, Notice, "风雷原见").unwrap();
    assert_eq!(d.roster(3, |_| false).notice, "风雷原见");
    assert!(d.act(2, Transfer, "侠3").is_err());
    assert!(d.act(2, Expel, "侠1").is_err());
    assert!(d.act(1, Leave, "").is_err());
    d.act(1, Transfer, "侠2").unwrap();
    d.act(1, Leave, "").unwrap();
    d.act(2, Expel, "侠3").unwrap();
    assert!(d.members(3).is_none());
    assert!(d.act(2, Disband, "").is_err());
    d.act(2, Disband, "听雪").unwrap();
    assert!(d.members(2).is_none());
}

#[test]
fn deleting_a_character_clears_both_sides_before_name_reuse() {
    let mut d = book();
    d.act(1, Found, "青墨").unwrap();
    assert!(d.is_leader(1));
    d.act(2, Apply, "青墨").unwrap();
    d.act(1, Approve, "侠2").unwrap();
    d.act(1, Promote, "侠2").unwrap();
    d.act(2, Request, "侠3").unwrap();
    d.act(3, Accept, "侠2").unwrap();
    d.act(2, Request, "侠4").unwrap();
    d.act(5, Block, "侠2").unwrap();
    d.forget(2);
    for id in 3..=5 {
        assert!(d.roster(id, |_| false).empty());
    }
    assert_eq!(d.members(1).unwrap().len(), 1);
    d.names.insert(6, "侠2".into());
    d.act(3, Request, "侠2").unwrap();
    assert_eq!(d.roster(6, |_| false).contacts.len(), 1);
    assert!(d.members(6).is_none());
}

#[test]
fn membership_index_survives_reload_and_all_removal_paths() {
    let mut d = book();
    d.act(1, Found, "青墨").unwrap();
    d.act(2, Apply, "青墨").unwrap();
    d.act(1, Approve, "侠2").unwrap();
    let raw = serde_json::to_string(&d).unwrap();
    assert!(!raw.contains("membership"));
    let mut d: Directory = serde_json::from_str(&raw).unwrap();
    assert_eq!(d.roster(2, |_| false).guild, "青墨");
    d.act(2, Leave, "").unwrap();
    assert!(d.members(2).is_none());
    d.act(2, Apply, "青墨").unwrap();
    d.act(1, Approve, "侠2").unwrap();
    d.act(1, Expel, "侠2").unwrap();
    assert!(d.members(2).is_none());
    d.act(2, Found, "归云").unwrap();
    d.act(3, Apply, "归云").unwrap();
    d.act(2, Approve, "侠3").unwrap();
    d.act(2, Disband, "归云").unwrap();
    assert!(d.members(2).is_none() && d.members(3).is_none());
    d.forget(1);
    assert!(d.members(1).is_none());
}
