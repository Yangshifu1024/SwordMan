use super::*;
use serde_json::json;
#[test]
fn roundtrip_and_partial_delivery() {
    let v = json!({"kind":"你好","signed":-76,"a":[true,null,u64::MAX,0.625]});
    let f = Frame::new(GAME, 42, &v).unwrap();
    let b = f.bytes().unwrap();
    assert_eq!(b[4..8], [0, 1, 0, 2]);
    let mut reader = Reader::default();
    for c in &b[..b.len() - 1] {
        assert!(reader.read(&[*c][..]).is_err())
    }
    let decoded = reader.read(&b[b.len() - 1..]).unwrap();
    assert_eq!(f, decoded);
    assert_eq!(decoded.value().unwrap(), v);
}
#[test]
fn rejects_oversized_version_and_trailing_bytes() {
    let mut frame = Frame::new(ACCOUNT, 1, &true).unwrap();
    let mut buf = frame.bytes().unwrap();
    buf[4] = 0xf0;
    assert!(Reader::default().read(&buf[..]).is_err());
    buf[4] = 0;
    buf[0] = 255;
    assert!(Reader::default().read(&buf[..]).is_err());
    frame.body.push(0);
    assert!(frame.value().is_err());
    frame.body = vec![7, 1, 0];
    assert!(frame.value().is_err());
}
#[test]
fn external_endpoints_cannot_downgrade() {
    for bad in [
        "tcp://example.org:443",
        "tcp://192.168.1.2:90",
        "tls://host:0",
        "https://host:443",
        "tls://a/b:443",
        "tcp://127.0.0.1:0",
    ] {
        assert!(tls::endpoint(bad).is_none(), "{bad}");
    }
    assert_eq!(
        tls::endpoint("tls://game.example.org:443"),
        Some(("game.example.org", 443, true))
    );
    assert_eq!(
        tls::endpoint("tcp://127.0.0.1:8080"),
        Some(("127.0.0.1", 8080, false))
    );
}
