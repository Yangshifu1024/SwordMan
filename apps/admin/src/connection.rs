//! SSH 的标准输入输出直接承载管理协议，不在操作员的电脑上再开免认证端口。
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    net::{Ipv4Addr, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};
use transport::{Frame, Reader};

fn openssh_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let command = Command::new(program);
    // GUI 主程序的 windows_subsystem 不会阻止控制台子进程另开窗口。
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = command;
        command.creation_flags(CREATE_NO_WINDOW);
        command
    };
    command
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub host: String,
    pub port: String,
    pub user: String,
    pub identity: String,
    pub certificate: String,
    pub admin: String,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Book {
    pub profiles: Vec<Profile>,
    pub auto: bool,
}
pub fn directory() -> PathBuf {
    let path = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    path.join("swordman-admin")
}
impl Book {
    pub fn load() -> Self {
        std::fs::read(directory().join("servers.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self) -> io::Result<()> {
        let dir = directory();
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("servers.json"), serde_json::to_vec_pretty(self)?)
    }
}
enum Link {
    Local(TcpStream),
    Ssh(Child),
}
impl Drop for Link {
    fn drop(&mut self) {
        if let Self::Ssh(p) = self {
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}
impl Profile {
    pub(super) fn validate(&self) -> io::Result<(u16, u16)> {
        let port = |v: &str| {
            v.parse::<u16>()
                .ok()
                .filter(|n| *n != 0)
                .ok_or_else(|| io::Error::other("端口范围应为 1～65535"))
        };
        if self.host.starts_with('-')
            || self.user.starts_with('-')
            || !self
                .host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".:-_".contains(&b))
            || !self
                .user
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            || (!self.host.is_empty() && self.user.is_empty())
        {
            return Err(io::Error::other("请核对 SSH 主机与用户名"));
        }
        if self.host.is_empty()
            && (!self.user.is_empty() || !self.certificate.is_empty() || !self.identity.is_empty())
        {
            return Err(io::Error::other("远程连接需要 SSH 主机"));
        }
        Ok((port(&self.port)?, port(&self.admin)?))
    }
    fn connect(&self) -> io::Result<Link> {
        let (ssh_port, admin) = self.validate()?;
        if self.host.is_empty() {
            let s = TcpStream::connect_timeout(
                &(Ipv4Addr::LOCALHOST, admin).into(),
                Duration::from_secs(3),
            )?;
            s.set_read_timeout(Some(Duration::from_secs(12)))?;
            s.set_write_timeout(Some(Duration::from_secs(5)))?;
            s.set_nodelay(true)?;
            return Ok(Link::Local(s));
        }
        let mut cmd = openssh_command("ssh");
        cmd.args([
            "-T",
            "-F",
            "none",
            "-o",
            "BatchMode=yes",
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            "ConnectTimeout=8",
            "-o",
            "ServerAliveInterval=8",
            "-o",
            "ServerAliveCountMax=2",
            "-o",
            "ForwardAgent=no",
            "-o",
            "ControlMaster=no",
            "-p",
            &ssh_port.to_string(),
            "-l",
            &self.user,
            "-W",
            &format!("127.0.0.1:{admin}"),
        ]);
        if !self.identity.is_empty() {
            cmd.arg("-i")
                .arg(&self.identity)
                .args(["-o", "IdentitiesOnly=yes"]);
        }
        if !self.certificate.is_empty() {
            if self.certificate.contains(['"', '\n', '\r', '%']) {
                return Err(io::Error::other("证书路径包含特殊字符"));
            }
            cmd.arg("-o").arg(format!(
                "CertificateFile=\"{}\"",
                self.certificate.replace('\\', "/")
            ));
        }
        cmd.arg(&self.host)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        Ok(Link::Ssh(cmd.spawn()?))
    }
    fn fingerprint(&self) -> io::Result<(String, Vec<u8>)> {
        let (port, _) = self.validate()?;
        let scan = openssh_command("ssh-keyscan")
            .args([
                "-T",
                "5",
                "-p",
                &port.to_string(),
                "-t",
                "ed25519",
                &self.host,
            ])
            .output()?;
        if !scan.status.success() || scan.stdout.is_empty() {
            return Err(io::Error::other(
                "无法读取主机公钥，请在系统 OpenSSH 中核对 known_hosts",
            ));
        }
        let mut cmd = openssh_command("ssh-keygen")
            .args(["-lf", "-", "-E", "sha256"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        cmd.stdin.take().unwrap().write_all(&scan.stdout)?;
        let result = cmd.wait_with_output()?;
        if !result.status.success() {
            return Err(io::Error::other("主机指纹不可用"));
        }
        Ok((
            String::from_utf8_lossy(&result.stdout).trim().to_owned(),
            scan.stdout,
        ))
    }
}
impl Link {
    fn call(&mut self, id: u64, value: &Value) -> io::Result<Value> {
        let frame = Frame::new(transport::ADMIN, id, value)?;
        if frame.body.len() > transport::MAX_ADMIN {
            return Err(io::Error::other("请求超过 64 KiB"));
        }
        let mut r = Reader::default();
        let answer = match self {
            Self::Local(s) => {
                frame.write(&mut *s)?;
                r.read(s)?
            }
            Self::Ssh(p) => {
                frame.write(p.stdin.as_mut().unwrap())?;
                r.read(p.stdout.as_mut().unwrap())?
            }
        };
        if answer.id != id || answer.kind != transport::RESULT {
            return Err(io::Error::other("管理协议不兼容，请检查 GitHub Releases"));
        }
        answer.value()
    }
}

pub struct Worker {
    pub tx: mpsc::Sender<Value>,
    pub rx: mpsc::Receiver<(String, Value, Option<u64>)>,
}
impl Worker {
    pub fn start(profile: Profile) -> Self {
        let (tx, requests) = mpsc::channel::<Value>();
        let (feedback, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut id = 0;
            let mut delay = 1;
            let mut check = None;
            let mut first = true;
            loop {
                let mut link = match profile.connect() {
                    Ok(link) => link,
                    Err(e) => {
                        if feedback
                            .send(("offline".into(), json!(e.to_string()), None))
                            .is_err()
                        {
                            break;
                        }
                        if requests
                            .recv_timeout(Duration::from_secs(delay))
                            .is_err_and(|e| matches!(e, mpsc::RecvTimeoutError::Disconnected))
                        {
                            break;
                        }
                        delay = (delay * 2).min(15);
                        continue;
                    }
                };
                let mut call = json!({"op":"hello"});
                loop {
                    id += 1;
                    let op = call["op"].as_str().unwrap().to_string();
                    let view = call
                        .as_object_mut()
                        .and_then(|obj| obj.remove("_view"))
                        .and_then(|v| v.as_u64());
                    // 路由标记仅用于本地拆分多组查询，不进入管理协议。
                    let route = call
                        .as_object_mut()
                        .and_then(|o| o.remove("_route"))
                        .and_then(|v| v.as_str().map(str::to_owned));
                    let result = link.call(id, &call);
                    match result {
                        Ok(v) => {
                            if op == "hello" {
                                first = false;
                                delay = 1;
                            }
                            if feedback.send((route.unwrap_or(op), v, view)).is_err() {
                                return;
                            }
                        }
                        Err(e) => {
                            if op == "confirm" {
                                check = Some(json!({"op":"result","key":call["key"]}));
                            }
                            if first && !profile.host.is_empty() {
                                first = false;
                                let known = if profile.port == "22" {
                                    profile.host.clone()
                                } else {
                                    format!("[{}]:{}", profile.host, profile.port)
                                };
                                if openssh_command("ssh-keygen")
                                    .args(["-F", &known])
                                    .output()
                                    .is_ok_and(|o| !o.status.success())
                                    && let Ok((fingerprint, bytes)) = profile.fingerprint()
                                {
                                    if feedback
                                        .send(("fingerprint".into(), json!(fingerprint), None))
                                        .is_err()
                                    {
                                        return;
                                    }
                                    let Ok(trust) = requests.recv() else { return };
                                    if trust["op"] != "trust" {
                                        return;
                                    }
                                    if let Err(e) = trust_host(&bytes) {
                                        let _ = feedback.send((
                                            "offline".into(),
                                            json!(e.to_string()),
                                            None,
                                        ));
                                        return;
                                    }
                                    break;
                                }
                            }
                            if feedback
                                .send((
                                    "offline".into(),
                                    json!(format!("连接中断，核对主机与凭据。{e}")),
                                    None,
                                ))
                                .is_err()
                            {
                                return;
                            }
                            std::thread::sleep(Duration::from_secs(delay));
                            delay = (delay * 2).min(15);
                            break;
                        }
                    }
                    call = if let Some(v) = check.take() {
                        v
                    } else {
                        match requests.recv_timeout(Duration::from_secs(20)) {
                            Ok(v) => v,
                            Err(mpsc::RecvTimeoutError::Timeout) => json!({"op":"hello"}),
                            Err(_) => return,
                        }
                    };
                }
            }
        });
        Self { tx, rx }
    }
}
fn trust_host(bytes: &[u8]) -> io::Result<()> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or_else(|| io::Error::other("找不到主目录"))?;
    let dir = PathBuf::from(home).join(".ssh");
    std::fs::create_dir_all(&dir)?;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(dir.join("known_hosts"))?;
    file.write_all(b"\n")?;
    file.write_all(bytes)
}

#[cfg(test)]
mod tests;
