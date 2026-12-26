use super::*;

#[test]
fn desktop_web_wire_rejects_stale_and_untrusted_fields() {
    let json = r#"{"version":2,"epoch":3,"sequence":1,"axis":[-1,0],"pressed":4,"held":1,"jump":true,"medicine":false}"#;
    let mut b = Binding {
        actor: CharacterId(57),
        epoch: 3,
        accepted: 0,
    };
    for s in [
        json.replace("[-1", "[-2"),
        json.replace(":3,", ":2,"),
        json.replace(":4,", ":8,"),
    ] {
        assert!(b.accept(serde_json::from_str(&s).unwrap()).is_none());
    }
    for key in ["actor", "gold", "damage", "position"] {
        assert!(serde_json::from_str::<Intent>(&format!(r#"{{"{key}":1,{}"#, &json[1..])).is_err());
    }
    let cmd = b.accept(serde_json::from_str(json).unwrap()).unwrap();
    assert_eq!(cmd.actor, CharacterId(57));
    assert!(cmd.actions.slots[2].pressed && cmd.actions.slots[0].held);
    assert!(b.accept(serde_json::from_str(json).unwrap()).is_none());
    let r = Reply::Welcome {
        version: VERSION,
        epoch: 3,
        actor: "57".into(),
    };
    assert_eq!(
        serde_json::from_slice::<Reply>(&serde_json::to_vec(&r).unwrap()).unwrap(),
        r
    );
}
