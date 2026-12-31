use super::*;
use std::{
    collections::BTreeMap, fs, io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream, Shutdown},
    path::Path, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    thread::JoinHandle,
};
use sha2::{Sha256, Digest};
pub(crate) fn bind(port: Option<u16>) -> Result<TcpListener> {
    check_window()?;
    for p in 48100..=48199 {
        if port.is_some_and(|n| n != p) {
            continue;
        }
        match TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, p)) {
            Err(e) if e.kind() == ErrorKind::AddrInUse => continue,
            r => return r,
        }
    }
    Err(ErrorKind::AddrInUse.into())
}
pub struct Server {
    pub port: u16,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
impl Server {
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
    pub(crate) fn start(
        port: Option<u16>,
        handler: impl Fn(
            Request,
            &mut BufReader<TcpStream>,
        ) -> Result<()> + Send + Sync + 'static,
    ) -> Result<Self> {
        let socket = bind(port)?;
        let port = socket.local_addr()?.port();
        socket.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let handler = Arc::new(handler);
        let worker = thread::spawn(move || {
            let mut clients: Vec<(TcpStream, JoinHandle<()>)> = vec![];
            while !signal.load(Ordering::Acquire) {
                clients.retain(|(_, t)| !t.is_finished());
                match socket.accept() {
                    Ok((s, _)) if clients.len() < 64 => {
                        if s.set_nonblocking(false).is_err() { continue; }
                        let Ok(copy) = s.try_clone() else { continue };
                        let h = handler.clone();
                        clients
                            .push((
                                copy,
                                thread::spawn(move || {
                                    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
                                    let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
                                    let mut reader = BufReader::new(s);
                                    if let Ok(r) = Request::parse(&mut reader) {
                                        let _ = h(r, &mut reader);
                                    }
                                }),
                            ));
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(4))
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            for (socket, _) in &clients {
                let _ = socket.shutdown(Shutdown::Both);
            }
            for (_, t) in clients {
                let _ = t.join();
            }
        });
        Ok(Self {
            port,
            stop,
            worker: Some(worker),
        })
    }
    pub fn serve(
        port: Option<u16>,
        handler: impl Fn(Request) -> Response + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::start(port, move |r, s| handler(r).write(s.get_mut()))
    }
}
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}
pub(crate) fn head(
    reader: &mut impl BufRead,
) -> Result<(String, BTreeMap<String, String>)> {
    let mut lines = reader.take(32768).lines();
    let first = lines.next().ok_or_else(|| bad("empty request"))??;
    let mut headers = BTreeMap::new();
    for line in lines {
        let line = line?;
        if line.is_empty() {
            return Ok((first, headers));
        }
        let (name, value) = line.split_once(':').ok_or_else(|| bad("missing colon"))?;
        headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
    }
    Err(bad("truncated headers"))
}
impl Request {
    fn parse(s: &mut impl BufRead) -> Result<Self> {
        let (line, headers) = head(s)?;
        let mut parts = line.split_whitespace();
        let method = parts.next().ok_or_else(|| bad("method"))?.to_owned();
        let path = parts.next().ok_or_else(|| bad("path"))?.to_owned();
        let len: usize = headers
            .get("content-length")
            .map_or(Ok(0), |n| n.parse())
            .map_err(|_| bad("length"))?;
        if len > 8 << 20 || headers.contains_key("transfer-encoding") {
            return Err(bad("need bounded content-length"));
        }
        let mut body = vec![0; len];
        s.read_exact(&mut body)?;
        Ok(Self {
            method,
            path,
            headers,
            body,
        })
    }
}
#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    pub mime: String,
    pub body: Vec<u8>,
    pub headers: BTreeMap<String, String>,
}
impl Response {
    pub fn new(status: u16, mime: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            mime: mime.into(),
            body: body.into(),
            headers: BTreeMap::new(),
        }
    }
    pub(crate) fn write(&self, s: &mut impl Write) -> Result<()> {
        write!(
            s,
            "HTTP/1.1 {} Fixture\r\nContent-Type: {}\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Length: {}\r\n",
            self.status, self.mime, self.body.len()
        )?;
        for (k, v) in &self.headers {
            write!(s, "{k}: {v}\r\n")?;
        }
        s.write_all(b"\r\n")?;
        s.write_all(&self.body)
    }
}
pub(crate) fn digest(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "webmanifest" => "application/manifest+json",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "ttf" => "font/ttf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}
/// Read only ordinary files, once, before serving. Replacing a path later cannot redirect a request.
pub struct Site(BTreeMap<String, Vec<u8>>);
impl Site {
    pub fn load(root: &Path) -> Result<Self> {
        use std::os::unix::fs::MetadataExt;
        fn walk(
            root: &Path,
            dir: &Path,
            map: &mut BTreeMap<String, Vec<u8>>,
        ) -> Result<()> {
            for entry in fs::read_dir(dir)? {
                let path = entry?.path();
                let meta = path.symlink_metadata()?;
                if meta.is_dir() {
                    walk(root, &path, map)?
                } else if meta.is_file() && meta.nlink() == 1 {
                    let name = path
                        .strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .ok_or_else(|| bad("non-UTF8 path"))?;
                    let mut options = fs::OpenOptions::new();
                    options.read(true);
                    #[cfg(target_os = "macos")]
                    {
                        use std::os::unix::fs::OpenOptionsExt;
                        // Darwin O_NOFOLLOW_ANY rejects links in every path component.
                        options.custom_flags(0x20000000);
                    }
                    let mut file = options.open(&path)?;
                    let opened = file.metadata()?;
                    if !opened.is_file() || opened.nlink() != 1
                        || (opened.dev(), opened.ino()) != (meta.dev(), meta.ino())
                    {
                        return Err(bad("file changed during snapshot"));
                    }
                    let mut bytes = Vec::new();
                    file.read_to_end(&mut bytes)?;
                    map.insert(name.into(), bytes);
                } else {
                    return Err(bad("links and special files forbidden"))
                }
            }
            Ok(())
        }
        let root = std::path::absolute(root)?;
        if root.components().any(|c| c == std::path::Component::ParentDir) {
            return Err(bad("parent path"));
        }
        for dir in root.ancestors() {
            if !dir.symlink_metadata()?.is_dir() {
                return Err(bad("linked root"));
            }
        }
        let mut map = BTreeMap::new();
        walk(&root, &root, &mut map)?;
        Ok(Self(map))
    }
    pub fn release(&self) -> Result<&str> {
        let html = std::str::from_utf8(
                self.0.get("index.html").ok_or_else(|| bad("index"))?,
            )
            .map_err(|_| bad("encoding"))?;
        html.split_once("data-release=\"")
            .and_then(|(_, s)| s.split('"').next())
            .filter(|s| s.len() == 20 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| bad("release"))
    }
    pub fn assets(&self) -> Result<BTreeMap<String, String>> {
        let prefix = format!("assets/{}/", self.release() ?);
        let map: BTreeMap<_, _> = self
            .0
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, v)| (k.clone(), digest(v)))
            .collect();
        if map.is_empty() {
            return Err(bad("no assets"));
        }
        Ok(map)
    }
    pub fn file(&self, url: &str, spa: bool) -> Response {
        let raw = url.split('?').next().unwrap_or("");
        let mut bytes = Vec::new();
        let mut it = raw.bytes();
        while let Some(b) = it.next() {
            if b == b'%' {
                let mut digit = || it.next().and_then(|v| (v as char).to_digit(16));
                let (Some(a), Some(b)) = (digit(), digit()) else {
                    return Response::new(400, "text/plain", "escape")
                };
                bytes.push((a * 16 + b) as u8)
            } else {
                bytes.push(b)
            }
        }
        let Ok(mut path) = String::from_utf8(bytes) else {
            return Response::new(400, "text/plain", "encoding")
        };
        if !path.starts_with('/') || path.contains("//")
            || path.contains(['\\', '\0', '%'])
            || path.split('/').any(|s| matches!(s, "." | ".."))
        {
            return Response::new(403, "text/plain", "path");
        }
        if path.ends_with('/') {
            path.push_str("index.html")
        }
        let mut key = &path[1..];
        if spa && !self.0.contains_key(key) {
            key = "index.html";
        }
        match self.0.get(key) {
            Some(b) => Response::new(200, mime(key), b.clone()),
            None => Response::new(404, "text/plain", "missing"),
        }
    }
}
pub type Requests = Arc<Mutex<Vec<Request>>>;

