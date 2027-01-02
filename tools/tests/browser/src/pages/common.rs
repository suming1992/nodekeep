//! Shared fixtures for the daily browser pages (connections and proxies).

use crate::{bad, json, mock, wait_for, wire, Browser, Page, Response, Result, Server, Site, Value};
use prost::Message;
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    thread,
    time::Duration,
};

pub(crate) const SYNTHETIC_SECRET: &str = "synthetic-test";

pub(crate) struct StatusPusher {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl StatusPusher {
    pub(crate) fn start(state: Arc<Mutex<mock::State>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = thread::spawn(move || loop {
            for _ in 0..20 {
                if flag.load(Ordering::SeqCst) {
                    return;
                }
                thread::sleep(Duration::from_millis(100));
            }
            let Ok(mut state) = state.lock() else { return };
            state.broadcast("SubscribeStatus");
        });
        Self { stop, thread: Some(handle) }
    }
}

impl Drop for StatusPusher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ExpectedCall {
    Select { group: &'static str, outbound: &'static str, status: u16 },
    UrlTest { outbound: &'static str, status: u16 },
    Close { id: &'static str, status: u16 },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CallKey {
    Select(String, String, u16),
    UrlTest(String, u16),
    Close(String, u16),
    Other(String),
}

impl ExpectedCall {
    fn key(&self) -> CallKey {
        match self {
            Self::Select { group, outbound, status } => {
                CallKey::Select((*group).into(), (*outbound).into(), *status)
            }
            Self::UrlTest { outbound, status } => CallKey::UrlTest((*outbound).into(), *status),
            Self::Close { id, status } => CallKey::Close((*id).into(), *status),
        }
    }
}

pub(crate) enum ExpectedDisconnects {
    None,
    Single(String, u16),
    Two(Vec<&'static str>),
    All,
    Calls { calls: Vec<ExpectedCall>, browser: bool },
}

impl Default for ExpectedDisconnects {
    fn default() -> Self { Self::None }
}

#[derive(Default)]
pub(crate) struct Expected {
    pub(crate) methods: &'static [&'static str],
    pub(crate) documents: usize,
    pub(crate) disconnects: ExpectedDisconnects,
}

pub(crate) fn check(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(bad(&message.into())) }
}

pub(crate) const STREAM_METHODS: [&str; 5] = [
    "SubscribeGroups", "SubscribeOutbounds", "SubscribeStatus", "SubscribeConnections", "SubscribeLog",
];

pub(crate) fn transient_node_error(e: &io::Error) -> bool {
    let message = e.to_string();
    message.contains("Could not find node")
        || message.contains("No node with given id")
        || message.contains("Invalid node")
        || message.contains("does not belong")
}

pub(crate) fn wait_cond(mut probe: impl FnMut() -> Result<(bool, String)>, what: &str) -> Result<()> {
    let mut last = String::from("<no observation>");
    let result = wait_for(Duration::from_secs(10), Duration::from_millis(50), || {
        let (ok, seen) = probe()?;
        last = seen;
        Ok(ok)
    });
    match result {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut && e.to_string().starts_with("wait elapsed ") => {
            Err(bad(&format!("timed out waiting for {what}; last seen: {last}; {e}")))
        }
        Err(e) => Err(e),
    }
}

pub(crate) fn text_of(b: &mut Browser, p: &Page, selector: &str) -> Result<String> {
    b.text(p, selector)?
        .map(|s| s.trim().to_string())
        .ok_or_else(|| bad(&format!("missing text element {selector}")))
}

pub(crate) fn wait_text(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.text(p, selector) {
            Ok(actual) => {
                let shown = actual.as_deref().map(str::trim);
                Ok((shown == Some(expected), format!("{selector} text={shown:?}")))
            }
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while reading text: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} text {expected:?}"),
    )
}

pub(crate) fn wait_text_contains(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.text(p, selector) {
            Ok(actual) => {
                let shown = actual.as_deref().map(str::trim);
                Ok((shown.is_some_and(|s| s.contains(expected)), format!("{selector} text={shown:?}")))
            }
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while reading text: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} text containing {expected:?}"),
    )
}

pub(crate) fn wait_absent(b: &mut Browser, p: &Page, selector: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((true, format!("{selector} absent"))),
            Ok(_) => match b.text(p, selector) {
                Ok(Some(actual)) => {
                    Ok((false, format!("{selector} present, text={:?}", actual.trim())))
                }
                Ok(None) => Ok((false, format!("{selector} disappeared while reading text; rechecking"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading text: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} absent"),
    )
}

pub(crate) fn wait_attr(b: &mut Browser, p: &Page, selector: &str, key: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} absent"))),
            Ok(_) => match b.attr(p, selector, key) {
                Ok(actual) => {
                    Ok((actual.as_deref() == Some(expected), format!("{selector}[{key}]={actual:?}")))
                }
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading attribute: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} attribute {key}={expected:?}"),
    )
}

pub(crate) fn wait_present(b: &mut Browser, p: &Page, selector: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} present=false"))),
            Ok(_) => match b.text(p, selector) {
                Ok(Some(text)) => {
                    Ok((true, format!("{selector} present=true text={:?}", text.trim())))
                }
                Ok(None) => Ok((false, format!("{selector} disappeared while reading text; rechecking"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading text: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} present"),
    )
}

pub(crate) fn check_text(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    let actual = text_of(b, p, selector)?;
    check(actual == expected, format!("{selector} expected text {expected:?}, got {actual:?}"))
}

pub(crate) fn check_attr(b: &mut Browser, p: &Page, selector: &str, key: &str, expected: &str) -> Result<()> {
    let actual = b.attr(p, selector, key)?;
    check(actual.as_deref() == Some(expected), format!("{selector} expected {key}={expected:?}, got {actual:?}"))
}

pub(crate) fn wait_selector(b: &mut Browser, p: &Page, selector: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} absent"))),
            Ok(_) => Ok((true, format!("{selector} present"))),
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} present"),
    )
}

