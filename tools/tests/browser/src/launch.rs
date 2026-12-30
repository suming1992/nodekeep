//! The only subprocess boundary. Never accept a program, flags or profile from a caller.
use super::*;
use std::{
    fs, io::{BufReader, Read, Write},
    net::TcpStream, os::unix::fs::DirBuilderExt, path::PathBuf,
    process::{Child, Command, Stdio},
};
const CHROME: &str = "/Users/apple/.local/share/nodekeep-dev/Google Chrome.app/Contents/MacOS/Google Chrome";
const BASE: &str = "/private/tmp";
fn policy() -> String {
    let mut rules = String::from(
        r#"(version 1)(allow default)
(deny file-write* (subpath "/Users/apple"))
(deny file-read-data (require-all (subpath "/Users/apple") (require-not (subpath "/Users/apple/.local/share/nodekeep-dev/Google Chrome.app"))))
(deny file-read* (subpath "/Users/apple/Documents")(subpath "/Users/apple/Desktop")(subpath "/Users/apple/.ssh")(subpath "/Users/apple/.config")(subpath "/Users/apple/Library/Keychains"))
(allow file-read* (literal "/Users/apple")(literal "/Users/apple/.local")(literal "/Users/apple/.local/share")(literal "/Users/apple/.local/share/nodekeep-dev"))
(allow file-read* (subpath "/Users/apple/.local/share/nodekeep-dev/Google Chrome.app"))
(deny file-read* file-write* (subpath "/Users/apple/Library/Application Support/Google/Chrome")(subpath "/Users/apple/Library/Application Support/Microsoft Edge")(subpath "/Users/apple/Library/Safari"))
(deny network-outbound (remote ip "*:*"))
(allow network-outbound "#,
    );
    for port in 48100..=48199 {
        rules.push_str(&format!("(remote ip \"localhost:{port}\")"))
    }
    rules.push(')');
    rules
}
pub(crate) struct Process {
    child: Option<Child>,
    profile: PathBuf,
    pub port: u16,
}
impl Process {
    pub fn pid(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }
    pub fn start() -> Result<Self> {
        let listener = bind(None)?;
        let port = listener.local_addr()?.port();
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(Error::other)?
            .as_nanos();
        let profile = PathBuf::from(BASE)
            .join(format!("nodekeep-test-{}-{nonce}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&profile)?;
        let mut this = Self { child: None, profile, port };
        this.spawn(listener)?;
        Ok(this)
    }
    pub fn restart(mut self) -> Result<Self> {
        self.reap()?;
        self.spawn(bind(None)?)?;
        Ok(self)
    }
    fn spawn(&mut self, listener: std::net::TcpListener) -> Result<()> {
        check_window()?;
        if !self.profile.symlink_metadata()?.is_dir() {
            return Err(bad("profile replaced"));
        }
        let port = listener.local_addr()?.port();
        self.port = port;
        drop(listener);
        self.child = Some(
            Command::new("/usr/bin/sandbox-exec")
                .env_clear()
                .env("HOME", &self.profile)
                .env("TMPDIR", &self.profile)
                .args([
                    "-p",
                    &policy(),
                    CHROME,
                    "--headless=new",
                    "--no-sandbox",
                    "--disable-gpu",
                    "--use-mock-keychain",
                    "--password-store=basic",
                    "--disable-background-timer-throttling",
                    "--disable-renderer-backgrounding",
                    "--no-first-run",
                    "--no-default-browser-check",
                    "--disable-background-networking",
                    "--disable-extensions",
                    "--disable-default-apps",
                    "--disable-component-extensions-with-background-pages",
                    "--disable-features=OptimizationGuideModelDownloading,MediaRouter,Translate,ChromeWhatsNewUI",
                    "--disable-component-update",
                    "--disable-sync",
                    "--disable-breakpad",
                    "--no-proxy-server",
                    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
                ])
                .arg(format!("--user-data-dir={}", self.profile.display()))
                .arg("--remote-debugging-address=127.0.0.1")
                .arg(format!("--remote-debugging-port={port}"))
                .arg("about:blank")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
        Ok(())
    }
    pub fn version(&mut self, timeout: Duration) -> Result<(String, String)> {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Some(code) = self.child.as_mut().unwrap().try_wait()? {
                return Err(Error::other(format!("Chrome exited {code}")));
            }
            if let Ok(mut s) = TcpStream::connect((
                std::net::Ipv4Addr::LOCALHOST,
                self.port,
            )) {
                s.set_read_timeout(Some(Duration::from_secs(1)))?;
                write!(
                    s,
                    "GET /json/version HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
                    self.port
                )?;
                let mut reader = BufReader::new(s);
                let (_, headers) = head(&mut reader)?;
                let n = headers
                    .get("content-length")
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|n| *n <= 65536)
                    .ok_or_else(|| bad("version length"))?;
                let mut buf = vec![0; n];
                reader.read_exact(&mut buf)?;
                let v: Value = serde_json::from_slice(&buf)?;
                let path = v["webSocketDebuggerUrl"]
                    .as_str()
                    .and_then(|s| {
                        s.strip_prefix(&format!("ws://127.0.0.1:{}", self.port))
                    })
                    .filter(|p| p.starts_with("/devtools/browser/"))
                    .ok_or_else(|| bad("debug endpoint"))?;
                return Ok((
                    v["Browser"].as_str().unwrap_or_default().into(),
                    path.into(),
                ));
            }
            thread::sleep(Duration::from_millis(40));
        }
        Err(ErrorKind::TimedOut.into())
    }
    fn reap(&mut self) -> Result<()> {
        if let Some(c) = self.child.as_mut() {
            for _ in 0..25 {
                if c.try_wait()?.is_some() {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            if c.try_wait()?.is_none() {
                let _ = c.kill();
            }
            c.wait()?;
            self.child = None;
        }
        Ok(())
    }
    pub fn shutdown(&mut self) -> Result<()> {
        self.reap()?;
        if self.profile.as_os_str().is_empty() {
            return Ok(());
        }
        for _ in 0..20 {
            match fs::remove_dir_all(&self.profile) {
                Ok(()) => { self.profile.clear(); return Ok(()) }
                Err(e) if e.kind() == ErrorKind::NotFound => { self.profile.clear(); return Ok(()) }
                Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty => {
                    thread::sleep(Duration::from_millis(30))
                }
                Err(e) => return Err(e),
            }
        }
        Err(Error::other("profile cleanup failed"))
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if let Err(e) = self.shutdown() {
            eprintln!("cleanup: {e}")
        }
    }
}
#[test]
#[ignore = "isolated Chrome only"]
fn abnormal_exit() -> Result<()> {
    for early in [false, true] {
        let mut p = Process::start()?;
        let path = p.profile.clone();
        let port = p.port;
        if early {
            p.version(Duration::from_secs(10))?;
            p.child.as_mut().unwrap().kill()?;
            p.child.as_mut().unwrap().wait()?;
        }
        assert!(
            p.version(if early { Duration::from_secs(1) } else { Duration::ZERO })
            .is_err()
        );
        drop(p);
        assert!(! path.exists());
        bind(Some(port))?;
        println!("early={early} released {port} and {}", path.display());
    }
    Ok(())
}