#[cfg(test)]
impl Site {
    pub(crate) fn checked(root: &Path) -> Result<Self> {
        let site = Site::load(root)?;
        let id = site.release()?;
        let files = &site.0;
        let worker = std::str::from_utf8(&files["sw.js"]).map_err(|_| bad("worker encoding"))?;
        assert_eq!(files["nodekeep-beta-sw.js"], worker.as_bytes());
        let prefix = format!("assets/{id}/");
        let mut sums = BTreeMap::new();
        let mut optional = BTreeMap::new();
        for (name, bytes) in files {
            if name.starts_with("assets/") { assert!(name.starts_with(&prefix)); }
            if let Some(key) = name.strip_prefix(&format!("{prefix}lazy/")) {
                optional.insert(key, json!([bytes.len(), digest(bytes)]));
            } else if !name.starts_with(&format!("{prefix}fonts/"))
                && !name.starts_with("licenses/")
                && !matches!(name.as_str(), "LICENSE" | "THIRD_PARTY_NOTICES.md" |
                    "THIRD_PARTY_NOTICES.txt" | "sw.js" | "nodekeep-beta-sw.js") {
                sums.insert(format!("./{name}"), digest(bytes));
            }
        }
        assert_eq!((sums.len(), optional.len()), (22, 8));
        let checks = worker.lines().find_map(|l| l.strip_prefix("const checksums = "))
            .ok_or_else(|| bad("checksums"))?;
        let actual: BTreeMap<String,String> = serde_json::from_str(checks)?;
        assert_eq!(actual, sums);
        // Reconstruct the packager's asset order with the entry page last.
        let entry = sums.remove("./index.html").unwrap();
        let mut ordered = serde_json::to_string(&sums)?;
        ordered.pop();
        ordered.push_str(&format!(",\"./index.html\":\"{entry}\"}}"));
        check_worker(worker,id,&serde_json::to_string(&optional)?,&ordered)?;
        println!("{} {id} required=22 optional=8 worker={}", root.display(), digest(worker.as_bytes()));
        Ok(site)
    }
}

