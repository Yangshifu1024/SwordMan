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

#[cfg(windows)]
#[test]
fn openssh_child_has_no_console() {
    const PROBE: &str = "SWORDMAN_TEST_SSH_CONSOLE";
    if std::env::var_os(PROBE).is_some() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleCP() -> u32;
        }
        // SAFETY: 无参数，未附加控制台的进程返回 0。
        assert_eq!(unsafe { GetConsoleCP() }, 0);
        println!("console-probe-ok");
        return;
    }

    // 复用测试程序作为控制台子进程，同时验证无窗口时仍能通过管道回传数据。
    let result = openssh_command(std::env::current_exe().unwrap())
        .env(PROBE, "1")
        .args([
            "--exact",
            "connection::tests::openssh_child_has_no_console",
            "--nocapture",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("console-probe-ok"));
}