pub(crate) fn wait_first_attr(b: &mut Browser, p: &Page, selector: &str, key: &str, expected: &str) -> Result<()> {
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, format!("{selector} absent"))),
            Ok(_) => match b.attr(p, selector, key) {
                Ok(actual) => Ok((actual.as_deref() == Some(expected), format!("{selector}[{key}]={actual:?}"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("{selector} node changed while reading {key}: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("{selector} node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("{selector} {key}={expected:?}"),
    )
}

pub(crate) fn verify_restricted_n(b: &mut Browser, p: &Page, documents: usize) -> Result<()> {
    wait_cond(
        || {
            let count = b.events(p).iter().filter(|e| {
                e["method"] == "Runtime.consoleAPICalled"
                    && e["params"]["args"][0]["value"] == "nk-http"
            }).count();
            Ok((count >= documents, format!("nk-http document reports={count}, need {documents}")))
        },
        &format!("{documents} restricted document report(s)"),
    )?;
    b.verify_restricted(p, documents)
        .map_err(|e| bad(&format!("restricted document verification failed: {e}")))
}

pub(crate) fn no_external_requests(events: &[Value]) -> Result<()> {
    let allowed = |url: &str| {
        if let Some(rest) = url.strip_prefix("http://127.0.0.1:")
            .or_else(|| url.strip_prefix("ws://127.0.0.1:"))
        {
            let port = rest.split(['/', '?', '#']).next().unwrap_or_default();
            port.len() == 5 && port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|p| (48100..=48199).contains(&p))
        } else {
            url.starts_with("data:") || url.starts_with("blob:") || url.starts_with("about:")
        }
    };
    for event in events {
        for key in ["request", "url"] {
            let url = if key == "request" {
                event["params"]["request"]["url"].as_str()
            } else {
                event["params"]["url"].as_str()
            };
            if let Some(url) = url {
                if !allowed(url) {
                    return Err(bad(&format!(
                        "non-loopback request {:?} from event {}",
                        url, event["method"]
                    )));
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn connection(
    id: &str,
    domain: &str,
    rule: &str,
    source: &str,
    destination: &str,
    upload: i64,
    download: i64,
    chain: &[&str],
) -> wire::ConnectionRow {
    wire::ConnectionRow {
        id: id.into(),
        inbound: "mixed-in".into(),
        inbound_type: "mixed".into(),
        ip_version: 4,
        network: "tcp".into(),
        source: source.into(),
        destination: destination.into(),
        domain: domain.into(),
        protocol: "tls".into(),
        from_outbound: chain.first().copied().unwrap_or("Proxy").into(),
        created_at: 1760000000,
        uplink_total: upload,
        downlink_total: download,
        rule: rule.into(),
        outbound: chain.last().copied().unwrap_or("Node-A").into(),
        outbound_type: "shadowsocks".into(),
        chain_list: chain.iter().map(|s| (*s).to_string()).collect(),
        process_info: Some(wire::ProcessInfo {
            process_id: 1234,
            process_path: "/usr/bin/curl".into(),
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub(crate) fn stored_map(b: &mut Browser, p: &Page, origin: &str) -> Result<BTreeMap<String, String>> {
    let outer = b.storage(p, origin)?;
    let raw = outer
        .get("nodekeep-rust-b/settings-v2")
        .ok_or_else(|| bad("missing settings-v2 storage"))?;
    serde_json::from_str(raw).map_err(|e| bad(&format!("invalid settings-v2: {e}")))
}

pub(crate) fn stored_json(b: &mut Browser, p: &Page, origin: &str, key: &str) -> Result<Value> {
    let map = stored_map(b, p, origin)?;
    let raw = map.get(key).ok_or_else(|| bad(&format!("missing stored key {key}")))?;
    serde_json::from_str(raw).map_err(|e| bad(&format!("invalid JSON at {key}: {e}")))
}

pub(crate) fn wait_stored_raw(b: &mut Browser, p: &Page, origin: &str, key: &str, expected: &str) -> Result<()> {
    wait_cond(
        || {
            let map = stored_map(b, p, origin)?;
            let actual = map.get(key).cloned();
            Ok((actual.as_deref() == Some(expected), format!("{key}={actual:?}")))
        },
        &format!("stored {key} == {expected:?}"),
    )
}

pub(crate) fn wait_stored_json(b: &mut Browser, p: &Page, origin: &str, key: &str, expected: &Value) -> Result<()> {
    wait_cond(
        || {
            let map = stored_map(b, p, origin)?;
            let raw = map.get(key);
            let actual = raw.and_then(|s| serde_json::from_str::<Value>(s).ok());
            Ok((actual.as_ref() == Some(expected), format!("{key}={raw:?}")))
        },
        &format!("stored {key} == {expected}"),
    )
}

pub(crate) fn state_poisoned() -> io::Error {
    bad("mock state poisoned")
}

pub(crate) fn push_connection(mock: &mock::Mock, row: wire::ConnectionRow) -> Result<()> {
    let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
    state.events(
        wire::ConnectionEvents {
            events: vec![wire::ConnectionEvent {
                kind: 0,
                id: row.id.clone(),
                connection: Some(row),
                ..Default::default()
            }],
            reset: false,
        },
        true,
    );
    Ok(())
}

pub(crate) fn update_connection(mock: &mock::Mock, id: &str, up: i64, down: i64) -> Result<()> {
    let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
    state.events(
        wire::ConnectionEvents {
            events: vec![wire::ConnectionEvent {
                kind: 1,
                id: id.into(),
                uplink_delta: up,
                downlink_delta: down,
                ..Default::default()
            }],
            reset: false,
        },
        true,
    );
    Ok(())
}

pub(crate) fn wait_disconnects(mock: &mock::Mock, total: usize, forbid_all: bool, what: &str) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let disconnect: Vec<_> = state.requests.iter()
                .filter(|r| matches!(r.method.as_str(), "CloseConnection" | "CloseAllConnections"))
                .collect();
            let done = disconnect.iter().filter(|r| r.status.is_some()).count();
            let all = disconnect.iter().any(|r| {
                r.method == "CloseAllConnections" && r.status.is_some()
            });
            let seen: Vec<String> = disconnect.iter()
                .map(|r| format!("{}(status={:?},authorized={})", r.method, r.status, r.authorized))
                .collect();
            Ok((done >= total || (forbid_all && all), format!("disconnect requests={seen:?}")))
        },
        what,
    )
}

pub(crate) fn disconnect_records(mock: &mock::Mock) -> Result<Vec<(String, String, bool, Option<u16>)>> {
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    let mut records = Vec::new();
    for r in &state.requests {
        if r.method == "CloseConnection" {
            let req = wire::CloseConnectionRequest::decode(r.payload.as_slice())
                .map_err(|e| bad(&format!("cannot decode CloseConnection payload: {e}")))?;
            records.push((r.method.clone(), req.id, r.authorized, r.status));
        } else if r.method == "CloseAllConnections" {
            records.push((r.method.clone(), String::new(), r.authorized, r.status));
        }
    }
    Ok(records)
}

pub(crate) fn check_single_close(records: &[(String, String, bool, Option<u16>)], id: &str, status: u16) -> Result<()> {
    check(records.len() == 1, format!("expected exactly 1 disconnect request, got {records:?}"))?;
    let (method, actual, authorized, code) = &records[0];
    check(
        method == "CloseConnection" && actual == id && *authorized && *code == Some(status),
        format!("expected CloseConnection({id}) authorized status {status}, got {records:?}"),
    )
}

pub(crate) fn check_two_closes(records: &[(String, String, bool, Option<u16>)], ids: &[&str]) -> Result<()> {
    check(records.len() == ids.len(), format!("expected {} disconnect requests, got {records:?}", ids.len()))?;
    let mut actual = Vec::new();
    for (method, id, authorized, code) in records {
        check(
            method == "CloseConnection" && *authorized && *code == Some(0),
            format!("expected authorized CloseConnection status 0, got {records:?}"),
        )?;
        actual.push(id.as_str());
    }
    actual.sort_unstable();
    let mut want = ids.to_vec();
    want.sort_unstable();
    check(actual == want, format!("expected CloseConnection ids {want:?}, got {actual:?}"))
}

pub(crate) fn wait_streams(mock: &mock::Mock) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let active: Vec<(&str, usize)> = STREAM_METHODS.iter()
                .map(|m| (*m, state.active(m)))
                .collect();
            Ok((active.iter().all(|(_, n)| *n >= 1), format!("active subscriptions={active:?}")))
        },
        "five mock subscriptions",
    )
}

pub(crate) fn wait_new_streams(mock: &mock::Mock) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let active: Vec<(&str, usize)> = STREAM_METHODS.iter()
                .map(|m| (*m, state.active(m)))
                .collect();
            let missing: Vec<&str> = STREAM_METHODS.iter().copied()
                .filter(|m| state.active(m) < 1 || !state.requests.iter()
                    .any(|r| r.method == *m && r.status.is_some()))
                .collect();
            Ok((missing.is_empty(), format!("active={active:?}, new subscription records missing={missing:?}")))
        },
        "five new subscriptions from reloaded document",
    )
}

pub(crate) fn clear_requests(mock: &mock::Mock) -> Result<()> {
    mock.state.lock().map_err(|_| state_poisoned())?.requests.clear();
    Ok(())
}

pub(crate) fn await_reload(b: &mut Browser, p: &Page, mock: &mock::Mock, documents: usize) -> Result<()> {
    // Confirm the new document first, then online and subscriptions, then clear history.
    verify_restricted_n(b, p, documents)?;
    b.wait(p, "#app[data-running]:not([hidden])")?;
    b.wait(p, "#connection-status[data-phase=online]")?;
    wait_new_streams(mock)?;
    wait_attr(b, p, "html", "data-offline", "unavailable")?;
    clear_requests(mock)
}

pub(crate) fn check_close_all(records: &[(String, String, bool, Option<u16>)]) -> Result<()> {
    check(records.len() == 1, format!("expected exactly 1 CloseAllConnections request, got {records:?}"))?;
    let (method, id, authorized, status) = &records[0];
    check(
        method == "CloseAllConnections" && id.is_empty() && *authorized && *status == Some(0),
        format!("expected authorized CloseAllConnections status 0, got {records:?}"),
    )
}

pub(crate) fn recheck_single_close(mock: &mock::Mock, id: &str, status: u16) -> Result<()> {
    let records = disconnect_records(mock)?;
    check_single_close(&records, id, status)
        .map_err(|e| bad(&format!("end-of-scenario disconnect recheck: {e}")))
}

pub(crate) fn recheck_two_closes(mock: &mock::Mock, ids: &[&str]) -> Result<()> {
    let records = disconnect_records(mock)?;
    check_two_closes(&records, ids)
        .map_err(|e| bad(&format!("end-of-scenario disconnect recheck: {e}")))
}

pub(crate) fn recheck_close_all(mock: &mock::Mock) -> Result<()> {
    let records = disconnect_records(mock)?;
    check_close_all(&records)
        .map_err(|e| bad(&format!("end-of-scenario disconnect recheck: {e}")))
}

fn observe_calls(mock: &mock::Mock) -> Result<Vec<CallKey>> {
    let records: Vec<(String, bool, bool, Vec<u8>, Option<u16>)> = {
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        state.requests.iter().map(|r| {
            (r.method.clone(), r.websocket, r.authorized, r.payload.clone(), r.status)
        }).collect()
    };
    let mut out = Vec::new();
    for (method, websocket, authorized, payload, status) in records {
        if !authorized {
            return Err(bad(&format!("mock request {method} was not authorized")));
        }
        let Some(status) = status else {
            return Err(bad(&format!("mock request {method} has no final status (still in flight?)")));
        };
        if websocket {
            return Err(bad(&format!("unexpected websocket request {method}")));
        }
        match method.as_str() {
            "SelectOutbound" => {
                let req = wire::SelectOutbound::decode(payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode SelectOutbound payload: {e}")))?;
                out.push(CallKey::Select(req.group, req.outbound, status));
            }
            "URLTest" => {
                let req = wire::UrlTest::decode(payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode URLTest payload: {e}")))?;
                out.push(CallKey::UrlTest(req.outbound, status));
            }
            "CloseConnection" => {
                let req = wire::CloseConnectionRequest::decode(payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode CloseConnection payload: {e}")))?;
                out.push(CallKey::Close(req.id, status));
            }
            other => out.push(CallKey::Other(format!("{other}(status={status})"))),
        }
    }
    Ok(out)
}

pub(crate) fn check_calls(mock: &mock::Mock, expected: &[ExpectedCall]) -> Result<Vec<String>> {
    let mut want: Vec<CallKey> = expected.iter().map(ExpectedCall::key).collect();
    want.sort();
    let mut got = observe_calls(mock)?;
    got.sort();
    check(
        got == want,
        format!("complete request list mismatch: expected {want:?}, observed {got:?}"),
    )?;
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    Ok(state.requests.iter().map(|r| r.method.clone()).collect())
}

fn service_methods(events: &[Value]) -> Vec<String> {
    events.iter().filter(|e| e["method"] == "Network.requestWillBeSent").filter_map(|e| {
        let request = &e["params"]["request"];
        if request["method"].as_str() != Some("POST") {
            return None;
        }
        let url = request["url"].as_str()?;
        let (_, tail) = url.split_once("/daemon.StartedService/")?;
        let method = tail.split(['?', '#']).next()?;
        (!method.is_empty()).then(|| method.to_string())
    }).collect()
}

fn is_write_method(method: &str) -> bool {
    matches!(method, "SelectOutbound" | "URLTest" | "CloseConnection" | "CloseAllConnections")
}

fn write_methods(methods: &[String]) -> Vec<String> {
    methods.iter().filter(|m| is_write_method(m)).cloned().collect()
}

fn sorted(mut methods: Vec<String>) -> Vec<String> {
    methods.sort();
    methods
}

pub(crate) fn wait_browser_methods(b: &Browser, p: &Page, mark: usize, expected: &[String]) -> Result<()> {
    let want = sorted(expected.to_vec());
    let mut last = Vec::new();
    let matched = wait_for(Duration::from_secs(2), Duration::from_millis(20), || {
        let events = b.events(p);
        let slice = events.get(mark..).unwrap_or(&[]);
        last = sorted(service_methods(slice));
        Ok(last == want)
    }).is_ok();
    if matched {
        Ok(())
    } else {
        Err(bad(&format!(
            "browser request events differ from mock request list: browser={last:?}, mock={want:?}"
        )))
    }
}

pub(crate) fn check_writes_both_sides(b: &Browser, p: &Page, mock: &mock::Mock, what: &str) -> Result<()> {
    let mock_methods = {
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        state.requests.iter().map(|r| r.method.clone()).collect::<Vec<_>>()
    };
    let mock_writes = sorted(write_methods(&mock_methods));
    let mut seen = sorted(write_methods(&service_methods(&b.events(p))));
    let matched = wait_for(Duration::from_secs(2), Duration::from_millis(20), || {
        seen = sorted(write_methods(&service_methods(&b.events(p))));
        Ok(seen == mock_writes)
    }).is_ok();
    check(
        matched,
        format!("{what}: browser write requests {seen:?} differ from mock requests {mock_writes:?}"),
    )?;
    let browser_disconnects: Vec<&String> = seen.iter()
        .filter(|m| matches!(m.as_str(), "CloseConnection" | "CloseAllConnections"))
        .collect();
    let mock_disconnects: Vec<&String> = mock_writes.iter()
        .filter(|m| matches!(m.as_str(), "CloseConnection" | "CloseAllConnections"))
        .collect();
    check(
        browser_disconnects.is_empty() && mock_disconnects.is_empty(),
        format!("{what}: unexpected disconnect requests: browser={browser_disconnects:?}, mock={mock_disconnects:?}"),
    )?;
    Ok(())
}

pub(crate) fn wait_notice(
    b: &mut Browser,
    p: &Page,
    key: &str,
    parts: &[&str],
    class: &str,
) -> Result<()> {
    let selector = format!("#ui-messages [data-key='{key}']");
    wait_cond(
        || match b.text(p, &selector) {
            Ok(Some(actual)) => match b.attr(p, &selector, "class") {
                Ok(Some(shown)) => {
                    let ok = shown == class && parts.iter().all(|part| actual.contains(part));
                    Ok((ok, format!("notice {key} class={shown:?} text={actual:?}")))
                }
                Ok(None) => Ok((false, format!("notice {key} class missing, text={actual:?}"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("notice {key} node changed while reading class: {e}")))
                }
                Err(e) => Err(e),
            },
            Ok(None) => Ok((false, format!("notice {key} absent"))),
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("notice {key} node changed while reading text: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("notice {key} class {class} containing {parts:?}"),
    )
}

pub(crate) fn wait_notices_clear(b: &mut Browser, p: &Page) -> Result<()> {
    wait_absent(b, p, "#ui-messages > div")
}

pub(crate) fn wait_no_blockers(
    b: &mut Browser,
    p: &Page,
    allowed_dialog: Option<&str>,
    allow_menu: bool,
) -> Result<()> {
    wait_notices_clear(b, p)?;
    if allow_menu {
        wait_present(b, p, "#ui-menu")?;
    } else {
        wait_absent(b, p, "#ui-menu")?;
    }
    match allowed_dialog {
        Some(selector) => {
            wait_present(b, p, &format!("{selector}[open]"))?;
            wait_absent(b, p, &format!("dialog[open]:not({selector})"))?;
        }
        None => wait_absent(b, p, "dialog[open]")?,
    }
    Ok(())
}

pub(crate) fn click_clear(
    b: &mut Browser,
    p: &Page,
    selector: &str,
    allowed_dialog: Option<&str>,
    allow_menu: bool,
) -> Result<()> {
    wait_no_blockers(b, p, allowed_dialog, allow_menu)?;
    b.wait(p, selector)?;
    b.click_selector(p, selector)
}

fn run_case_with(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    viewport: Option<(u32, u32, bool)>,
    route: &str,
    reduced_motion: bool,
    extra_settings: &[(&str, &str)],
    scenario: impl FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>,
) -> Result<()> {
    let dropped_start = b.dropped_events();
    let mock = mock::Mock::mounted(state, None, "/edge")?;
    let pusher = StatusPusher::start(mock.state.clone());
    let files = site.clone();
    let host = Server::serve(None, move |request| {
        if request.path == "/seed" {
            Response::new(200, "text/html", "<title>Seed</title>")
        } else {
            files.file(&request.path, false)
        }
    })?;
    let origin = host.url();
    let p = b.restricted_page()?;
    if reduced_motion {
        b.stable_display(&p)?;
    }
    if let Some((w, h, mobile)) = viewport {
        b.viewport(&p, w, h, mobile, 1)?;
    }
    let result = (|| -> Result<Expected> {
        b.goto(&p, &format!("{origin}/seed"))?;
        b.wait(&p, "title")?;
        let prefs = json!({
            "language": "English",
            "theme": "Light",
            "backends": [{
                "id": "synthetic-backend",
                "endpoint": format!("http://127.0.0.1:{}/edge", mock.server.port),
                "label": "Synthetic",
                "password": SYNTHETIC_SECRET,
            }],
            "active_id": "synthetic-backend",
            "imported": true,
            "backends_imported": true,
        });
        let mut stored = BTreeMap::new();
        stored.insert("nodekeep-rust-b/preferences-v1", prefs.to_string());
        stored.insert("nodekeep-rust-b/proxies-v1/auto-ip-check".into(), "false".into());
        stored.insert("nodekeep-rust-b/proxies-v1/auto-connection-check".into(), "false".into());
        for (key, value) in extra_settings {
            stored.insert((*key).into(), (*value).into());
        }
        let raw = serde_json::to_string(&stored)?;
        b.store(&p, &origin, "nodekeep-rust-b/settings-v2", &raw)?;
        b.goto(&p, &format!("{origin}/{route}"))?;
        b.wait(&p, "#app[data-running]:not([hidden])")?;
        b.wait(&p, "#connection-status[data-phase=online]")?;
        wait_streams(&mock)?;
        verify_restricted_n(b, &p, 2)?;
        wait_attr(b, &p, "html", "data-offline", "unavailable")?;
        let release = b.attr(&p, "html", "data-release")?.unwrap_or_default();
        check(
            release == site.release()?,
            format!("displayed release {release:?} does not match package {:?}", site.release()?),
        )?;
        clear_requests(&mock)?;
        let event_mark = b.events(&p).len();
        let expected = scenario(b, &p, &mock, &origin)?;
        wait_attr(b, &p, "#connection-status", "data-phase", "online")?;
        let recovery = b.node(&p, "#recovery[data-failure]:not([hidden])")?;
        check(recovery == 0, format!("recovery screen is visible: node={recovery}"))?;
        verify_restricted_n(b, &p, expected.documents)?;
        let events = b.events(&p);
        check(events.len() < 4096, format!("page event buffer too full: {}", events.len()))?;
        no_external_requests(&events)?;
        {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let extra: Vec<&str> = state.requests.iter()
                .filter(|r| !expected.methods.contains(&r.method.as_str()))
                .map(|r| r.method.as_str())
                .collect();
            check(
                extra.is_empty(),
                format!("unexpected backend requests (probe or reconnect): {extra:?}"),
            )?;
        }
        match &expected.disconnects {
            ExpectedDisconnects::None => {}
            ExpectedDisconnects::Single(id, status) => recheck_single_close(&mock, id, *status)?,
            ExpectedDisconnects::Two(ids) => recheck_two_closes(&mock, ids)?,
            ExpectedDisconnects::All => recheck_close_all(&mock)?,
            ExpectedDisconnects::Calls { calls, browser } => {
                let mock_methods = check_calls(&mock, calls)?;
                if *browser {
                    wait_browser_methods(&*b, &p, event_mark, &mock_methods)?;
                }
            }
        }
        let dropped = b.dropped_events().saturating_sub(dropped_start);
        check(dropped == 0, format!("dropped CDP events in this scenario: {dropped}"))?;
        println!(
            "case-ready origin={origin} release={} events={}",
            site.release()?, events.len()
        );
        Ok(expected)
    })();
    let close_result = b.close_page(p);
    drop(pusher);
    drop(host);
    drop(mock);
    result?;
    close_result?;
    Ok(())
}

pub(crate) fn run_case(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    viewport: Option<(u32, u32, bool)>,
    scenario: impl FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>,
) -> Result<()> {
    run_case_with(b, site, state, viewport, "#/connections", false, &[], scenario)
}

pub(crate) fn run_proxy_case(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    viewport: Option<(u32, u32, bool)>,
    extra_settings: &[(&str, &str)],
    scenario: impl FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>,
) -> Result<()> {
    run_case_with(b, site, state, viewport, "#/proxies", true, extra_settings, scenario)
}

// Settings-page additions. Existing helpers above are left untouched.
use crate::cdp::settings_test_fs;
use std::path::PathBuf;

pub(crate) const SETTINGS_METHODS: &[&str] = &[
    "GetVersion", "SubscribeGroups", "SubscribeOutbounds", "SubscribeStatus",
    "SubscribeConnections", "SubscribeLog",
];

#[derive(Clone, Copy)]
pub(crate) struct SettingsSecond {
    pub(crate) token: &'static str,
    pub(crate) password: &'static str,
    pub(crate) label: &'static str,
    pub(crate) seed: bool,
    pub(crate) active: bool,
}

pub(crate) enum SettingsEnd {
    Online,
    Setup,
}

pub(crate) struct SettingsSetup {
    pub(crate) route: &'static str,
    pub(crate) extra_settings: &'static [(&'static str, &'static str)],
    pub(crate) second: Option<SettingsSecond>,
    pub(crate) end: SettingsEnd,
    pub(crate) allowed_9090: (usize, usize),
    pub(crate) uses_download: bool,
}

pub(crate) fn run_settings_case(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    setup: SettingsSetup,
    scenario: impl FnOnce(
        &mut Browser, &Page, &mock::Mock, Option<&mock::Mock>, &str, usize,
    ) -> Result<Expected>,
) -> Result<()> {
    let dropped_start = b.dropped_events();
    let primary = mock::Mock::mounted(state, None, "/edge")?;
    let second = match setup.second {
        Some(spec) => {
            let mut st = mock::State::default();
            st.token = Some(spec.token.into());
            Some((mock::Mock::start(st, None)?, spec))
        }
        None => None,
    };
    let primary_pusher = StatusPusher::start(primary.state.clone());
    let second_pusher = second.as_ref().map(|(m, _)| StatusPusher::start(m.state.clone()));
    let files = site.clone();
    let host = Server::serve(None, move |request| {
        if request.path == "/seed" {
            Response::new(200, "text/html", "<title>Seed</title>")
        } else {
            files.file(&request.path, false)
        }
    })?;
    let origin = host.url();
    let p = b.restricted_page()?;
    b.stable_display(&p)?;
    let result = (|| -> Result<Expected> {
        b.goto(&p, &format!("{origin}/seed"))?;
        b.wait(&p, "title")?;
        let mut backends = vec![json!({
            "id": "synthetic-backend",
            "endpoint": format!("http://127.0.0.1:{}/edge", primary.server.port),
            "label": "Synthetic",
            "password": SYNTHETIC_SECRET,
        })];
        let mut active = "synthetic-backend".to_string();
        if let Some((m, spec)) = second.as_ref() {
            if spec.seed {
                backends.push(json!({
                    "id": "second-backend",
                    "endpoint": format!("http://127.0.0.1:{}", m.server.port),
                    "label": spec.label,
                    "password": spec.password,
                }));
                if spec.active {
                    active = "second-backend".into();
                }
            }
        }
        let prefs = json!({
            "language": "English",
            "theme": "Light",
            "backends": backends,
            "active_id": active,
            "imported": true,
            "backends_imported": true,
        });
        let mut stored = BTreeMap::new();
        stored.insert("nodekeep-rust-b/preferences-v1", prefs.to_string());
        stored.insert("nodekeep-rust-b/proxies-v1/auto-ip-check".into(), "false".into());
        stored.insert("nodekeep-rust-b/proxies-v1/auto-connection-check".into(), "false".into());
        for (key, value) in setup.extra_settings {
            stored.insert((*key).into(), (*value).into());
        }
        let raw = serde_json::to_string(&stored)?;
        b.store(&p, &origin, "nodekeep-rust-b/settings-v2", &raw)?;
        b.goto(&p, &format!("{origin}/{}", setup.route))?;
        b.wait(&p, "#app[data-running]:not([hidden])")?;
        b.wait(&p, "#connection-status[data-phase=online]")?;
        if active == "second-backend" {
            wait_streams(&second.as_ref().unwrap().0)?;
        } else {
            wait_streams(&primary)?;
        }
        verify_restricted_n(b, &p, 2)?;
        wait_attr(b, &p, "html", "data-offline", "unavailable")?;
        let release = b.attr(&p, "html", "data-release")?.unwrap_or_default();
        check(
            release == site.release()?,
            format!("displayed release {release:?} does not match package {:?}", site.release()?),
        )?;
        clear_requests(&primary)?;
        if let Some((m, _)) = second.as_ref() {
            clear_requests(m)?;
        }
        let event_mark = b.events(&p).len();
        let expected = scenario(
            b,
            &p,
            &primary,
            second.as_ref().map(|(m, _)| m),
            &origin,
            event_mark,
        )?;
        match setup.end {
            SettingsEnd::Online => {
                b.wait(&p, "#connection-status[data-phase=online]")?;
            }
            SettingsEnd::Setup => {
                b.wait(&p, "#be-setup #backend-form")?;
                let manager = b.node(&p, "#be-manager[open]")?;
                check(manager == 0, format!("backend manager still open on setup page: node={manager}"))?;
            }
        }
        let recovery = b.node(&p, "#recovery[data-failure]:not([hidden])")?;
        check(recovery == 0, format!("recovery screen is visible: node={recovery}"))?;
        verify_restricted_n(b, &p, expected.documents)?;
        wait_settings_9090_outcome(b, &p, setup.allowed_9090, "settings external 9090 checks")?;
        let events = b.events(&p);
        check(events.len() < 4096, format!("page event buffer too full: {}", events.len()))?;
        check_settings_external_requests(&events, setup.allowed_9090)?;
        {
            let state = primary.state.lock().map_err(|_| state_poisoned())?;
            let extra: Vec<&str> = state.requests.iter()
                .filter(|r| !expected.methods.contains(&r.method.as_str()))
                .map(|r| r.method.as_str())
                .collect();
            check(extra.is_empty(), format!("unexpected primary mock requests: {extra:?}"))?;
        }
        if let Some((m, _)) = second.as_ref() {
            let state = m.state.lock().map_err(|_| state_poisoned())?;
            let extra: Vec<&str> = state.requests.iter()
                .filter(|r| !expected.methods.contains(&r.method.as_str()))
                .map(|r| r.method.as_str())
                .collect();
            check(extra.is_empty(), format!("unexpected second mock requests: {extra:?}"))?;
        }
        match &expected.disconnects {
            ExpectedDisconnects::None => {}
            ExpectedDisconnects::Single(id, status) => recheck_single_close(&primary, id, *status)?,
            ExpectedDisconnects::Two(ids) => recheck_two_closes(&primary, ids)?,
            ExpectedDisconnects::All => recheck_close_all(&primary)?,
            ExpectedDisconnects::Calls { .. } => {
                return Err(bad("settings cases must not use ExpectedDisconnects::Calls"));
            }
        }
        let dropped = b.dropped_events().saturating_sub(dropped_start);
        check(dropped == 0, format!("dropped CDP events in this scenario: {dropped}"))?;
        println!(
            "case-ready origin={origin} release={} events={}",
            site.release()?, events.len()
        );
        Ok(expected)
    })();
    let clear_download = if setup.uses_download {
        b.clear_settings_download_dir()
    } else {
        Ok(())
    };
    let close_result = b.close_page(p);
    drop(second_pusher);
    drop(primary_pusher);
    drop(host);
    drop(second);
    drop(primary);
    result?;
    close_result?;
    clear_download?;
    Ok(())
}

pub(crate) fn prepare_settings_dirs() -> Result<()> {
    settings_test_fs::create_settings_dirs()?;
    Ok(())
}

pub(crate) fn settings_profile_root() -> Result<PathBuf> {
    settings_test_fs::profile_root()
}

pub(crate) fn verify_settings_profile_removed(root: &PathBuf) -> Result<()> {
    settings_test_fs::profile_removed(root)
}

pub(crate) fn clear_settings_export_file() -> Result<()> {
    settings_test_fs::remove_file_if_exists(
        settings_test_fs::EXPORT_DIR,
        settings_test_fs::EXPORT_FILE,
    )
}

pub(crate) fn wait_settings_export_file() -> Result<String> {
    let dir = settings_test_fs::owned_dir(settings_test_fs::EXPORT_DIR)?;
    let path = dir.join(settings_test_fs::EXPORT_FILE);
    let mut last = String::from("missing");
    wait_for(Duration::from_secs(10), Duration::from_millis(50), || {
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                last = "missing".into();
                Ok(false)
            }
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                    last = "not a regular file".into();
                    return Ok(false);
                }
                match std::fs::read_to_string(&path) {
                    Ok(text) if serde_json::from_str::<Value>(&text).is_ok() => {
                        last = format!("valid bytes={}", text.len());
                        Ok(true)
                    }
                    Ok(text) => {
                        last = format!("incomplete json bytes={}", text.len());
                        Ok(false)
                    }
                    Err(_) => {
                        last = "read pending".into();
                        Ok(false)
                    }
                }
            }
            Err(_) => {
                last = "metadata pending".into();
                Ok(false)
            }
        }
    }).map_err(|e| bad(&format!("waiting for exported settings file: {last}: {e}")))?;
    let mut names: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    check(
        names == vec![settings_test_fs::EXPORT_FILE.to_string()],
        format!("settings export directory has unexpected entries: {names:?}"),
    )?;
    let bytes = settings_test_fs::read_file(
        settings_test_fs::EXPORT_DIR,
        settings_test_fs::EXPORT_FILE,
    )?;
    String::from_utf8(bytes).map_err(|_| bad("export file is not utf-8"))
}

fn settings_export_file_names() -> String {
    let dir = match settings_test_fs::owned_dir(settings_test_fs::EXPORT_DIR) {
        Ok(dir) => dir,
        Err(e) => return format!("<unavailable: {e}>"),
    };
    let mut names = Vec::new();
    match std::fs::read_dir(&dir) {
        Ok(entries) => {
            for entry in entries {
                match entry {
                    Ok(entry) => names.push(entry.file_name().to_string_lossy().into_owned()),
                    Err(e) => return format!("<read error: {e}>"),
                }
            }
            names.sort();
            format!("{names:?}")
        }
        Err(e) => format!("<unavailable: {e}>"),
    }
}

pub(crate) fn settings_export_diagnosis(b: &Browser, p: &Page, mark: usize) -> String {
    let events = b.events(p);
    let slice = events.get(mark..).unwrap_or(&[]);
    let mut blob_requests = 0usize;
    let mut blob_paused = 0usize;
    let mut blob_blocked = 0usize;
    let mut blob_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut last_error = String::new();
    for event in slice {
        let method = event["method"].as_str().unwrap_or("");
        let mut urls: Vec<&str> = Vec::new();
        if let Some(url) = event["params"]["request"]["url"].as_str() {
            urls.push(url);
        }
        if let Some(url) = event["params"]["url"].as_str() {
            urls.push(url);
        }
        if urls.iter().any(|url| url.starts_with("blob:")) {
            if method == "Network.requestWillBeSent" {
                blob_requests += 1;
                if let Some(id) = event["params"]["requestId"].as_str() {
                    blob_ids.insert(id.to_owned());
                }
            } else if method == "Fetch.requestPaused" {
                blob_paused += 1;
            }
        }
        if method == "Network.loadingFailed" {
            if let Some(error) = event["params"]["errorText"].as_str() {
                last_error = error.to_owned();
            }
            if event["params"]["requestId"].as_str().is_some_and(|id| blob_ids.contains(id)) {
                blob_blocked += 1;
            }
        }
    }
    format!(
        "blob requestWillBeSent={blob_requests} fetchPaused={blob_paused} blobFailed={blob_blocked} lastNetworkError={last_error:?} exportFiles={} downloads={:?}",
        settings_export_file_names(),
        b.settings_download_event_summary()
    )
}

pub(crate) fn write_settings_fixture(name: &str, text: &str) -> Result<()> {
    settings_test_fs::write_file(settings_test_fs::FIXTURES_DIR, name, text.as_bytes())?;
    Ok(())
}

pub(crate) fn copy_export_to_fixture(name: &str) -> Result<()> {
    let bytes = settings_test_fs::read_file(
        settings_test_fs::EXPORT_DIR,
        settings_test_fs::EXPORT_FILE,
    )?;
    settings_test_fs::write_file(settings_test_fs::FIXTURES_DIR, name, &bytes)?;
    Ok(())
}

pub(crate) fn remove_settings_fixture(name: &str) -> Result<()> {
    settings_test_fs::remove_file_if_exists(settings_test_fs::FIXTURES_DIR, name)
}

#[derive(Clone)]
pub(crate) struct StoredBackend {
    pub id: String,
    pub endpoint: String,
    pub label: Option<String>,
    password: String,
}

impl StoredBackend {
    pub(crate) fn password_matches(&self, expected: &str) -> bool {
        self.password == expected
    }
}

impl std::fmt::Debug for StoredBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredBackend")
            .field("id", &self.id)
            .field("endpoint", &self.endpoint)
            .field("label", &self.label)
            .field("password", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct StoredPrefs {
    pub active_id: Option<String>,
    pub backends: Vec<StoredBackend>,
    pub has_language: bool,
    pub has_theme: bool,
}

pub(crate) fn stored_prefs(b: &mut Browser, p: &Page, origin: &str) -> Result<StoredPrefs> {
    let map = stored_map(b, p, origin)?;
    let raw = map
        .get("nodekeep-rust-b/preferences-v1")
        .ok_or_else(|| bad("missing preferences-v1"))?;
    let value: Value = serde_json::from_str(raw).map_err(|_| bad("invalid preferences-v1 JSON"))?;
    let obj = value
        .as_object()
        .ok_or_else(|| bad("preferences-v1 is not an object"))?;
    let mut backends = Vec::new();
    for item in obj
        .get("backends")
        .and_then(Value::as_array)
        .ok_or_else(|| bad("preferences-v1 backends missing"))?
    {
        backends.push(StoredBackend {
            id: item["id"].as_str().unwrap_or_default().to_owned(),
            endpoint: item["endpoint"].as_str().unwrap_or_default().to_owned(),
            label: item["label"].as_str().map(str::to_owned),
            password: item["password"].as_str().unwrap_or_default().to_owned(),
        });
    }
    Ok(StoredPrefs {
        active_id: obj.get("active_id").and_then(Value::as_str).map(str::to_owned),
        backends,
        has_language: obj.contains_key("language"),
        has_theme: obj.contains_key("theme"),
    })
}

pub(crate) fn wait_stored_prefs(
    b: &mut Browser,
    p: &Page,
    origin: &str,
    what: &str,
    mut ready: impl FnMut(&StoredPrefs) -> bool,
) -> Result<StoredPrefs> {
    let mut last = String::from("<no observation>");
    wait_for(Duration::from_secs(10), Duration::from_millis(50), || {
        let prefs = stored_prefs(b, p, origin)?;
        let ok = ready(&prefs);
        last = format!("{prefs:?}");
        Ok(ok)
    }).map_err(|e| bad(&format!("waiting for preferences ({what}): {last}: {e}")))?;
    stored_prefs(b, p, origin)
}

pub(crate) fn raw_settings_snapshot(b: &mut Browser, p: &Page, origin: &str) -> Result<String> {
    let outer = b.storage(p, origin)?;
    outer
        .get("nodekeep-rust-b/settings-v2")
        .cloned()
        .ok_or_else(|| bad("missing settings-v2 storage"))
}

pub(crate) fn check_settings_unchanged(before: &str, after: &str, what: &str) -> Result<()> {
    check(
        before == after,
        format!(
            "{what}: settings-v2 changed (before bytes={}, after bytes={})",
            before.len(), after.len()
        ),
    )
}

const SETTINGS_9090_URL: &str = "http://127.0.0.1:9090/daemon.StartedService/GetVersion";

fn settings_url_allowed(url: &str) -> bool {
    if let Some(rest) = url
        .strip_prefix("http://127.0.0.1:")
        .or_else(|| url.strip_prefix("ws://127.0.0.1:"))
    {
        let port = rest.split(['/', '?', '#']).next().unwrap_or_default();
        return port.len() == 5
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|p| (48100..=48199).contains(&p));
    }
    url.starts_with("data:") || url.starts_with("blob:") || url.starts_with("about:")
}

#[derive(Default)]
struct Settings9090Scan {
    request_ids: Vec<String>,
    options: usize,
    posts: usize,
    paused: usize,
    failed: BTreeMap<String, String>,
    finished: std::collections::BTreeSet<String>,
}

fn settings_9090_error_accepted(error: &str) -> bool {
    let upper = error.to_ascii_uppercase();
    upper.contains("BLOCKED")
        || upper.contains("ABORT")
        || upper.contains("CANCEL")
}

impl Settings9090Scan {
    fn attempts(&self) -> usize {
        self.options.max(self.posts)
    }

    fn failed_accepted(&self) -> usize {
        self.request_ids
            .iter()
            .filter(|id| {
                self.failed.get(*id).is_some_and(|error| {
                    settings_9090_error_accepted(error)
                })
            })
            .count()
    }
}

fn scan_settings_9090(events: &[Value]) -> Settings9090Scan {
    let mut scan = Settings9090Scan::default();
    for event in events {
        let method = event["method"].as_str().unwrap_or("");
        if method == "Network.requestWillBeSent"
            && event["params"]["request"]["url"] == SETTINGS_9090_URL
        {
            match event["params"]["request"]["method"].as_str() {
                Some("OPTIONS") => scan.options += 1,
                Some("POST") => scan.posts += 1,
                _ => {}
            }
            if matches!(
                event["params"]["request"]["method"].as_str(),
                Some("OPTIONS" | "POST")
            ) {
                scan.request_ids.push(
                    event["params"]["requestId"].as_str().unwrap_or_default().to_owned(),
                );
            }
        } else if method == "Fetch.requestPaused"
            && event["params"]["request"]["url"] == SETTINGS_9090_URL
        {
            scan.paused += 1;
        }
        if method == "Network.loadingFailed"
            && let Some(id) = event["params"]["requestId"].as_str()
        {
            scan.failed.insert(
                id.to_owned(),
                event["params"]["errorText"].as_str().unwrap_or_default().to_owned(),
            );
        }
        if (method == "Network.responseReceived" || method == "Network.loadingFinished")
            && let Some(id) = event["params"]["requestId"].as_str()
        {
            scan.finished.insert(id.to_owned());
        }
    }
    scan
}

fn validate_settings_9090(scan: &Settings9090Scan, allowed: (usize, usize)) -> Result<()> {
    let attempts = scan.attempts();
    if attempts < allowed.0 || attempts > allowed.1 {
        return Err(bad(&format!(
            "9090 attempt count {} outside expected {}..={}",
            attempts, allowed.0, allowed.1
        )));
    }
    if scan.paused > scan.request_ids.len() {
        return Err(bad(&format!(
            "9090 fetchPaused count {} exceeds request events {}",
            scan.paused, scan.request_ids.len()
        )));
    }
    for id in &scan.request_ids {
        if scan.finished.contains(id) {
            return Err(bad("9090 request received a response"));
        }
        if let Some(error) = scan.failed.get(id)
            && !settings_9090_error_accepted(error)
        {
            return Err(bad(&format!("9090 request ended unexpectedly: {error:?}")));
        }
    }
    if attempts > 0 && scan.failed_accepted() < attempts {
        return Err(bad("9090 request has no terminal blocked or canceled record"));
    }
    Ok(())
}

pub(crate) fn wait_settings_9090_outcome(
    b: &mut Browser,
    p: &Page,
    allowed: (usize, usize),
    what: &str,
) -> Result<()> {
    let mut last = String::from("<no observation>");
    let matched = wait_for(Duration::from_secs(5), Duration::from_millis(50), || {
        let events = b.events(p);
        let scan = scan_settings_9090(&events);
        let attempts = scan.attempts();
        if attempts > allowed.1 {
            return Err(bad(&format!(
                "9090 attempt count {} exceeds expected max {}",
                attempts, allowed.1
            )));
        }
        let terminal = attempts == 0 || scan.failed_accepted() >= attempts;
        last = format!(
            "9090 attempts={attempts} options={} posts={} paused={} failed_accepted={terminal}",
            scan.options, scan.posts, scan.paused
        );
        if attempts < allowed.0 || !terminal {
            return Ok(false);
        }
        validate_settings_9090(&scan, allowed)?;
        Ok(true)
    });
    match matched {
        Ok(_) => Ok(()),
        Err(e) => {
            let detail = if e.kind() == io::ErrorKind::TimedOut {
                format!("{last}; 9090 outcome not settled")
            } else {
                e.to_string()
            };
            Err(bad(&format!("{what}: {detail}")))
        }
    }
}

pub(crate) fn wait_settings_9090_request(
    b: &mut Browser,
    p: &Page,
    expected: usize,
) -> Result<()> {
    wait_settings_9090_outcome(b, p, (expected, expected), "settings 9090 request")
}

pub(crate) fn check_settings_external_requests(
    events: &[Value],
    allowed_9090: (usize, usize),
) -> Result<()> {
    let scan = scan_settings_9090(events);
    for event in events {
        let method = event["method"].as_str().unwrap_or("");
        let mut urls: Vec<&str> = Vec::new();
        if let Some(url) = event["params"]["request"]["url"].as_str() {
            urls.push(url);
        }
        if let Some(url) = event["params"]["url"].as_str() {
            urls.push(url);
        }
        for url in urls {
            if url == SETTINGS_9090_URL {
                let recognized = (method == "Network.requestWillBeSent"
                    && matches!(
                        event["params"]["request"]["method"].as_str(),
                        Some("OPTIONS" | "POST")
                    ))
                    || method == "Fetch.requestPaused";
                if !recognized {
                    return Err(bad(&format!("unexpected 9090 request event {method}")));
                }
            } else if !settings_url_allowed(url) {
                return Err(bad(&format!("non-loopback request from event {method}: {url}")));
            }
        }
    }
    validate_settings_9090(&scan, allowed_9090)
}

#[derive(Clone)]
pub(crate) struct SettingsEndpoint<'a> {
    pub mock: &'a mock::Mock,
    pub base: String,
}

#[derive(Clone)]
pub(crate) struct OtherRule {
    pub url: String,
    pub min: usize,
    pub max: usize,
}

fn service_method_from_prefix(url: &str, prefix: &str) -> Option<String> {
    let rest = url.strip_prefix(prefix)?;
    let method = rest.split(['?', '#']).next()?;
    if method.is_empty() || method.contains('/') {
        return None;
    }
    Some(method.to_owned())
}

fn browser_service_calls(
    b: &Browser,
    p: &Page,
    mark: usize,
    endpoints: &[SettingsEndpoint<'_>],
) -> Result<(Vec<BTreeMap<String, usize>>, Vec<String>)> {
    let events = b.events(p);
    let slice = events.get(mark..).unwrap_or(&[]);
    let mut maps: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); endpoints.len()];
    let mut other: Vec<String> = Vec::new();
    for event in slice {
        let method = event["method"].as_str().unwrap_or("");
        if method == "Network.requestWillBeSent" {
            if event["params"]["request"]["method"].as_str() != Some("POST") {
                continue;
            }
            let Some(url) = event["params"]["request"]["url"].as_str() else { continue };
            let mut matched = None;
            for (i, endpoint) in endpoints.iter().enumerate() {
                let prefix = format!("{}/daemon.StartedService/", endpoint.base);
                if let Some(name) = service_method_from_prefix(url, &prefix) {
                    matched = Some((i, name));
                    break;
                }
            }
            if let Some((i, name)) = matched {
                *maps[i].entry(name).or_insert(0) += 1;
            } else if url.contains("/daemon.StartedService/") {
                other.push(url.to_owned());
            }
        } else if method == "Network.webSocketCreated" {
            let Some(url) = event["params"]["url"].as_str() else { continue };
            let mut matched = None;
            for (i, endpoint) in endpoints.iter().enumerate() {
                let ws_base = endpoint.base.replacen("http://", "ws://", 1);
                let prefix = format!("{}/daemon.StartedService/", ws_base);
                if let Some(name) = service_method_from_prefix(url, &prefix) {
                    matched = Some((i, name));
                    break;
                }
            }
            if let Some((i, name)) = matched {
                *maps[i].entry(name).or_insert(0) += 1;
            } else if url.contains("/daemon.StartedService/") {
                other.push(url.to_owned());
            }
        }
    }
    Ok((maps, other))
}

pub(crate) fn check_browser_vs_mock(
    b: &Browser,
    p: &Page,
    mark: usize,
    endpoints: &[SettingsEndpoint<'_>],
    other: &[OtherRule],
    what: &str,
) -> Result<()> {
    let mut last = String::from("<no observation>");
    let matched = wait_for(Duration::from_secs(5), Duration::from_millis(50), || {
        let mut mock_maps: Vec<BTreeMap<String, usize>> = Vec::new();
        for endpoint in endpoints {
            let state = endpoint.mock.state.lock().map_err(|_| state_poisoned())?;
            let mut map = BTreeMap::new();
            let mut pending = 0usize;
            for row in &state.requests {
                if row.status.is_none() {
                    pending += 1;
                    continue;
                }
                *map.entry(row.method.clone()).or_insert(0) += 1;
            }
            if pending > 0 {
                last = format!("mock has {pending} pending request(s)");
                return Ok(false);
            }
            mock_maps.push(map);
        }
        let (browser_maps, other_urls) = browser_service_calls(b, p, mark, endpoints)?;
        if browser_maps != mock_maps {
            last = format!("browser={browser_maps:?} mock={mock_maps:?}");
            return Ok(false);
        }
        let mut counts = vec![0usize; other.len()];
        for url in &other_urls {
            let Some(i) = other.iter().position(|rule| &rule.url == url) else {
                return Err(bad(&format!("unexpected browser service request {url}")));
            };
            counts[i] += 1;
        }
        for (i, rule) in other.iter().enumerate() {
            if counts[i] < rule.min || counts[i] > rule.max {
                last = format!(
                    "other rule {} count {} outside {}..={}",
                    rule.url, counts[i], rule.min, rule.max
                );
                return Ok(false);
            }
        }
        last = format!("browser={browser_maps:?} mock={mock_maps:?} other={counts:?}");
        Ok(true)
    });
    if matched.is_ok() {
        Ok(())
    } else {
        Err(bad(&format!("{what}: browser/mock request lists differ; last seen: {last}")))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ReqExpect {
    pub method: &'static str,
    pub websocket: bool,
    pub authorized: bool,
    pub status: u16,
    pub min: usize,
    pub max: usize,
}

pub(crate) fn check_mock_requests(
    mock: &mock::Mock,
    expected: &[ReqExpect],
    what: &str,
) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let mut counts: Vec<usize> = vec![0; expected.len()];
            let mut pending = 0usize;
            for row in &state.requests {
                let Some(status) = row.status else {
                    pending += 1;
                    continue;
                };
                if let Some(index) = expected.iter().position(|rule| {
                    rule.method == row.method
                        && rule.websocket == row.websocket
                        && rule.authorized == row.authorized
                        && rule.status == status
                }) {
                    counts[index] += 1;
                }
            }
            let minimums_met = expected
                .iter()
                .enumerate()
                .all(|(index, rule)| counts[index] >= rule.min);
            Ok((
                pending == 0 && minimums_met,
                format!("pending mock requests={pending}, counts={counts:?}"),
            ))
        },
        &format!("{what}: mock requests reached expected minimums"),
    )?;
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    let mut counts: Vec<usize> = vec![0; expected.len()];
    for row in &state.requests {
        let Some(status) = row.status else {
            return Err(bad(&format!("{what}: request without final status")));
        };
        let matched = expected.iter().position(|e| {
            e.method == row.method
                && e.websocket == row.websocket
                && e.authorized == row.authorized
                && e.status == status
        });
        let Some(index) = matched else {
            return Err(bad(&format!(
                "{what}: unexpected mock request {} websocket={} authorized={} status={}",
                row.method, row.websocket, row.authorized, status
            )));
        };
        counts[index] += 1;
    }
    for (index, rule) in expected.iter().enumerate() {
        let count = counts[index];
        if count < rule.min || count > rule.max {
            return Err(bad(&format!(
                "{what}: {} websocket={} authorized={} status={} count {} outside {}..={}",
                rule.method, rule.websocket, rule.authorized, rule.status, count, rule.min, rule.max
            )));
        }
    }
    Ok(())
}

pub(crate) fn settings_opens(mock: &mock::Mock) -> Result<BTreeMap<String, usize>> {
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    Ok(STREAM_METHODS.iter().map(|method| {
        ((*method).to_owned(), *state.opens.get(*method).unwrap_or(&0))
    }).collect())
}

pub(crate) fn wait_settings_opens_after(
    mock: &mock::Mock,
    before: &BTreeMap<String, usize>,
    what: &str,
) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let rows: Vec<(&str, usize, usize)> = STREAM_METHODS.iter().map(|method| {
                let now = *state.opens.get(*method).unwrap_or(&0);
                let was = *before.get(*method).unwrap_or(&0);
                (*method, was, now)
            }).collect();
            let ok = rows.iter().all(|(_, was, now)| now > was);
            Ok((ok, format!("stream opens (method, before, now)={rows:?}")))
        },
        what,
    )
}

pub(crate) fn wait_settings_reload(
    b: &mut Browser,
    p: &Page,
    mock: &mock::Mock,
    documents: usize,
    before: &BTreeMap<String, usize>,
) -> Result<()> {
    verify_restricted_n(b, p, documents)?;
    b.wait(p, "#app[data-running]:not([hidden])")?;
    b.wait(p, "#connection-status[data-phase=online]")?;
    wait_attr(b, p, "html", "data-offline", "unavailable")?;
    wait_settings_opens_after(mock, before, "reloaded page opened new streams")?;
    Ok(())
}
