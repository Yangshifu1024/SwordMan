use super::*;
#[test]
fn local_has_no_ssh_and_remote_requires_a_valid_user() {
    let mut p = Profile {
        port: "22".into(),
        admin: "12345".into(),
        ..Default::default()
    };
    assert_eq!(p.validate().unwrap(), (22, 12345));
    p.identity = "/path/key".into();
    assert!(p.validate().is_err());
    p.host = "ops.example.com".into();
    assert!(p.validate().is_err());
    p.user = "ops".into();
    assert!(p.validate().is_ok());
    p.host = "-invalid".into();
    assert!(p.validate().is_err());
    p.host = "127.0.0.1".into();
    p.admin = "0".into();
    assert!(p.validate().is_err());
}
#[test]
fn connection_speaks_the_management_protocol() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let task = std::thread::spawn(move || {
        let (mut socket, peer) = server.accept().unwrap();
        assert!(peer.ip().is_loopback());
        let frame = Reader::default().read(&mut socket).unwrap();
        assert_eq!(frame.kind, transport::ADMIN);
        assert_eq!(frame.value().unwrap()["op"], "hello");
        Frame::new(transport::RESULT, frame.id, &json!({"protocol":1}))
            .unwrap()
            .write(&mut socket)
            .unwrap();
    });
    let profile = Profile {
        port: "22".into(),
        admin: port.to_string(),
        ..Default::default()
    };
    let mut link = profile.connect().unwrap();
    assert_eq!(
        link.call(42, &json!({"op":"hello"})).unwrap()["protocol"],
        1
    );
    task.join().unwrap();
}
