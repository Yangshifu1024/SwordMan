use super::{Value, audience, json, ledger, offers};

#[test]
fn explicit_audience() {
    assert!(audience(0, "all", &[]).is_err());
    assert!(audience(0, "{\"all\":true}", &[]).is_err());
    assert!(audience(1, "0", &[]).is_err());
    assert_eq!(audience(1, " 8 ", &[]).unwrap(), "account:8");
    assert!(audience(2, "", &[]).is_err());
    assert_eq!(audience(3, "", &[]).unwrap(), "all");
}
#[test]
fn filtered_dates() {
    let mut args = ["Umbrella", "20", "40", "1970-01-02", "1970-01-03"].map(String::from);
    let v: Value = serde_json::from_str(&audience(2, "", &args).unwrap()).unwrap();
    assert_eq!(
        v,
        json!({"school":"Umbrella","min_level":20,"max_level":40,"registered_from":57600,"registered_before":144000})
    );
    args.swap(1, 2);
    assert!(audience(2, "", &args).is_err());
    args.swap(1, 2);
    args.swap(3, 4);
    assert!(audience(2, "", &args).is_err());
}
#[test]
fn actions_follow_state() {
    assert!(
        !offers(2, &json!({"enabled":true}))
            .iter()
            .any(|a| a.1 == "enable")
    );
    assert!(offers(10, &json!({"已解除":1})).is_empty());
    assert!(
        offers(7, &json!({"状态":"paused"}))
            .iter()
            .any(|a| a.1 == "continue")
    );
    assert_eq!(offers(5, &json!({"类型":"玩家"})), [("传送回城", "recall")]);
}
#[test]
fn event_preserves_source() {
    let mut row = json!({"event":"大额 角色 #7 金币 -9，余额 11"});
    ledger(&mut row);
    assert_eq!(row["角色"], 7);
    assert_eq!(row["变动"], -9);
    assert_eq!(row["余额"], 11);
    let mut other = json!({"event":"成交"});
    ledger(&mut other);
    assert_eq!(other, json!({"event":"成交"}));
}
#[test]
fn mixed_events_and_timezones() {
    let mut events = [
        json!({"event":"成交"}),
        json!({"event":"管理调整 #13 金币 +11"}),
        json!({"event":"手动 角色13 金币 11 → 3 (-8)"}),
    ];
    events.iter_mut().for_each(ledger);
    assert_eq!(super::flows(&events), [11, 8, 3, 3]);
    assert_eq!(events[2]["余额"], 3);
    assert!(super::forms::csv(&events).contains("变动"));
    assert_eq!(
        super::display("at", &json!("2026-12-31T20:33:05Z")),
        "2027-01-01 04:33:05"
    );
    assert_eq!(
        super::display("时间", &json!("2026-12-31 20:33:05.123456")),
        "2027-01-01 04:33:05"
    );
}