#[cfg(test)]
#[path="../../../src/bin/nk-dashboard/embedded.rs"]
mod embedded;

#[cfg(test)]
pub(crate) fn check_worker(worker:&str,id:&str,optional:&str,ordered:&str)->Result<()> {
    let template=include_str!("../../../../app-rust/b/web/sw.js");
    let mut normalized=worker.to_owned();
    for (field,value,marker) in [
        ("release",format!("'{id}'"),"'@RELEASE@'"),
        ("optionalFiles",optional.to_owned(),"'@OPTIONAL@'"),
        ("checksums",ordered.to_owned(),"'@CHECKSUMS@'"),
    ] {
        let line=format!("const {field} = {value}\n");
        if normalized.matches(&line).count()!=1 { return Err(bad("worker data")); }
        normalized=normalized.replace(&line,&format!("const {field} = {marker}\n"));
    }
    // Exact pre-migration template, without retaining a second copy of its rules.
    if digest(normalized.as_bytes())=="db0c77354d1e02f2dfd5516fb5a1a164d20e34f5448312c87199beedfc0a15c9" {
        return Ok(())
    }
    let (prefix,rest)=template.split_once("/*@GLUE@*/").unwrap();
    let (middle,suffix)=rest.split_once("@RULES@").unwrap();
    let (bundle,data)=normalized.strip_prefix(prefix).and_then(|s|s.strip_suffix(suffix))
        .and_then(|s|s.split_once(middle)).ok_or_else(||bad("worker shell"))?;
    let (header,glue)=bundle.split_once('\n').ok_or_else(||bad("worker bindings"))?;
    let wasm=embedded::decode(data).ok_or_else(||bad("worker encoding"))?;
    if !wasm.starts_with(b"\0asm\x01\0\0\0") || embedded::encode(&wasm)!=data
        || header!=format!("/*offline {} {}*/",digest(glue.as_bytes()),digest(&wasm)) {
        return Err(bad("worker payload"));
    }
    Ok(())
}
