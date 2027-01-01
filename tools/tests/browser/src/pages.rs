//! Daily connection-page browser checks on a restricted loopback HTTP origin.
use super::*;
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    thread,
    time::Duration,
};

const SYNTHETIC_SECRET: &str = "synthetic-test";
const BASE_COLUMNS: [&str; 10] = [
    "close", "host", "type", "rule", "chains", "ul", "dl", "upload", "download", "time",
];

struct StatusPusher {
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl StatusPusher {
    fn start(state: Arc<Mutex<mock::State>>) -> Self {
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

struct Expected {
    methods: &'static [&'static str],
    documents: usize,
}

fn check(ok: bool, message: impl Into<String>) -> Result<()> {
    if ok { Ok(()) } else { Err(bad(&message.into())) }
}

fn wait_cond(mut probe: impl FnMut() -> Result<bool>, what: &str) -> Result<()> {
    wait_for(Duration::from_secs(10), Duration::from_millis(50), &mut probe)
        .map(|_| ())
        .map_err(|e| bad(&format!("timed out waiting for {what}: {e}")))
}

fn text_of(b: &mut Browser, p: &Page, selector: &str) -> Result<String> {
    b.text(p, selector)?
        .map(|s| s.trim().to_string())
        .ok_or_else(|| bad(&format!("missing text element {selector}")))
}

fn wait_text(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    wait_cond(
        || Ok(text_of(b, p, selector).map(|s| s == expected).unwrap_or(false)),
        &format!("{selector} text {expected:?}"),
    )
}

fn wait_text_contains(b: &mut Browser, p: &Page, selector: &str, expected: &str) -> Result<()> {
    wait_cond(
        || Ok(text_of(b, p, selector).map(|s| s.contains(expected)).unwrap_or(false)),
        &format!("{selector} text containing {expected:?}"),
    )
}

fn wait_absent(b: &mut Browser, p: &Page, selector: &str) -> Result<()> {
    wait_cond(|| Ok(b.node(p, selector)? == 0), &format!("{selector} absent"))
}

fn verify_restricted_n(b: &mut Browser, p: &Page, documents: usize) -> Result<()> {
    wait_cond(
        || {
            let count = b.events(p).iter().filter(|e| {
                e["method"] == "Runtime.consoleAPICalled"
                    && e["params"]["args"][0]["value"] == "nk-http"
            }).count();
            Ok(count >= documents)
        },
        &format!("{documents} restricted document report(s)"),
    )?;
    b.verify_restricted(p, documents)
}

fn no_external_requests(events: &[Value]) -> Result<()> {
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

fn connection(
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

fn base_state() -> mock::State {
    let mut state = mock::State::default();
    state.token = Some(SYNTHETIC_SECRET.into());
    state.connections = vec![
        connection(
            "conn-1", "example.com", "domain_suffix:example.com",
            "10.0.0.5:51001", "10.0.0.1:443", 10000, 20000, &["Proxy", "Node-A"],
        ),
        connection(
            "conn-2", "api.test", "domain:api.test",
            "10.0.0.6:51002", "10.0.0.2:443", 3000, 7000, &["Proxy", "Node-B"],
        ),
    ];
    state
}

fn stored_map(b: &mut Browser, p: &Page, origin: &str) -> Result<BTreeMap<String, String>> {
    let outer = b.storage(p, origin)?;
    let raw = outer
        .get("nodekeep-rust-b/settings-v2")
        .ok_or_else(|| bad("missing settings-v2 storage"))?;
    serde_json::from_str(raw).map_err(|e| bad(&format!("invalid settings-v2: {e}")))
}

fn stored_json(b: &mut Browser, p: &Page, origin: &str, key: &str) -> Result<Value> {
    let map = stored_map(b, p, origin)?;
    let raw = map.get(key).ok_or_else(|| bad(&format!("missing stored key {key}")))?;
    serde_json::from_str(raw).map_err(|e| bad(&format!("invalid JSON at {key}: {e}")))
}

fn state_poisoned() -> io::Error {
    bad("mock state poisoned")
}

fn push_connection(mock: &mock::Mock, row: wire::ConnectionRow) -> Result<()> {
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

fn update_connection(mock: &mock::Mock, id: &str, up: i64, down: i64) -> Result<()> {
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

fn wait_disconnects(mock: &mock::Mock, total: usize, forbid_all: bool, what: &str) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            let done = state.requests.iter().filter(|r| {
                matches!(r.method.as_str(), "CloseConnection" | "CloseAllConnections")
                    && r.status.is_some()
            }).count();
            let all = state.requests.iter().any(|r| {
                r.method == "CloseAllConnections" && r.status.is_some()
            });
            Ok(done >= total || (forbid_all && all))
        },
        what,
    )
}

fn disconnect_records(mock: &mock::Mock) -> Result<Vec<(String, String, bool, Option<u16>)>> {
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

fn check_single_close(records: &[(String, String, bool, Option<u16>)], id: &str, status: u16) -> Result<()> {
    check(records.len() == 1, format!("expected exactly 1 disconnect request, got {records:?}"))?;
    let (method, actual, authorized, code) = &records[0];
    check(
        method == "CloseConnection" && actual == id && *authorized && *code == Some(status),
        format!("expected CloseConnection({id}) authorized status {status}, got {records:?}"),
    )
}

fn check_two_closes(records: &[(String, String, bool, Option<u16>)], ids: &[&str]) -> Result<()> {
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

fn wait_streams(mock: &mock::Mock) -> Result<()> {
    wait_cond(
        || {
            let state = mock.state.lock().map_err(|_| state_poisoned())?;
            Ok(["SubscribeGroups", "SubscribeOutbounds", "SubscribeStatus", "SubscribeConnections", "SubscribeLog"]
                .iter().all(|m| state.active(m) >= 1))
        },
        "five mock subscriptions",
    )
}

fn clear_requests(mock: &mock::Mock) -> Result<()> {
    mock.state.lock().map_err(|_| state_poisoned())?.requests.clear();
    Ok(())
}

fn run_case(
    b: &mut Browser,
    site: &Arc<Site>,
    state: mock::State,
    viewport: Option<(u32, u32, bool)>,
    scenario: impl FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>,
) -> Result<()> {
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
        let raw = serde_json::to_string(&stored)?;
        b.store(&p, &origin, "nodekeep-rust-b/settings-v2", &raw)?;
        b.goto(&p, &format!("{origin}/#/connections"))?;
        b.wait(&p, "#app[data-running]:not([hidden])")?;
        b.wait(&p, "#connection-status[data-phase=online]")?;
        wait_streams(&mock)?;
        verify_restricted_n(b, &p, 2)?;
        wait_cond(
            || Ok(b.attr(&p, "html", "data-offline")?.as_deref() == Some("unavailable")),
            "restricted offline status",
        )?;
        let release = b.attr(&p, "html", "data-release")?.unwrap_or_default();
        check(release == site.release()?, format!("displayed release {release:?} does not match package"))?;
        clear_requests(&mock)?;
        let expected = scenario(b, &p, &mock, &origin)?;
        wait_cond(
            || Ok(b.attr(&p, "#connection-status", "data-phase")?.as_deref() == Some("online")),
            "online status at scenario end",
        )?;
        check(
            b.node(&p, "#recovery[data-failure]:not([hidden])")? == 0,
            "recovery screen is visible",
        )?;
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
        check(b.dropped_events() == 0, format!("dropped CDP events: {}", b.dropped_events()))?;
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

#[test]
#[ignore = "one registered Chrome launch"]
fn connections_list_and_filters() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, state: mock::State, viewport: Option<(u32, u32, bool)>,
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>>| {
        match run_case(&mut b, &site, state, viewport, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("initial_list_and_live_updates", base_state(), None, Box::new(|b, p, mock, origin| {
        b.wait(p, "#cn-list #cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-list #cn-body tr[data-id='conn-2']")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='host']")? == "example.com:443", "conn-1 host")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-2'] td[data-col='host']")? == "api.test:443", "conn-2 host")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='chains']")? == "Node-A → Proxy", "conn-1 chains")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='upload']")? == "10 kB", "conn-1 upload")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='download']")? == "20 kB", "conn-1 download")?;
        wait_text(b, p, "[data-op=active] span", "2")?;

        push_connection(mock, connection(
            "conn-3", "new.example.test", "rule-new",
            "10.0.0.7:51003", "10.0.0.3:443", 11000, 22000, &["Proxy", "Node-A"],
        ))?;
        wait_cond(|| Ok(b.node(p, "#cn-body tr[data-id='conn-3']")? != 0), "new conn-3 row")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-3'] td[data-col='host']")? == "new.example.test:443", "conn-3 host")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-3'] td[data-col='upload']")? == "11 kB", "conn-3 upload")?;
        wait_text(b, p, "[data-op=active] span", "3")?;

        update_connection(mock, "conn-1", 500, 700)?;
        wait_text_contains(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='download']", "20.7 kB")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='upload']")? == "10.5 kB", "updated conn-1 upload")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='dl']")? == "700 B/s", "updated conn-1 dl")?;
        check(text_of(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='ul']")? == "500 B/s", "updated conn-1 ul")?;

        {
            let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
            check(state.disconnect("conn-2"), "mock disconnect conn-2")?;
        }
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#cn-tab-all")?;
        wait_cond(|| Ok(b.attr(p, "#cn-tab-all", "aria-pressed")?.as_deref() == Some("true")), "all tab pressed")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        check(b.node(p, "#cn-body tr[data-id='conn-2'] [data-op='close']")? == 0, "closed row has no close button")?;
        check(b.node(p, "#cn-body tr[data-id='conn-1'] [data-op='close']")? != 0, "active row keeps close button")?;
        click(b, p, "[data-op=active]")?;
        wait_cond(|| Ok(b.attr(p, "[data-op=active]", "aria-pressed")?.as_deref() == Some("true")), "active tab pressed")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        b.wait(p, "#cn-body tr[data-id='conn-3']")?;
        let _ = origin;
        Ok(Expected { methods: &[], documents: 2 })
    }));

    run("search_clear_and_empty", base_state(), None, Box::new(|b, p, _mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        b.fill(p, "#cn-search", "EXAMPLE")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "1 / 2")?;
        b.fill(p, "#cn-search", "no-such-value")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        b.wait(p, "#cn-list .cn-empty")?;
        wait_text(b, p, "[data-op=active] span", "0 / 2")?;
        click(b, p, "[data-op=clear]")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "2")?;
        Ok(Expected { methods: &[], documents: 2 })
    }));

    run("sort_table_storage", base_state(), None, Box::new(|b, p, _mock, origin| {
        b.wait(p, "#cn-list #cn-body tr:first-child[data-id='conn-2']")?;
        click(b, p, "th[data-key='download'][data-op='sort']")?;
        b.wait(p, "#cn-list #cn-body tr:first-child[data-id='conn-1']")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["sorts"] == json!([{"id":"download","desc":true}]), format!("sorts after first click: {cfg}"))?;
        check(cfg["sort"] == "host" && cfg["desc"] == false, format!("table sort must not change card sort: {cfg}"))?;
        click(b, p, "th[data-key='download'][data-op='sort']")?;
        b.wait(p, "#cn-list #cn-body tr:first-child[data-id='conn-2']")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["sorts"] == json!([{"id":"download","desc":false}]), format!("sorts after second click: {cfg}"))?;
        Ok(Expected { methods: &[], documents: 2 })
    }));

    run("source_filter", {
        let mut state = base_state();
        state.connections = vec![
            connection("src-1", "s1.example.test", "rule-s1", "10.0.0.5:41000", "10.0.0.1:443", 1000, 2000, &["Proxy","Node-A"]),
            connection("src-2", "s2.example.test", "rule-s2", "10.0.0.6:42000", "10.0.0.2:443", 1000, 2000, &["Proxy","Node-B"]),
            connection("src-3", "s3.example.test", "rule-s3", "", "10.0.0.3:443", 1000, 2000, &["Proxy","Node-A"]),
        ];
        state
    }, None, Box::new(|b, p, _mock, _origin| {
        b.wait(p, "#cn-body tr[data-id='src-1']")?;
        b.wait(p, "#cn-body tr[data-id='src-2']")?;
        b.wait(p, "#cn-body tr[data-id='src-3']")?;
        wait_text(b, p, "[data-op=active] span", "3")?;
        click(b, p, "#cn-source-trigger")?;
        b.wait(p, "#ui-menu #ui-choice-1")?;
        wait_text(b, p, "#ui-choice-1", "Inner")?;
        wait_text(b, p, "#ui-choice-2", "10.0.0.5")?;
        click(b, p, "#ui-choice-2")?;
        wait_text(b, p, "#cn-source-trigger", "10.0.0.5")?;
        b.wait(p, "#cn-body tr[data-id='src-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='src-2']")?;
        wait_absent(b, p, "#cn-body tr[data-id='src-3']")?;
        wait_text(b, p, "[data-op=active] span", "1 / 3")?;
        click(b, p, "#cn-source-trigger")?;
        b.wait(p, "#ui-menu #ui-choice-1")?;
        wait_text(b, p, "#ui-choice-1", "Inner")?;
        click(b, p, "#ui-choice-1")?;
        wait_text(b, p, "#cn-source-trigger", "Inner")?;
        b.wait(p, "#cn-body tr[data-id='src-3']")?;
        wait_absent(b, p, "#cn-body tr[data-id='src-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='src-2']")?;
        wait_text(b, p, "[data-op=active] span", "1 / 3")?;
        click(b, p, "#cn-source-trigger")?;
        b.wait(p, "#ui-menu #ui-choice-0")?;
        wait_text(b, p, "#ui-choice-0", "All")?;
        click(b, p, "#ui-choice-0")?;
        wait_text(b, p, "#cn-source-trigger", "All")?;
        b.wait(p, "#cn-body tr[data-id='src-1']")?;
        b.wait(p, "#cn-body tr[data-id='src-2']")?;
        b.wait(p, "#cn-body tr[data-id='src-3']")?;
        wait_text(b, p, "[data-op=active] span", "3")?;
        Ok(Expected { methods: &[], documents: 2 })
    }));

    run("tabs_all_closed_and_reload", base_state(), None, Box::new(|b, p, mock, origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#cn-body tr[data-id='conn-2'] [data-op='close']")?;
        wait_disconnects(mock, 1, true, "tabs scenario single close")?;
        let records = disconnect_records(mock)?;
        check_single_close(&records, "conn-2", 0)?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        click(b, p, "#cn-tab-all")?;
        wait_cond(|| Ok(b.attr(p, "#cn-tab-all", "aria-pressed")?.as_deref() == Some("true")), "all pressed")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "#cn-tab-all span", "2")?;
        check(b.node(p, "#cn-body tr[data-id='conn-2'] [data-op='close']")? == 0, "closed row without close")?;
        click(b, p, "#cn-tab-all")?;
        b.wait(p, "#ui-menu #ui-choice-1")?;
        wait_text(b, p, "#ui-choice-1", "Closed")?;
        click(b, p, "#ui-choice-1")?;
        wait_text(b, p, "#cn-tab-all span", "1")?;
        check(text_of(b, p, "#cn-tab-all")?.starts_with("Closed"), "closed-only label")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        check(b.node(p, "#cn-list thead th[data-key='close']")? == 0, "close column hidden in closed-only")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["closed_only"] == true, format!("closed_only not stored: {cfg}"))?;

        b.reload(p)?;
        b.wait(p, "#app[data-running]:not([hidden])")?;
        b.wait(p, "#connection-status[data-phase=online]")?;
        wait_streams(mock)?;
        verify_restricted_n(b, p, 3)?;
        wait_cond(
            || Ok(b.attr(p, "html", "data-offline")?.as_deref() == Some("unavailable")),
            "restricted status after reload",
        )?;
        clear_requests(mock)?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_cond(|| Ok(b.attr(p, "[data-op=active]", "aria-pressed")?.as_deref() == Some("true")), "active tab after reload")?;
        wait_text(b, p, "#cn-tab-all", "Closed")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        click(b, p, "#cn-tab-all")?;
        wait_cond(|| Ok(b.attr(p, "#cn-tab-all", "aria-pressed")?.as_deref() == Some("true")), "closed choice after reload")?;
        b.wait(p, "#cn-list .cn-empty")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        Ok(Expected { methods: &[], documents: 3 })
    }));

    run("pause_resume_live_count", base_state(), None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "#ov-v0", "2")?;
        click(b, p, "[data-op=pause]")?;
        wait_cond(|| Ok(b.attr(p, "[data-op=pause]", "aria-label")?.as_deref() == Some("Resume")), "pause aria label")?;
        push_connection(mock, connection(
            "conn-pause", "paused.example.test", "rule-pause",
            "10.0.0.5:53000", "10.0.0.9:443", 5000, 9000, &["Proxy", "Node-A"],
        ))?;
        wait_text(b, p, "#ov-v0", "3")?;
        click(b, p, "#cn-scope")?;
        wait_cond(|| Ok(b.attr(p, "#cn-scope", "aria-pressed")?.as_deref() == Some("true")), "scope redraw")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-pause']")?;
        check(b.node(p, "#cn-body tr[data-id='conn-1']")? != 0, "conn-1 visible while paused")?;
        check(b.node(p, "#cn-body tr[data-id='conn-2']")? != 0, "conn-2 visible while paused")?;
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "[data-op=pause]")?;
        wait_cond(|| Ok(b.attr(p, "[data-op=pause]", "aria-label")?.as_deref() == Some("Pause")), "resume aria label")?;
        b.wait(p, "#cn-body tr[data-id='conn-pause']")?;
        wait_text(b, p, "[data-op=active] span", "3")?;
        wait_text(b, p, "#ov-v0", "3")?;
        Ok(Expected { methods: &[], documents: 2 })
    }));

    run("table_grouping", base_state(), None, Box::new(|b, p, _mock, origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "th[data-key='type'] [data-op='group-column']")?;
        b.wait(p, ".cn-group")?;
        wait_text_contains(b, p, ".cn-group", "mixed | tcp")?;
        wait_text_contains(b, p, ".cn-group", "2")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["groups"] == json!(["type"]), format!("group column not stored: {cfg}"))?;
        click(b, p, ".cn-group")?;
        wait_cond(|| Ok(b.attr(p, ".cn-group", "aria-expanded")?.as_deref() == Some("true")), "group expanded")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        click(b, p, ".cn-group")?;
        wait_cond(|| Ok(b.attr(p, ".cn-group", "aria-expanded")?.as_deref() == Some("false")), "group collapsed")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        Ok(Expected { methods: &[], documents: 2 })
    }));

    let dropped = b.dropped_events();
    let close_result = b.close();
    if dropped != 0 {
        failures.push(format!("dropped CDP events: {dropped}"));
    }
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("connections_list_and_filters: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn connections_disconnect() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, state: mock::State, viewport: Option<(u32, u32, bool)>,
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>>| {
        match run_case(&mut b, &site, state, viewport, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("single_disconnect_success", base_state(), None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#cn-body tr[data-id='conn-1'] [data-op='close']")?;
        wait_disconnects(mock, 1, true, "single close request")?;
        let records = disconnect_records(mock)?;
        check_single_close(&records, "conn-1", 0)?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.len() == 1 && state.connections[0].id == "conn-2", "only conn-2 remains active")?;
        check(state.closed.iter().any(|c| c.id == "conn-1"), "conn-1 moved to closed")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    run("single_disconnect_failure_notice", {
        let mut state = base_state();
        state.close = mock::Mode::Fail(9, "fixture".into());
        state
    }, None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#cn-body tr[data-id='conn-1'] [data-op='close']")?;
        wait_disconnects(mock, 1, true, "failed close request")?;
        let records = disconnect_records(mock)?;
        check_single_close(&records, "conn-1", 9)?;
        wait_text(b, p, "#ui-messages [data-key=close] span", "Some connections could not be closed")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "2")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.len() == 2, "both rows stay active after failed close")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    run("disconnect_all_unfiltered", base_state(), None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "[data-op=batch]")?;
        wait_disconnects(mock, 1, false, "close all request")?;
        let records = disconnect_records(mock)?;
        check(records.len() == 1, format!("expected one close-all request, got {records:?}"))?;
        let (method, id, authorized, status) = &records[0];
        check(
            method == "CloseAllConnections" && id.is_empty() && *authorized && *status == Some(0),
            format!("expected authorized CloseAllConnections status 0, got {records:?}"),
        )?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        b.wait(p, "#cn-list .cn-empty")?;
        wait_text(b, p, "[data-op=active] span", "0")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.is_empty() && state.closed.len() == 2, "both rows moved to closed")?;
        Ok(Expected { methods: &["CloseAllConnections"], documents: 2 })
    }));

    run("filtered_batch_search_partial", base_state(), None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        b.fill(p, "#cn-search", "example")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "1 / 2")?;
        click(b, p, "[data-op=batch]")?;
        wait_disconnects(mock, 1, true, "filtered search partial close request")?;
        let records = disconnect_records(mock)?;
        check_single_close(&records, "conn-1", 0)?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.len() == 1 && state.connections[0].id == "conn-2", "conn-2 survives filtered batch")?;
        drop(state);
        click(b, p, "[data-op=clear]")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    run("filtered_batch_search_matches_all", {
        let mut state = base_state();
        state.connections = vec![
            connection("shared-1", "alpha.shared.test", "rule-a", "10.0.0.5:41000", "10.0.0.1:443", 1000, 2000, &["Proxy","Node-A"]),
            connection("shared-2", "beta.shared.test", "rule-b", "10.0.0.6:42000", "10.0.0.2:443", 1000, 2000, &["Proxy","Node-B"]),
        ];
        state
    }, None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        b.fill(p, "#cn-search", "SHARED")?;
        b.wait(p, "#cn-body tr[data-id='shared-1']")?;
        b.wait(p, "#cn-body tr[data-id='shared-2']")?;
        click(b, p, "[data-op=batch]")?;
        wait_disconnects(mock, 2, true, "search-all close requests")?;
        let records = disconnect_records(mock)?;
        check_two_closes(&records, &["shared-1", "shared-2"])?;
        wait_absent(b, p, "#cn-body tr[data-id='shared-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='shared-2']")?;
        wait_text(b, p, "[data-op=active] span", "0")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.is_empty() && state.closed.len() == 2, "search-all closed both")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    run("filtered_batch_source_matches_all", {
        let mut state = base_state();
        state.connections = vec![
            connection("source-1", "source-a.example.test", "rule-a", "10.0.0.5:41000", "10.0.0.1:443", 1000, 2000, &["Proxy","Node-A"]),
            connection("source-2", "source-b.example.test", "rule-b", "10.0.0.5:42000", "10.0.0.2:443", 1000, 2000, &["Proxy","Node-B"]),
        ];
        state
    }, None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#cn-source-trigger")?;
        b.wait(p, "#ui-menu #ui-choice-1")?;
        wait_text(b, p, "#ui-choice-1", "10.0.0.5")?;
        click(b, p, "#ui-choice-1")?;
        wait_text(b, p, "#cn-source-trigger", "10.0.0.5")?;
        b.wait(p, "#cn-body tr[data-id='source-1']")?;
        b.wait(p, "#cn-body tr[data-id='source-2']")?;
        click(b, p, "[data-op=batch]")?;
        wait_disconnects(mock, 2, true, "source-all close requests")?;
        let records = disconnect_records(mock)?;
        check_two_closes(&records, &["source-1", "source-2"])?;
        wait_absent(b, p, "#cn-body tr[data-id='source-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='source-2']")?;
        wait_text(b, p, "[data-op=active] span", "0")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.is_empty() && state.closed.len() == 2, "source-all closed both")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    run("filtered_batch_inner_all", {
        let mut state = base_state();
        state.connections = vec![
            connection("inner-1", "inner-a.example.test", "rule-a", "", "10.0.0.1:443", 1000, 2000, &["Proxy","Node-A"]),
            connection("inner-2", "inner-b.example.test", "rule-b", "", "10.0.0.2:443", 1000, 2000, &["Proxy","Node-B"]),
        ];
        state
    }, None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#cn-source-trigger")?;
        b.wait(p, "#ui-menu #ui-choice-1")?;
        wait_text(b, p, "#ui-choice-1", "Inner")?;
        click(b, p, "#ui-choice-1")?;
        wait_text(b, p, "#cn-source-trigger", "Inner")?;
        b.wait(p, "#cn-body tr[data-id='inner-1']")?;
        b.wait(p, "#cn-body tr[data-id='inner-2']")?;
        click(b, p, "[data-op=batch]")?;
        wait_disconnects(mock, 2, true, "inner-all close requests")?;
        let records = disconnect_records(mock)?;
        check_two_closes(&records, &["inner-1", "inner-2"])?;
        wait_absent(b, p, "#cn-body tr[data-id='inner-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='inner-2']")?;
        wait_text(b, p, "[data-op=active] span", "0")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.is_empty() && state.closed.len() == 2, "inner-all closed both")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    run("filtered_batch_navigate_and_return", base_state(), None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        b.fill(p, "#cn-search", "example")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        click(b, p, "a[href='#/logs']")?;
        b.wait(p, "#logs #log-settings")?;
        click(b, p, "a[href='#/connections']")?;
        b.wait(p, "#cn-list #cn-body")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "1 / 2")?;
        click(b, p, "[data-op=batch]")?;
        wait_disconnects(mock, 1, true, "navigate-return close request")?;
        let records = disconnect_records(mock)?;
        check_single_close(&records, "conn-1", 0)?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(state.connections.len() == 1 && state.connections[0].id == "conn-2", "conn-2 survives after navigation")?;
        drop(state);
        click(b, p, "[data-op=clear]")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    run("long_list_scroll_disconnect", {
        let mut state = base_state();
        state.connections = (0..80).map(|i| {
            let id = format!("long-{i:02}");
            let domain = format!("long-{i:02}.example.test");
            connection(
                &id, &domain, "rule-long", "10.0.0.5:41000",
                &format!("10.0.0.{}:443", (i % 200) as u8 + 1),
                1000 + i as i64, 2000 + i as i64, &["Proxy", "Node-A"],
            )
        }).collect();
        state
    }, None, Box::new(|b, p, mock, _origin| {
        b.wait(p, "#cn-body tr[data-id='long-00']")?;
        wait_text(b, p, "[data-op=active] span", "80")?;
        let candidates = ["long-35", "long-40", "long-45", "long-50", "long-55", "long-60"];
        let first_visible = |b: &mut Browser, p: &Page| -> Result<Option<String>> {
            for id in candidates {
                if b.node(p, &format!("#cn-body tr[data-id='{id}']"))? != 0 {
                    return Ok(Some(id.to_string()));
                }
            }
            Ok(None)
        };
        let mut target = None;
        for _ in 0..4 {
            b.mouse(p, json!({
                "type": "mouseWheel", "x": 700.0, "y": 480.0,
                "deltaX": 0.0, "deltaY": 500.0,
            }))?;
            let found = wait_for(
                Duration::from_millis(700), Duration::from_millis(40),
                || Ok(first_visible(b, p)?.is_some()),
            ).is_ok();
            if found {
                target = first_visible(b, p)?;
                break;
            }
        }
        let target = target.ok_or_else(|| bad("could not scroll long list to rows 35-60"))?;
        wait_text(b, p, "[data-op=active] span", "80")?;
        click(b, p, &format!("#cn-body tr[data-id='{target}'] [data-op='close']"))?;
        wait_disconnects(mock, 1, true, "long-list close request")?;
        let records = disconnect_records(mock)?;
        check_single_close(&records, &target, 0)?;
        wait_absent(b, p, &format!("#cn-body tr[data-id='{target}']"))?;
        wait_text(b, p, "[data-op=active] span", "79")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        check(
            state.connections.len() == 79 && state.closed.iter().any(|c| c.id == target),
            format!("long-list expected 79 active and closed {target}, got {} active", state.connections.len()),
        )?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2 })
    }));

    let dropped = b.dropped_events();
    let close_result = b.close();
    if dropped != 0 {
        failures.push(format!("dropped CDP events: {dropped}"));
    }
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("connections_disconnect: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn connections_detail_settings_layout() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, state: mock::State, viewport: Option<(u32, u32, bool)>,
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>>| {
        match run_case(&mut b, &site, state, viewport, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("detail_tabs_internal_destination", {
        let mut state = base_state();
        state.connections = vec![connection(
            "conn-1", "example.com", "domain_suffix:example.com",
            "10.0.0.5:51001", "10.0.0.1:443", 10000, 20000, &["Node-A", "Proxy"],
        )];
        state
    }, None, Box::new(|b, p, _mock, _origin| {
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        click(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='host']")?;
        b.wait(p, "#cn-detail dialog[open]")?;
        wait_text(b, p, "#cn-detail-title", "Connection details")?;
        wait_text(b, p, "#cn-overview [data-detail='rule']", "domain_suffix:example.com")?;
        wait_text(b, p, "#cn-overview [data-detail='host']", "example.com:443")?;
        wait_text(b, p, "#cn-overview [data-detail='chains']", "Proxy → Node-A")?;
        click(b, p, "#cn-detail [data-op='raw']")?;
        b.wait(p, "#cn-raw:not([hidden])")?;
        check(b.node(p, "#cn-overview[hidden]")? != 0, "overview hidden on raw tab")?;
        let raw = text_of(b, p, "#cn-raw")?;
        check(raw.contains("daemon.Connection") && raw.contains("conn-1"), "raw JSON content")?;
        check(b.attr(p, "#cn-detail [data-op='raw']", "aria-selected")?.as_deref() == Some("true"), "raw tab selected")?;
        click(b, p, "#cn-detail [data-op='proxies']")?;
        b.wait(p, "#cn-proxies:not([hidden])")?;
        check(b.node(p, "#cn-raw[hidden]")? != 0, "raw hidden on proxies tab")?;
        b.wait(p, "#cn-proxies [data-group='Proxy']")?;
        let path = text_of(b, p, "#cn-proxies .px-path")?;
        check(path.contains("Proxy") && path.contains("Node-A"), format!("proxy path text: {path:?}"))?;
        click(b, p, "#cn-detail [data-op='dismiss']")?;
        wait_absent(b, p, "#cn-detail dialog[open]")?;
        Ok(Expected { methods: &[], documents: 2 })
    }));

    run("column_settings_and_quick_hide", base_state(), None, Box::new(|b, p, mock, origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#connections .cn-actions [data-op=settings]")?;
        b.wait(p, "#cn-dialog[open]")?;
        click(b, p, "#cn-fields [data-sort-list='columns'] [data-key='host'][data-op='remove-field']")?;
        b.wait(p, "#cn-fields [data-sort-list='available'] [data-key='host'][data-op='add-field']")?;
        let mut expected_columns: Vec<String> = BASE_COLUMNS.iter().filter(|c| **c != "host").map(|c| c.to_string()).collect();
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        let first: Vec<String> = cfg["columns"].as_array().cloned().unwrap_or_default()
            .iter().filter_map(|v| v.as_str().map(String::from)).collect();
        check(first == expected_columns, format!("columns after removal: {first:?}"))?;
        click(b, p, "#cn-fields [data-sort-list='available'] [data-key='host'][data-op='add-field']")?;
        b.wait(p, "#cn-fields [data-sort-list='columns'] [data-key='host'][data-op='remove-field']")?;
        expected_columns.push("host".into());
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        let second: Vec<String> = cfg["columns"].as_array().cloned().unwrap_or_default()
            .iter().filter_map(|v| v.as_str().map(String::from)).collect();
        check(second == expected_columns, format!("columns after re-adding host: {second:?}"))?;
        click(b, p, "#cn-dialog [data-close-dialog]")?;
        wait_absent(b, p, "#cn-dialog[open]")?;
        b.wait(p, "#cn-list thead th:last-child[data-key='host']")?;

        click(b, p, "#cn-quick")?;
        wait_cond(|| Ok(b.attr(p, "#cn-quick", "aria-pressed")?.as_deref() == Some("true")), "quick filter enabled")?;
        click(b, p, "#connections .cn-actions [data-op=settings]")?;
        b.wait(p, "#cn-dialog[open]")?;
        b.fill(p, "#cn-exclude", "api")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["quick"] == true && cfg["exclude"] == "api", format!("quick/exclude not saved: {cfg}"))?;
        click(b, p, "#cn-dialog [data-close-dialog]")?;
        wait_absent(b, p, "#cn-dialog[open]")?;

        b.reload(p)?;
        b.wait(p, "#app[data-running]:not([hidden])")?;
        b.wait(p, "#connection-status[data-phase=online]")?;
        wait_streams(mock)?;
        verify_restricted_n(b, p, 3)?;
        wait_cond(
            || Ok(b.attr(p, "html", "data-offline")?.as_deref() == Some("unavailable")),
            "restricted status after reload",
        )?;
        clear_requests(mock)?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        b.wait(p, "#cn-list thead th:last-child[data-key='host']")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["columns"] == json!(expected_columns), format!("columns not persisted: {cfg}"))?;
        check(cfg["quick"] == true && cfg["exclude"] == "api", format!("quick settings not persisted: {cfg}"))?;
        Ok(Expected { methods: &[], documents: 3 })
    }));

    run("responsive_card_layout", base_state(), Some((390, 844, true)), Box::new(|b, p, mock, _origin| {
        b.wait(p, "#connections[data-layout=card]")?;
        check(b.node(p, "#cn-list table")? == 0, "card mode has no table")?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='host']")?;
        check(text_of(b, p, ".cn-row[data-id='conn-1'] [data-col='host']")? == "example.com:443", "card host field")?;
        check(text_of(b, p, ".cn-row[data-id='conn-1'] [data-col='chains']")? == "Node-A → Proxy", "card chains field")?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='download']")?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='dl']")?;
        b.reload(p)?;
        b.wait(p, "#app[data-running]:not([hidden])")?;
        b.wait(p, "#connection-status[data-phase=online]")?;
        wait_streams(mock)?;
        verify_restricted_n(b, p, 3)?;
        wait_cond(
            || Ok(b.attr(p, "html", "data-offline")?.as_deref() == Some("unavailable")),
            "restricted status after card reload",
        )?;
        clear_requests(mock)?;
        b.wait(p, "#connections[data-layout=card]")?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='host']")?;
        check(text_of(b, p, ".cn-row[data-id='conn-1'] [data-col='host']")? == "example.com:443", "card host after reload")?;
        Ok(Expected { methods: &[], documents: 3 })
    }));

    let dropped = b.dropped_events();
    let close_result = b.close();
    if dropped != 0 {
        failures.push(format!("dropped CDP events: {dropped}"));
    }
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("connections_detail_settings_layout: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}
