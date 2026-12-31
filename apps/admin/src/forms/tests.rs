use super::*;
#[test]
fn no_accidental_global_delivery() {
    assert!(request("mail", "", &["标题".into()], "补发").is_err());
    let fields = ["标题", "说明", "account:42", "20"].map(String::from);
    let result = request("reward", "", &fields, "补发").unwrap();
    assert_eq!(result["data"]["audience"], json!({"account":42}));
    assert_eq!(result["data"]["reward"]["gold"], 20);
    let fields = ["限时活动", "周末", "all", "2", "3", "4"].map(String::from);
    let task = request("activity", "", &fields, "活动").unwrap();
    assert_eq!(task["data"]["rates"], json!([2, 3, 4]));
    assert_eq!(task["data"]["audience"], json!({"all":true}));
}
#[test]
fn cash_is_signed_and_csv_does_not_run_formulas() {
    let req = request("gold", "99", &["-4".into()], "误发").unwrap();
    assert_eq!(req["target"], 99);
    assert_eq!(req["action"], "adjust");
    assert_eq!(req["data"], json!({"gold":-4}));
    let sheet = csv(&[json!({"reason":"=2+3"})]);
    assert!(sheet.contains("'=2+3"));
}

#[test]
fn list_is_deduplicated_and_never_becomes_global() {
    assert_eq!(
        actor_list("\u{feff}42\r\n11,42，12").unwrap(),
        vec![11, 12, 42]
    );
    for source in ["", "all", "1\n编号", "1,-1", "0", "1,2,3.0"] {
        assert!(actor_list(source).is_err());
    }
}
