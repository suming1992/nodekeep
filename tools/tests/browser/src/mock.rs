//! Stateful loopback sing-box test double. The panel omits some fields when decoding.
//! Preserve their field numbers here so independent clients see the original frames.
use super::{wire::*, websocket as ws, *};
use std::{
    collections::BTreeMap, io::{Write, BufReader},
    net::TcpStream, sync::{Arc, Condvar, Mutex, mpsc},
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Clone, Message)]
pub struct GroupSnapshot {
    #[prost(string, tag = "1")]
    pub tag: String,
    #[prost(string, tag = "2")]
    pub kind: String,
    #[prost(bool, tag = "3")]
    pub selectable: bool,
    #[prost(string, tag = "4")]
    pub selected: String,
    #[prost(bool, tag = "5")]
    pub expanded: bool,
    #[prost(message, repeated, tag = "6")]
    pub items: Vec<GroupItem>,
}
#[derive(Clone, Message)]
pub struct GroupList {
    #[prost(message, repeated, tag = "1")]
    pub groups: Vec<GroupSnapshot>,
}
#[derive(Clone, Message)]
pub struct Stats {
    #[prost(uint64, tag = "1")]
    pub memory: u64,
    #[prost(int64, tag = "2")]
    pub goroutines: i64,
    #[prost(int64, tag = "3")]
    pub connections_in: i64,
    #[prost(int64, tag = "4")]
    pub connections_out: i64,
    #[prost(bool, tag = "5")]
    pub traffic_available: bool,
    #[prost(int64, tag = "6")]
    pub upload: i64,
    #[prost(int64, tag = "7")]
    pub download: i64,
    #[prost(int64, tag = "8")]
    pub upload_total: i64,
    #[prost(int64, tag = "9")]
    pub download_total: i64,
}
pub fn frame(flag: u8, payload: &[u8]) -> Vec<u8> {
    let mut b = vec![flag];
    b.extend((payload.len() as u32).to_be_bytes());
    b.extend(payload);
    b
}
fn escape(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub fn trailer(code: u16, message: &str) -> Vec<u8> {
    let mut text = format!("grpc-status: {code}\r\n");
    if !message.is_empty() {
        text += &format!("grpc-message: {}\r\n", escape(message));
    }
    frame(128, text.as_bytes())
}
pub fn frames(mut b: &[u8]) -> Result<Vec<(u8, &[u8])>> {
    let mut out = vec![];
    while !b.is_empty() {
        if b.len() < 5 {
            return Err(bad("short envelope"));
        }
        let n = u32::from_be_bytes(b[1..5].try_into().unwrap()) as usize;
        if n > b.len() - 5 {
            return Err(bad("truncated payload"));
        }
        out.push((b[0], &b[5..5 + n]));
        b = &b[5 + n..];
    }
    Ok(out)
}
#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Confirm,
    Unconfirmed,
    Fail(u16, String),
}
#[derive(Clone, Debug)]
pub enum Push {
    Bytes(Vec<u8>),
    End,
    Abort,
}
struct GateState {
    method: Option<String>,
    released: bool,
}
pub struct Hold {
    gate: Arc<(Mutex<GateState>, Condvar)>,
}
impl Hold {
    pub fn release(self) {}
}
impl Drop for Hold {
    fn drop(&mut self) {
        let mut gate = self.gate.0.lock().unwrap();
        gate.released = true;
        self.gate.1.notify_all();
    }
}
const HOLD_LIMIT: Duration = Duration::from_secs(8);
fn wait_for_gate(gate: &Arc<(Mutex<GateState>, Condvar)>, method: &str) {
    let (lock, signal) = &**gate;
    let mut gate = lock.lock().unwrap();
    if gate.released || gate.method.as_deref() != Some(method) {
        return;
    }
    let deadline = Instant::now() + HOLD_LIMIT;
    while !gate.released && gate.method.as_deref() == Some(method) {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let (next, _) = signal.wait_timeout(gate, deadline - now).unwrap();
        gate = next;
    }
}
#[derive(Debug, Clone)]
pub struct Record {
    id: u64,
    pub method: String,
    pub websocket: bool,
    pub authorized: bool,
    pub payload: Vec<u8>,
    pub status: Option<u16>,
    pub cancelled: bool,
}
pub struct State {
    pub token: Option<String>,
    pub delay: Duration,
    pub select: Mode,
    pub url_test: Mode,
    pub close: Mode,
    pub url_delay: i32,
    pub version: Version,
    pub stats: Stats,
    pub groups: GroupList,
    pub outbounds: Outbounds,
    pub connections: Vec<ConnectionRow>,
    pub closed: Vec<ConnectionRow>,
    pub requests: Vec<Record>,
    pub opens: BTreeMap<String, usize>,
    pub pushes: BTreeMap<String, usize>,
    pub initial: BTreeMap<String, usize>,
    next_id: u64,
    subscribers: BTreeMap<u64, (String, mpsc::Sender<Push>)>,
    gate: Arc<(Mutex<GateState>, Condvar)>,
}
impl Default for State {
    fn default() -> Self {
        let item = |tag: &str, kind: &str, delay| GroupItem {
            tag: tag.into(),
            kind: kind.into(),
            time: if delay > 0 { 1760000000 } else { 0 },
            delay,
        };
        let group = |tag: &str, kind: &str, selectable| GroupSnapshot {
            tag: tag.into(),
            kind: kind.into(),
            selectable,
            selected: "Node-A".into(),
            expanded: true,
            items: vec![item("Node-A", "shadowsocks", 0), item("Node-B", "vmess", 0)],
        };
        Self {
            token: None,
            delay: Duration::ZERO,
            select: Mode::Confirm,
            url_test: Mode::Confirm,
            close: Mode::Confirm,
            url_delay: 321,
            version: Version {
                version: "1.12.0".into(),
                api: 1,
            },
            stats: Stats {
                memory: 134217728,
                goroutines: 12,
                connections_in: 2,
                connections_out: 2,
                traffic_available: true,
                upload: 1200,
                download: 3400,
                upload_total: 13000,
                download_total: 27000,
            },
            groups: GroupList {
                groups: vec![
                    group("Proxy", "selector", true), group("Auto", "urltest", false)
                ],
            },
            outbounds: Outbounds {
                items: vec![
                    item("Node-A", "shadowsocks", 55), item("Node-B", "vmess", 142),
                    item("DIRECT", "direct", 0)
                ],
            },
            connections: (1..=2).map(sample_connection).collect(),
            closed: vec![],
            requests: vec![],
            opens: BTreeMap::new(),
            pushes: BTreeMap::new(),
            initial: BTreeMap::new(),
            next_id: 0,
            subscribers: BTreeMap::new(),
            gate: Arc::new((
                Mutex::new(GateState { method: None, released: true }),
                Condvar::new(),
            )),
        }
    }
}
/// Keep the legacy shape, but only use documentation networks.
fn sample_connection(n: u32) -> ConnectionRow {
    let first = n == 1;
    let outbound = if first { "Node-A" } else { "Node-B" };
    ConnectionRow {
        id: format!("conn-{n}"),
        inbound: "mixed-in".into(),
        inbound_type: "mixed".into(),
        ip_version: 4,
        network: "tcp".into(),
        source: format!("192.0.2.10:{}", 50999 + n),
        destination: format!("198.51.100.{n}:443"),
        domain: if first { "example.com" } else { "api.test" }.into(),
        protocol: if first { "tls" } else { "http" }.into(),
        from_outbound: "Proxy".into(),
        created_at: if first { 1760000000 } else { 1760000010 },
        uplink_total: if first { 10000 } else { 3000 },
        downlink_total: if first { 20000 } else { 7000 },
        rule: if first { "domain_suffix:example.com" } else { "domain:api.test" }.into(),
        outbound: outbound.into(),
        outbound_type: if first { "shadowsocks" } else { "vmess" }.into(),
        chain_list: vec!["Proxy".into(), outbound.into()],
        process_info: Some(ProcessInfo {
            process_id: if first { 1234 } else { 2345 },
            process_path: if first { "/usr/bin/curl" } else { "/usr/bin/wget" }.into(),
            ..Default::default()
        }),
        ..Default::default()
    }
}
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}
const STREAMS: [&str; 5] = [
    "SubscribeGroups",
    "SubscribeOutbounds",
    "SubscribeStatus",
    "SubscribeConnections",
    "SubscribeLog",
];
impl State {
    pub fn reset_connections(&mut self) {
        self.closed.clear();
        self.events(
            ConnectionEvents {
                reset: true,
                events: vec![],
            },
            true,
        );
    }
    pub fn drop_subscriptions(&mut self, method: Option<&str>) -> usize {
        STREAMS
            .iter()
            .filter(|s| method.is_none_or(|m| m == **s))
            .map(|s| self.push(s, Push::End))
            .sum()
    }
    fn begin(&mut self, method: &str, websocket: bool, authorized: bool) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.requests.push(Record {
            id, method: method.into(), websocket, authorized,
            payload: vec![], status: None, cancelled: false,
        });
        id
    }

    // Clearing the visible history does not cancel live streams or reuse their IDs.
    fn update(&mut self, id: u64, edit: impl FnOnce(&mut Record)) {
        if let Some(row) = self.requests.iter_mut().rev().find(|row| row.id == id) {
            edit(row);
        }
    }

    pub fn active(&self, method: &str) -> usize {
        self.subscribers.values().filter(|(name, _)| name == method).count()
    }
    pub fn push(&mut self, method: &str, push: Push) -> usize {
        *self.pushes.entry(method.into()).or_default() += 1;
        self.subscribers.values()
            .filter(|(name, tx)| name == method && tx.send(push.clone()).is_ok())
            .count()
    }
    pub fn publish(&mut self, method: &str, msg: &impl Message) -> usize {
        self.push(method, Push::Bytes(frame(0, &msg.encode_to_vec())))
    }
    pub fn snapshot(&self, method: &str) -> Option<Vec<u8>> {
        Some(
            match method {
                "SubscribeGroups" => self.groups.encode_to_vec(),
                "SubscribeOutbounds" => self.outbounds.encode_to_vec(),
                "SubscribeStatus" => self.stats.encode_to_vec(),
                "SubscribeConnections" => {
                    ConnectionEvents {
                        reset: false,
                        events: self
                            .connections
                            .iter()
                            .map(|c| ConnectionEvent {
                                id: c.id.clone(),
                                connection: Some(c.clone()),
                                ..Default::default()
                            })
                            .collect(),
                    }
                        .encode_to_vec()
                }
                _ => return None,
            },
        )
    }
    pub fn broadcast(&mut self, method: &str) {
        if let Some(b) = self.snapshot(method) {
            self.push(method, Push::Bytes(frame(0, &b)));
        }
    }
    pub fn events(&mut self, batch: ConnectionEvents, apply: bool) {
        if apply {
            if batch.reset {
                self.connections.clear()
            }
            for e in &batch.events {
                let id = if e.id.is_empty() {
                    e.connection.as_ref().map_or("", |c| &c.id)
                } else {
                    &e.id
                };
                let pos = self.connections.iter().position(|c| c.id == id);
                match e.kind {
                    0 => {
                        if let Some(c) = &e.connection {
                            if let Some(i) = pos {
                                self.connections[i] = c.clone()
                            } else {
                                self.connections.push(c.clone())
                            }
                        }
                    }
                    1 => {
                        if let Some(i) = pos {
                            let c = &mut self.connections[i];
                            if let Some(next) = &e.connection {
                                *c = next.clone();
                            }
                            c.uplink_total += e.uplink_delta;
                            c.downlink_total += e.downlink_delta;
                            if e.closed_at != 0 {
                                c.closed_at = e.closed_at;
                            }
                        }
                    }
                    2 => {
                        let row = pos.map(|i| self.connections.remove(i));
                        if let Some(mut c) = e.connection.clone().or(row)
                            && !self.closed.iter().any(|v| v.id == c.id)
                        {
                            if c.closed_at == 0 {
                                c.closed_at = if e.closed_at != 0 {
                                    e.closed_at
                                } else {
                                    now()
                                };
                            }
                            self.closed.push(c)
                        }
                    }
                    _ => {}
                }
            }
        }
        self.publish("SubscribeConnections", &batch);
    }
    pub fn disconnect(&mut self, id: &str) -> bool {
        let Some(mut row) = self.connections.iter().find(|c| c.id == id).cloned() else {
            return false
        };
        row.closed_at = now();
        self.events(
            ConnectionEvents {
                reset: false,
                events: vec![
                    ConnectionEvent { kind : 2, id : id.into(), closed_at : row
                    .closed_at, connection : Some(row),..Default::default() }
                ],
            },
            true,
        );
        true
    }
    fn unary(
        &mut self,
        m: &str,
        b: &[u8],
    ) -> std::result::Result<Vec<u8>, (u16, String)> {
        let invalid = |_| (3, "invalid request".into());
        match m {
            "GetVersion" => return Ok(self.version.encode_to_vec()),
            "GetStartedAt" => return Ok(Interval { interval: now() }.encode_to_vec()),
            "GetDefaultLogLevel" => return Ok(vec![8, 4]),
            "GetClashModeStatus" | "ClearLogs" | "SetClashMode" | "SetGroupExpand"
            | "GetDeprecatedWarnings" => {}
            "SelectOutbound" => {
                let q = SelectOutbound::decode(b).map_err(invalid)?;
                let group = self
                    .groups
                    .groups
                    .iter_mut()
                    .find(|g| g.tag == q.group)
                    .ok_or_else(|| (5, format!("group not found: {}", q.group)))?;
                if !group.selectable {
                    return Err((9, format!("group is not selectable: {}", q.group)));
                }
                if !group.items.iter().any(|v| v.tag == q.outbound) {
                    return Err((3, format!("outbound not in group: {}", q.outbound)));
                }
                match &self.select {
                    Mode::Confirm => {
                        group.selected = q.outbound;
                        self.broadcast("SubscribeGroups")
                    }
                    Mode::Unconfirmed => {}
                    Mode::Fail(c, s) => return Err((*c, s.clone())),
                }
            }
            "URLTest" => {
                let tag = UrlTest::decode(b).map_err(invalid)?.outbound;
                if tag.is_empty() {
                    return Err((3, "outboundTag is required".into()));
                }
                if let Mode::Fail(c, s) = &self.url_test {
                    return Err((*c, s.clone()));
                }
                let items = self
                    .outbounds
                    .items
                    .iter()
                    .chain(self.groups.groups.iter().flat_map(|g| g.items.iter()));
                let timestamp = items.clone().map(|v| v.time).fold(now(), i64::max) + 1;
                let node = items.clone().any(|v| v.tag == tag);
                if !node && !self.groups.groups.iter().any(|g| g.tag == tag) {
                    return Err((5, format!("outbound not found: {tag}")));
                }
                if self.url_test == Mode::Confirm {
                    let update = |v: &mut GroupItem| {
                        v.time = timestamp;
                        v.delay = self.url_delay;
                    };
                    for v in &mut self.outbounds.items {
                        if v.tag == tag {
                            update(v)
                        }
                    }
                    for g in &mut self.groups.groups {
                        for v in &mut g.items {
                            if v.tag == tag || !node && g.tag == tag {
                                update(v)
                            }
                        }
                    }
                    self.broadcast("SubscribeGroups");
                    self.broadcast("SubscribeOutbounds");
                }
            }
            "CloseConnection" => {
                let id = CloseConnectionRequest::decode(b).map_err(invalid)?.id;
                if let Mode::Fail(c, s) = &self.close {
                    return Err((*c, s.clone()));
                }
                if !self.disconnect(&id) {
                    return Err((5, format!("connection not found: {id}")));
                }
            }
            "CloseAllConnections" => {
                while let Some(c) = self.connections.first() {
                    self.disconnect(&c.id.clone());
                }
            }
            _ => return Err((12, format!("unimplemented method: {m}"))),
        }
        Ok(vec![])
    }
}
type Socket = BufReader<TcpStream>;
pub struct Mock {
    pub state: Arc<Mutex<State>>,
    pub server: Server,
}
fn headers(r: &mut Response) {
    for (k, v) in [
        ("access-control-allow-origin", "*"),
        ("access-control-allow-headers", "*"),
        ("access-control-allow-methods", "POST, GET, OPTIONS"),
        (
            "access-control-expose-headers",
            "grpc-status, grpc-message, grpc-status-details-bin, content-type, content-encoding, grpc-encoding, grpc-accept-encoding",
        ),
        ("access-control-max-age", "600"),
        ("x-grpc-web", "1"),
    ] {
        r.headers.insert(k.into(), v.into());
    }
}
fn reply(
    s: &mut Socket,
    result: std::result::Result<Vec<u8>, (u16, String)>,
) -> Result<()> {
    let mut r = Response::new(200, CONTENT_TYPE, vec![]);
    headers(&mut r);
    match result {
        Ok(data) => r.body = [frame(0, &data), trailer(0, "")].concat(),
        Err((code, msg)) => {
            r.headers.insert("grpc-status".into(), code.to_string());
            r.headers.insert("grpc-message".into(), escape(&msg));
        }
    }
    r.write(s.get_mut())
}
fn recv(s: &mut Socket) -> Result<(u8, Vec<u8>)> {
    let mut writer = s.get_ref().try_clone()?;
    ws::receive(s, false, |op, b| ws::send(&mut writer, false, op, b))
}
fn upgrade(r: &Request, s: &mut Socket) -> Result<String> {
    let key = r.headers.get("sec-websocket-key").ok_or_else(|| bad("handshake"))?;
    let accept = ws::accept(key);
    let protocol = if r
        .headers
        .get("sec-websocket-protocol")
        .is_some_and(|p| p.split(',').any(|v| v.trim() == "grpc-websockets"))
    {
        "Sec-WebSocket-Protocol: grpc-websockets\r\n"
    } else {
        ""
    };
    write!(
        s.get_mut(),
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n{protocol}\r\n"
    )?;
    let (op, b) = recv(s)?;
    if !matches!(op, 1 | 2) {
        return Err(bad("missing metadata"));
    }
    Ok(
        std::str::from_utf8(&b)
            .map_err(|_| bad("headers"))?
            .lines()
            .filter_map(|v| v.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case("authorization"))
            .map_or("", |(_, v)| v.trim())
            .to_owned(),
    )
}
fn ws_request(s: &mut Socket) -> Result<Vec<u8>> {
    let mut data = vec![];
    loop {
        let (op, b) = recv(s)?;
        if op != 2 || b.is_empty() {
            return Err(bad("client request"));
        }
        if b == [1] && data.is_empty() {
            return Ok(vec![]);
        }
        data.extend(b);
        if data.len() > 8 << 20 {
            return Err(bad("request cap"));
        }
        for offset in [1, 0] {
            if offset == 1 && data[0] != 0 {
                continue;
            }
            let body = &data[offset..];
            let parsed = frames(body).or_else(|e| {
                if let Some(rest) = body.strip_suffix(&[1]) {
                    frames(rest)
                } else {
                    Err(e)
                }
            });
            if let Ok(v) = parsed && let Some((0, p)) = v.first() {
                return Ok(p.to_vec());
            }
        }
    }
}
fn readable(s: &mut Socket) -> Result<bool> {
    if !s.buffer().is_empty() {
        return Ok(true);
    }
    s.get_ref().set_read_timeout(Some(Duration::from_millis(10)))?;
    match s.get_ref().peek(&mut [0]) {
        Ok(0) => Err(ErrorKind::UnexpectedEof.into()),
        Ok(_) => Ok(true),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
            Ok(false)
        }
        Err(e) => Err(e),
    }
}
fn stream(s: &mut Socket, ws: bool, rx: mpsc::Receiver<Push>) -> Result<bool> {
    if !ws {
        let mut r = Response::new(200, CONTENT_TYPE, vec![]);
        headers(&mut r);
        write!(
            s.get_mut(),
            "HTTP/1.1 200 OK\r\nContent-Type: {CONTENT_TYPE}\r\nCache-Control: no-store\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n"
        )?;
        for (k, v) in r.headers {
            write!(s.get_mut(), "{k}: {v}\r\n")?
        }
        s.get_mut().write_all(b"\r\n")?;
    }
    loop {
        match rx.recv_timeout(Duration::from_millis(8)) {
            Ok(Push::Bytes(b)) => {
                if ws {
                    ws::send(s.get_mut(), false, 2, &b)?
                } else if !b.is_empty() {
                    write!(s.get_mut(), "{:x}\r\n", b.len())?;
                    s.get_mut().write_all(&b)?;
                    s.get_mut().write_all(b"\r\n")?
                }
            }
            Ok(Push::End) => {
                if ws {
                    ws::send(s.get_mut(), false, 8, &[])?
                } else {
                    s.get_mut().write_all(b"0\r\n\r\n")?
                }
                return Ok(false);
            }
            Ok(Push::Abort) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Ok(false);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if readable(s)? {
            if !ws {
                return Ok(true);
            }
            s.get_ref().set_read_timeout(Some(Duration::from_secs(2)))?;
            let (op, b) = recv(s)?;
            if op == 8 {
                ws::send(s.get_mut(), false, 8, &b)?;
                return Ok(true);
            }
            if op != 2 || b != [1] {
                return Err(bad("unexpected client data"));
            }
        }
    }
}
impl Mock {
    pub fn hold(&self, method: &str) -> Hold {
        let gate = self.state.lock().unwrap().gate.clone();
        {
            let mut state = gate.0.lock().unwrap();
            state.method = Some(method.to_string());
            state.released = false;
        }
        Hold { gate }
    }
    pub fn start(state: State, port: Option<u16>) -> Result<Self> {
        Self::mounted(state, port, "")
    }
    pub(crate) fn mounted(state: State, port: Option<u16>, mount: &'static str) -> Result<Self> {
        let state = Arc::new(Mutex::new(state));
        let shared = state.clone();
        let server = Server::start(
            port,
            move |r, s| {
                if r.method == "OPTIONS" {
                    let mut v = Response::new(204, CONTENT_TYPE, vec![]);
                    headers(&mut v);
                    return v.write(s.get_mut());
                }
                let Some(method) = r
                    .path
                    .split('?')
                    .next()
                    .unwrap()
                    .strip_prefix(&format!("{mount}{SERVICE}/")) else {
                    let mut v = Response::new(
                        404,
                        "application/json",
                        br#"{"message":"not found"}"#.to_vec(),
                    );
                    headers(&mut v);
                    return v.write(s.get_mut());
                };
                let websocket = r
                    .headers
                    .get("upgrade")
                    .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
                let auth = if websocket {
                    upgrade(&r, s)?
                } else {
                    r.headers.get("authorization").cloned().unwrap_or_default()
                };
                let mut st = shared.lock().unwrap();
                let authorized = st
                    .token
                    .as_ref()
                    .is_none_or(|token| auth == format!("Bearer {token}"));
                let id = st.begin(method, websocket, authorized);
                let delay = st.delay;
                drop(st);
                if !authorized {
                    shared.lock().unwrap().update(id, |r| r.status = Some(16));
                    if websocket {
                        ws::send(
                            s.get_mut(),
                            false,
                            2,
                            &trailer(16, "Unauthenticated"),
                        )?;
                        return ws::send(s.get_mut(), false, 8, &[]);
                    }
                    return reply(s, Err((16, "Unauthenticated".into())));
                }
                let payload = if websocket {
                    match ws_request(s) {
                        Ok(payload) => payload,
                        Err(e) => {
                            let mut state = shared.lock().unwrap();
                            state.update(id, |r| r.cancelled = true);
                            state.update(id, |r| r.status = Some(1));
                            return Err(e);
                        }
                    }
                } else if r.body.is_empty() {
                    vec![]
                } else {
                    match frames(&r.body).as_deref() {
                        Ok([(0, b)]) => b.to_vec(),
                        _ => {
                            shared.lock().unwrap().update(id, |r| r.status = Some(3));
                            return reply(s, Err((3, "invalid envelope".into())));
                        }
                    }
                };
                if method == "GetVersion" && !websocket {
                    let start = Instant::now();
                    while start.elapsed() < delay {
                        if !matches!(readable(s), Ok(false)) {
                            shared.lock().unwrap().update(id, |r| r.cancelled = true);
                            return Ok(());
                        }
                    }
                }
                let mut st = shared.lock().unwrap();
                st.update(id, |r| r.payload = payload.clone());
                if !STREAMS.contains(&method) {
                    if websocket {
                        st.update(id, |r| r.status = Some(12));
                        drop(st);
                        return ws::send(s.get_mut(), false, 8, &[]);
                    }
                    let gate = st.gate.clone();
                    let held = matches!(method, "SelectOutbound" | "URLTest") && {
                        let guard = gate.0.lock().unwrap();
                        !guard.released && guard.method.as_deref() == Some(method)
                    };
                    if held {
                        drop(st);
                        wait_for_gate(&gate, method);
                        let mut st = shared.lock().unwrap();
                        let result = st.unary(method, &payload);
                        st.update(id, |r| r.status = Some(
                            result.as_ref().err().map_or(0, |v| v.0),
                        ));
                        drop(st);
                        return reply(s, result);
                    }
                    let result = st.unary(method, &payload);
                    st.update(id, |r| r.status = Some(
                        result.as_ref().err().map_or(0, |v| v.0),
                    ));
                    drop(st);
                    return reply(s, result);
                }
                let (tx, rx) = mpsc::channel();
                if let Some(data) = st.snapshot(method) {
                    tx.send(Push::Bytes(frame(0, &data))).unwrap();
                    *st.initial.entry(method.into()).or_default() += 1;
                }
                st.update(id, |r| r.status = Some(0));
                *st.opens.entry(method.into()).or_default() += 1;
                st.subscribers.insert(id, (method.into(), tx));
                drop(st);
                let result = stream(s, websocket, rx);
                let mut st = shared.lock().unwrap();
                st.subscribers.remove(&id);
                st.update(id, |r| r.cancelled = result.unwrap_or(true));
                Ok(())
            },
        )?;
        Ok(Self { state, server })
    }
}

#[test]
fn clear_live_history() {
    let mut state = State::default();
    let old = state.begin("SubscribeLog", true, true);
    let (tx, rx) = mpsc::channel();
    state.subscribers.insert(old, ("SubscribeLog".into(), tx));
    state.requests.clear();
    assert_eq!(state.active("SubscribeLog"), 1);
    assert_eq!(state.push("SubscribeLog", Push::Bytes(vec![7])), 1);
    assert!(matches!(rx.try_recv(), Ok(Push::Bytes(v)) if v == [7]));
    let fresh = state.begin("SubscribeStatus", false, true);
    let (tx, other) = mpsc::channel();
    state.subscribers.insert(fresh, ("SubscribeStatus".into(), tx));
    state.update(old, |r| r.cancelled = true);
    state.update(fresh, |r| r.status = Some(0));
    assert!(!state.requests[0].cancelled);
    assert_eq!(state.requests[0].status, Some(0));
    state.requests.clear();
    assert_eq!(state.drop_subscriptions(None), 2);
    assert!(matches!(other.try_recv(), Ok(Push::End)));
    assert!(matches!(rx.try_recv(), Ok(Push::End)));
    state.update(fresh, |r| r.status = Some(1));
    assert!(state.requests.is_empty());
}

// Exercise the codec and state transitions without a socket. The ignored
// tests::protocol compares the same rows on the actual HTTP and WS streams.
#[test]
fn golden_frames() {
    use super::tests::{check_rows, hex};
    let mut rows = Vec::new();
    let mut state = State::default();
    state.connections.clear();
    for name in [
        "GetVersion",
        "GetDefaultLogLevel",
        "GetClashModeStatus",
        "GetDeprecatedWarnings",
        "ClearLogs",
        "SetClashMode",
        "SetGroupExpand",
        "Unknown",
        "CloseConnection",
        "CloseAllConnections",
        "URLTest",
        "SelectOutbound",
    ] {
        let data = match name {
            "SelectOutbound" => {
                SelectOutbound {
                    group: "Proxy".into(),
                    outbound: "Node-B".into(),
                }
                    .encode_to_vec()
            }
            "CloseConnection" => {
                CloseConnectionRequest {
                    id: "missing".into(),
                }
                    .encode_to_vec()
            }
            _ => vec![],
        };
        let request = frame(0, &data);
        rows.push(format!("HTTP {name} > {}", hex(& request)));
        match state.unary(name, &data) {
            Ok(payload) => {
                rows.push(format!("HTTP {name} < {}", hex(&frame(0, &payload))));
                rows.push(format!("HTTP {name} < {}", hex(&trailer(0, ""))));
            }
            Err((code, msg)) => rows.push(format!("HTTP {name} < status={code} {}", escape(&msg))),
        }
    }
    for name in ["SubscribeGroups", "SubscribeStatus", "SubscribeConnections", "SubscribeOutbounds"] {
        let bytes = hex(&frame(0, &state.snapshot(name).unwrap()));
        let headers = hex(b"content-type: application/grpc-web+proto\r\nx-grpc-web: 1\r\n");
        rows.extend([
            format!("HTTP {name} > 0000000000"), format!("HTTP {name} < {bytes}"),
            format!("WS {name} > 02 {headers}"), format!("WS {name} > 02 000000000000"),
            format!("WS {name} > 02 01"), format!("WS {name} < 02 {bytes}"),
            format!("WS {name} > 08"), format!("WS {name} < 08"),
        ]);
    }
    state.connections = vec![ConnectionRow {
        id: "sim-1".into(), domain: "sim-alpha.test".into(), downlink: 120000,
        rule: "rule-sim".into(), ..Default::default()
    }];
    let receivers = ["SubscribeConnections", "SubscribeLog"].map(|name| {
        [true, false].map(|ws| {
            let id = state.begin(name, ws, true);
            let (tx, rx) = mpsc::channel();
            state.subscribers.insert(id, (name.into(), tx));
            rx
        })
    });
    state.broadcast("SubscribeConnections");
    {
        let row = ConnectionRow {
            id: "sim-2".into(), domain: "sim-beta.test".into(),
            downlink: 5400000, uplink: 24000, rule: "direct".into(),
            ..Default::default()
        };
        state.events(ConnectionEvents {
            events: vec![ConnectionEvent {
                id: row.id.clone(), connection: Some(row), ..Default::default()
            }], reset: false,
        }, true);
        let messages = [(3, "info line alpha"), (4, "warn line beta"), (3, "info line gamma")]
            .into_iter().map(|(level, text)| LogMessage {
                level, message: format!("sim diag {text}"),
            }).collect();
        assert_eq!(state.publish("SubscribeLog", &Log { messages, reset: false }), 2);
    }
    for (label, i) in [("initial", 0), ("new", 0), ("logs", 1)] {
        for (rx, transport, op) in [(&receivers[i][1], "HTTP", ""), (&receivers[i][0], "WS", "02 ")] {
            let Push::Bytes(bytes) = rx.try_recv().unwrap() else { panic!("expected bytes") };
            rows.push(format!("{transport} {label} {op}{}", hex(&bytes)));
        }
    }
    rows.extend(["WS connections close 08".into(), "WS logs close 08".into()]);
    check_rows(rows);
}
