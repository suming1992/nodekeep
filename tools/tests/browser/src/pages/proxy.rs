//! Daily proxy-page browser checks on a restricted loopback HTTP origin.

use super::common::*;
use super::super::package;
use crate::{bad, json, mock, wire, Browser, Page, Result};
use prost::Message;
use std::sync::Arc;

const AUTO_OFF: &[(&str, &str)] = &[
    ("nodekeep-rust-b/proxies-v1/automatic-disconnection", "false"),
];
const NO_EXTRA: &[(&str, &str)] = &[];

#[derive(Clone, Debug, PartialEq, Eq)]
struct SeenRequest {
    method: String,
    key: String,
    authorized: bool,
    status: Option<u16>,
}

fn request_rows(mock: &mock::Mock) -> Result<Vec<SeenRequest>> {
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    let mut rows = Vec::new();
    for r in &state.requests {
        let key = match r.method.as_str() {
            "SelectOutbound" => {
                let q = wire::SelectOutbound::decode(r.payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode SelectOutbound payload: {e}")))?;
                format!("{}→{}", q.group, q.outbound)
            }
            "URLTest" => {
                let q = wire::UrlTest::decode(r.payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode URLTest payload: {e}")))?;
                q.outbound
            }
            "CloseConnection" => {
                let q = wire::CloseConnectionRequest::decode(r.payload.as_slice())
                    .map_err(|e| bad(&format!("cannot decode CloseConnection payload: {e}")))?;
                q.id
            }
            "CloseAllConnections" => String::new(),
            _ => String::new(),
        };
        rows.push(SeenRequest {
            method: r.method.clone(),
            key,
            authorized: r.authorized,
            status: r.status,
        });
    }
    Ok(rows)
}

fn wait_mock(mock: &mock::Mock, what: &str, mut ready: impl FnMut(&[SeenRequest]) -> bool) -> Result<()> {
    wait_cond(
        || {
            let rows = request_rows(mock)?;
            let ok = ready(&rows);
            Ok((ok, format!("requests={rows:?}")))
        },
        what,
    )
}

fn active_ids(mock: &mock::Mock) -> Result<Vec<String>> {
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    Ok(state.connections.iter().map(|c| c.id.clone()).collect())
}

fn closed_ids(mock: &mock::Mock) -> Result<Vec<String>> {
    let state = mock.state.lock().map_err(|_| state_poisoned())?;
    Ok(state.closed.iter().map(|c| c.id.clone()).collect())
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

fn proxy_state() -> mock::State {
    let mut state = mock::State::default();
    state.token = Some(SYNTHETIC_SECRET.into());
    state
}

fn switch_state() -> mock::State {
    let mut state = proxy_state();
    state.connections = vec![
        connection(
            "switch-keep", "keep.example.test", "rule-keep",
            "10.0.0.5:41000", "10.0.0.1:443", 1000, 2000, &["Auto", "Node-A"],
        ),
        connection(
            "switch-a", "a.example.test", "rule-a",
            "10.0.0.6:42000", "10.0.0.2:443", 1000, 2000, &["Proxy", "Node-A"],
        ),
        connection(
            "switch-b", "b.example.test", "rule-b",
            "10.0.0.7:43000", "10.0.0.3:443", 1000, 2000, &["Proxy", "Node-B"],
        ),
    ];
    state
}

fn auto_state() -> mock::State {
    let mut state = proxy_state();
    let mut empty = connection(
        "ad-proxy-empty", "ad-empty.example.test", "rule-empty",
        "10.0.0.13:41000", "10.0.0.13:443", 1000, 2000, &[],
    );
    empty.outbound = "Proxy".into();
    empty.chain_list.clear();
    state.connections = vec![
        connection(
            "ad-proxy-a", "ad-a.example.test", "rule-a",
            "10.0.0.5:41000", "10.0.0.1:443", 1000, 2000, &["Proxy", "Node-A"],
        ),
        connection(
            "ad-proxy-b", "ad-b.example.test", "rule-b",
            "10.0.0.6:42000", "10.0.0.2:443", 1000, 2000, &["Proxy", "Node-B"],
        ),
        empty,
        connection(
            "ad-nested", "ad-nested.example.test", "rule-nested",
            "10.0.0.7:43000", "10.0.0.3:443", 1000, 2000, &["Auto", "Proxy", "Node-A"],
        ),
        connection(
            "ad-other-group", "ad-other.example.test", "rule-other",
            "10.0.0.8:44000", "10.0.0.4:443", 1000, 2000, &["Auto", "Node-A"],
        ),
        connection(
            "ad-unrelated", "ad-direct.example.test", "rule-direct",
            "10.0.0.9:45000", "10.0.0.5:443", 1000, 2000, &["DIRECT"],
        ),
        connection(
            "ad-similar", "ad-similar.example.test", "rule-similar",
            "10.0.0.10:46000", "10.0.0.6:443", 1000, 2000, &["Proxy2", "Node-A"],
        ),
        connection(
            "ad-closed", "ad-closed.example.test", "rule-closed",
            "10.0.0.11:47000", "10.0.0.7:443", 1000, 2000, &["Proxy", "Node-A"],
        ),
    ];
    state
}

fn paused_state() -> mock::State {
    let mut state = proxy_state();
    state.connections = vec![
        connection(
            "pause-proxy-old", "old-proxy.example.test", "rule-old-proxy",
            "10.0.0.5:41000", "10.0.0.1:443", 1000, 2000, &["Proxy", "Node-A"],
        ),
        connection(
            "pause-other-old", "old-other.example.test", "rule-old-other",
            "10.0.0.6:42000", "10.0.0.2:443", 1000, 2000, &["Auto", "Node-A"],
        ),
        connection(
            "pause-to-close", "to-close.example.test", "rule-close",
            "10.0.0.7:43000", "10.0.0.3:443", 1000, 2000, &["Proxy", "Node-B"],
        ),
    ];
    state
}

fn paused_speed_state() -> mock::State {
    let mut state = proxy_state();
    state.connections = vec![
        connection(
            "pause-speed-a", "speed-a.example.test", "rule-speed-a",
            "10.0.0.11:46000", "10.0.0.6:443", 1000, 2000, &["Proxy", "Node-A"],
        ),
    ];
    state
}

fn hide_state() -> mock::State {
    let mut state = proxy_state();
    for item in &mut state.outbounds.items {
        if item.tag == "Node-B" {
            item.delay = 0;
            item.time = 0;
        }
    }
    for group in &mut state.groups.groups {
        for item in &mut group.items {
            if item.tag == "Node-B" {
                item.delay = 0;
                item.time = 0;
            }
        }
    }
    state
}

fn card(group: &str) -> String {
    format!("#px-list .px-card[data-group='{group}']")
}

fn title(group: &str) -> String {
    format!("{} .px-title", card(group))
}

fn node(group: &str, node: &str) -> String {
    format!("{} .px-node[data-node='{node}']", card(group))
}

fn node_name(group: &str, node_name: &str) -> String {
    format!("{} .px-name", node(group, node_name))
}

fn node_pill(group: &str, node_name: &str) -> String {
    format!("{} button.px-pill[data-p='single']", node(group, node_name))
}

fn group_pill(group: &str) -> String {
    format!("{} .px-head button.px-pill[data-p='test']", card(group))
}

fn group_now(group: &str) -> String {
    format!("{} .px-now", card(group))
}

fn expand_group(b: &mut Browser, p: &Page, group: &str) -> Result<()> {
    click_clear(b, p, &title(group), None, false)?;
    wait_attr(b, p, &title(group), "aria-expanded", "true")?;
    wait_selector(b, p, &format!("{} .px-body .px-node[data-node='Node-A']", card(group)))?;
    Ok(())
}

fn set_select(mock: &mock::Mock, mode: mock::Mode) -> Result<()> {
    mock.state.lock().map_err(|_| state_poisoned())?.select = mode;
    Ok(())
}

fn set_url_test(mock: &mock::Mock, mode: mock::Mode) -> Result<()> {
    mock.state.lock().map_err(|_| state_poisoned())?.url_test = mode;
    Ok(())
}

fn set_url_delay(mock: &mock::Mock, delay: i32) -> Result<()> {
    mock.state.lock().map_err(|_| state_poisoned())?.url_delay = delay;
    Ok(())
}

fn expect_calls(
    methods: &'static [&'static str],
    calls: Vec<ExpectedCall>,
    browser: bool,
) -> Expected {
    Expected {
        methods,
        documents: 2,
        disconnects: ExpectedDisconnects::Calls { calls, browser },
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn proxy_switch_and_disconnect() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, state: mock::State, extra: &'static [(&'static str, &'static str)],
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>>| {
        match run_proxy_case(&mut b, &site, state, None, extra, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("switch_selects_node", proxy_state(), NO_EXTRA, Box::new(|b, p, mock, origin| {
        wait_text(b, p, "#ov-v0", "2")?;
        click_clear(b, p, "#px-tools [data-open-dialog='px-settings']", None, false)?;
        wait_selector(b, p, "#px-settings[open]")?;
        wait_selector(b, p, "#px-settings [data-opt='automatic-disconnection'][checked]")?;
        click_clear(b, p, "#px-settings [data-opt='automatic-disconnection']", Some("#px-settings"), false)?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/automatic-disconnection", "false")?;
        click_clear(b, p, "#px-settings [data-close-dialog]", Some("#px-settings"), false)?;
        wait_absent(b, p, "#px-settings[open]")?;
        expand_group(b, p, "Proxy")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        let hold = mock.hold("SelectOutbound");
        click_clear(b, p, &node_name("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "SelectOutbound in flight", |rows| {
            rows.len() == 1
                && rows[0].method == "SelectOutbound"
                && rows[0].key == "Proxy→Node-B"
                && rows[0].authorized
                && rows[0].status.is_none()
        })?;
        wait_selector(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-busy", "true")?;
        wait_text_contains(b, p, &node("Proxy", "Node-B"), "Switching…")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-A")?;
        hold.release();
        wait_mock(mock, "SelectOutbound completed", |rows| {
            rows.len() == 1
                && rows[0].method == "SelectOutbound"
                && rows[0].key == "Proxy→Node-B"
                && rows[0].authorized
                && rows[0].status == Some(0)
        })?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-B")?;
        wait_absent(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-busy", "false")?;
        let active = active_ids(mock)?;
        check(active.len() == 2, format!("switch with auto off must keep 2 connections, got {active:?}"))?;
        Ok(expect_calls(
            &["SelectOutbound"],
            vec![ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 0 }],
            true,
        ))
    }));

    run("switch_failure_notice_and_retry", switch_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "#ov-v0", "3")?;
        expand_group(b, p, "Proxy")?;
        set_select(mock, mock::Mode::Fail(9, "fixture".into()))?;
        click_clear(b, p, &node_name("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "failed SelectOutbound", |rows| {
            rows.len() == 1
                && rows[0].method == "SelectOutbound"
                && rows[0].key == "Proxy→Node-B"
                && rows[0].authorized
                && rows[0].status == Some(9)
        })?;
        wait_notice(
            b, p, "selection",
            &["Selection failed: Proxy → Node-B", "SelectOutbound: fixture"],
            "failure",
        )?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-A")?;
        wait_absent(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        check_writes_both_sides(b, p, mock, "A2 after failed switch")?;
        check(
            sorted(active_ids(mock)?) == vec!["switch-a", "switch-b", "switch-keep"],
            format!("connections changed after failed switch: active={:?}, closed={:?}", active_ids(mock)?, closed_ids(mock)?),
        )?;
        check(closed_ids(mock)?.is_empty(), format!("closed changed after failed switch: {:?}", closed_ids(mock)?))?;
        wait_text(b, p, "#ov-v0", "3")?;
        set_select(mock, mock::Mode::Confirm)?;
        click_clear(b, p, &node_name("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "retry SelectOutbound and disconnects", |rows| {
            let selects: Vec<_> = rows.iter().filter(|r| r.method == "SelectOutbound").collect();
            let closes: Vec<_> = rows.iter().filter(|r| r.method == "CloseConnection").collect();
            selects.len() == 2
                && selects.iter().any(|r| r.status == Some(9))
                && selects.iter().any(|r| r.status == Some(0))
                && selects.iter().all(|r| r.key == "Proxy→Node-B" && r.authorized)
                && closes.len() == 2
                && closes.iter().all(|r| r.authorized && r.status == Some(0))
                && closes.iter().all(|r| ["switch-a", "switch-b"].contains(&r.key.as_str()))
        })?;
        wait_text(b, p, "#ov-v0", "1")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "false")?;
        wait_absent(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        check(active_ids(mock)? == vec!["switch-keep"], format!("wrong active connections after retry: {:?}", active_ids(mock)?))?;
        check(
            sorted(closed_ids(mock)?) == vec!["switch-a", "switch-b"],
            format!("wrong closed connections after retry: {:?}", closed_ids(mock)?),
        )?;
        Ok(expect_calls(
            &["SelectOutbound", "CloseConnection"],
            vec![
                ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 9 },
                ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 0 },
                ExpectedCall::Close { id: "switch-a", status: 0 },
                ExpectedCall::Close { id: "switch-b", status: 0 },
            ],
            true,
        ))
    }));

    run("switch_unconfirmed_notice_and_retry", switch_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "#ov-v0", "3")?;
        expand_group(b, p, "Proxy")?;
        set_select(mock, mock::Mode::Unconfirmed)?;
        click_clear(b, p, &node_name("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "unconfirmed SelectOutbound returned status 0", |rows| {
            rows.len() == 1
                && rows[0].method == "SelectOutbound"
                && rows[0].key == "Proxy→Node-B"
                && rows[0].authorized
                && rows[0].status == Some(0)
        })?;
        wait_selector(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-busy", "true")?;
        wait_text_contains(b, p, &node("Proxy", "Node-B"), "Switching…")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-A")?;
        wait_notice(
            b, p, "selection",
            &["Selection failed: Proxy → Node-B", "SelectOutbound: Selection not confirmed"],
            "failure",
        )?;
        wait_absent(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-busy", "false")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-A")?;
        check_writes_both_sides(b, p, mock, "A3 after unconfirmed switch")?;
        check(
            sorted(active_ids(mock)?) == vec!["switch-a", "switch-b", "switch-keep"],
            format!("connections changed after unconfirmed switch: active={:?}, closed={:?}", active_ids(mock)?, closed_ids(mock)?),
        )?;
        check(closed_ids(mock)?.is_empty(), format!("closed changed after unconfirmed switch: {:?}", closed_ids(mock)?))?;
        wait_text(b, p, "#ov-v0", "3")?;
        set_select(mock, mock::Mode::Confirm)?;
        click_clear(b, p, &node_name("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "retry after unconfirmed and disconnects", |rows| {
            let selects: Vec<_> = rows.iter().filter(|r| r.method == "SelectOutbound").collect();
            let closes: Vec<_> = rows.iter().filter(|r| r.method == "CloseConnection").collect();
            selects.len() == 2
                && selects.iter().all(|r| r.key == "Proxy→Node-B" && r.authorized && r.status == Some(0))
                && closes.len() == 2
                && closes.iter().all(|r| r.authorized && r.status == Some(0))
                && closes.iter().all(|r| ["switch-a", "switch-b"].contains(&r.key.as_str()))
        })?;
        wait_text(b, p, "#ov-v0", "1")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "false")?;
        wait_absent(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        check(active_ids(mock)? == vec!["switch-keep"], format!("wrong active connections after retry: {:?}", active_ids(mock)?))?;
        check(
            sorted(closed_ids(mock)?) == vec!["switch-a", "switch-b"],
            format!("wrong closed connections after retry: {:?}", closed_ids(mock)?),
        )?;
        Ok(expect_calls(
            &["SelectOutbound", "CloseConnection"],
            vec![
                ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 0 },
                ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 0 },
                ExpectedCall::Close { id: "switch-a", status: 0 },
                ExpectedCall::Close { id: "switch-b", status: 0 },
            ],
            true,
        ))
    }));

    run("auto_disconnect_only_matching_group_connections", auto_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "#ov-v0", "8")?;
        {
            let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
            check(state.disconnect("ad-closed"), "mock disconnect ad-closed returned false")?;
        }
        wait_text(b, p, "#ov-v0", "7")?;
        expand_group(b, p, "Proxy")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        click_clear(b, p, &node_name("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "SelectOutbound and four matching disconnects", |rows| {
            let selects: Vec<_> = rows.iter().filter(|r| r.method == "SelectOutbound").collect();
            let closes: Vec<_> = rows.iter().filter(|r| r.method == "CloseConnection").collect();
            selects.len() == 1
                && selects[0].key == "Proxy→Node-B"
                && selects[0].authorized
                && selects[0].status == Some(0)
                && closes.len() == 4
                && closes.iter().all(|r| r.authorized && r.status == Some(0))
                && sorted(closes.iter().map(|r| r.key.clone()).collect())
                    == vec!["ad-nested", "ad-proxy-a", "ad-proxy-b", "ad-proxy-empty"]
        })?;
        wait_text(b, p, "#ov-v0", "3")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-B")?;
        check(
            sorted(active_ids(mock)?) == vec!["ad-other-group", "ad-similar", "ad-unrelated"],
            format!("wrong active connections after auto disconnect: {:?}", active_ids(mock)?),
        )?;
        check(
            sorted(closed_ids(mock)?) == vec!["ad-closed", "ad-nested", "ad-proxy-a", "ad-proxy-b", "ad-proxy-empty"],
            format!("wrong closed connections after auto disconnect: {:?}", closed_ids(mock)?),
        )?;
        check(
            !closed_ids(mock)?.iter().any(|id| id == "ad-other-group" || id == "ad-unrelated" || id == "ad-similar"),
            format!("unrelated connection disconnected: {:?}", closed_ids(mock)?),
        )?;
        Ok(expect_calls(
            &["SelectOutbound", "CloseConnection"],
            vec![
                ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 0 },
                ExpectedCall::Close { id: "ad-proxy-a", status: 0 },
                ExpectedCall::Close { id: "ad-proxy-b", status: 0 },
                ExpectedCall::Close { id: "ad-proxy-empty", status: 0 },
                ExpectedCall::Close { id: "ad-nested", status: 0 },
            ],
            true,
        ))
    }));

    run("server_push_group_and_node_update", proxy_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        wait_text_contains(b, p, &group_now("Proxy"), "Node-A")?;
        expand_group(b, p, "Proxy")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        {
            let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
            let group = state.groups.groups.iter_mut().find(|g| g.tag == "Proxy")
                .ok_or_else(|| bad("missing Proxy group in mock state"))?;
            group.selected = "Node-B".into();
            let item = state.outbounds.items.iter_mut().find(|i| i.tag == "Node-B")
                .ok_or_else(|| bad("missing Node-B outbound in mock state"))?;
            item.delay = 777;
            item.time = 1_900_000_000;
            state.broadcast("SubscribeGroups");
            state.broadcast("SubscribeOutbounds");
        }
        wait_text_contains(b, p, &group_now("Proxy"), "Node-B")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "false")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "777")?;
        Ok(expect_calls(&[], vec![], false))
    }));

    let close_result = b.close();
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("proxy_switch_and_disconnect: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn proxy_speed_tests() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, state: mock::State, extra: &'static [(&'static str, &'static str)],
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>>| {
        match run_proxy_case(&mut b, &site, state, None, extra, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("speed_test_single_and_groups_success", proxy_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        expand_group(b, p, "Proxy")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "55")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "142")?;
        click_clear(b, p, &node_pill("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "single URLTest Node-B", |rows| {
            rows.len() == 1
                && rows[0].method == "URLTest"
                && rows[0].key == "Node-B"
                && rows[0].authorized
                && rows[0].status == Some(0)
        })?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "321")?;
        click_clear(b, p, &group_pill("Proxy"), None, false)?;
        wait_mock(mock, "Proxy group URLTest fanout", |rows| {
            let tests: Vec<_> = rows.iter().filter(|r| r.method == "URLTest").collect();
            let mut keys: Vec<&str> = tests.iter().map(|r| r.key.as_str()).collect();
            keys.sort_unstable();
            rows.len() == 3
                && keys == ["Node-A", "Node-B", "Node-B"]
                && tests.iter().all(|r| r.authorized && r.status == Some(0))
        })?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "321")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "321")?;
        wait_notice(
            b, p, "Group(\"Proxy\")",
            &["Proxy", "Test complete: 2 succeeded, 0 failed"],
            "ok",
        )?;
        click_clear(b, p, &group_pill("Auto"), None, false)?;
        wait_mock(mock, "Auto native URLTest", |rows| {
            let tests: Vec<_> = rows.iter().filter(|r| r.method == "URLTest").collect();
            let mut keys: Vec<&str> = tests.iter().map(|r| r.key.as_str()).collect();
            keys.sort_unstable();
            rows.len() == 4
                && keys == ["Auto", "Node-A", "Node-B", "Node-B"]
                && tests.iter().all(|r| r.authorized && r.status == Some(0))
        })?;
        wait_notice(
            b, p, "Group(\"Auto\")",
            &["Auto", "Test complete: 2 succeeded, 0 failed"],
            "ok",
        )?;
        wait_text_contains(b, p, &group_pill("Auto"), "321")?;
        Ok(expect_calls(
            &["URLTest"],
            vec![
                ExpectedCall::UrlTest { outbound: "Node-B", status: 0 },
                ExpectedCall::UrlTest { outbound: "Node-A", status: 0 },
                ExpectedCall::UrlTest { outbound: "Node-B", status: 0 },
                ExpectedCall::UrlTest { outbound: "Auto", status: 0 },
            ],
            false,
        ))
    }));

    run("speed_test_all_success_button_state", proxy_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        expand_group(b, p, "Proxy")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "55")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "142")?;
        wait_selector(b, p, "#px-tools [data-p='all']:not([disabled])")?;
        let hold = mock.hold("URLTest");
        click_clear(b, p, "#px-tools [data-p='all']", None, false)?;
        wait_selector(b, p, "#px-tools [data-p='all'][disabled] .ui-spin")?;
        wait_mock(mock, "two in-flight URLTest requests", |rows| {
            let tests: Vec<_> = rows.iter().filter(|r| r.method == "URLTest").collect();
            let mut keys: Vec<&str> = tests.iter().map(|r| r.key.as_str()).collect();
            keys.sort_unstable();
            tests.len() == 2
                && keys == ["Node-A", "Node-B"]
                && tests.iter().all(|r| r.authorized && r.status.is_none())
        })?;
        wait_selector(b, p, "#px-tools [data-p='all'][disabled] .ui-spin")?;
        hold.release();
        wait_mock(mock, "both URLTest completed", |rows| {
            let tests: Vec<_> = rows.iter().filter(|r| r.method == "URLTest").collect();
            let mut keys: Vec<&str> = tests.iter().map(|r| r.key.as_str()).collect();
            keys.sort_unstable();
            tests.len() == 2
                && keys == ["Node-A", "Node-B"]
                && tests.iter().all(|r| r.authorized && r.status == Some(0))
        })?;
        wait_notice(
            b, p, "All",
            &["All", "Test complete: 2 succeeded, 0 failed"],
            "ok",
        )?;
        wait_selector(b, p, "#px-tools [data-p='all']:not([disabled])")?;
        wait_absent(b, p, "#px-tools [data-p='all'] .ui-spin")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "321")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "321")?;
        Ok(expect_calls(
            &["URLTest"],
            vec![
                ExpectedCall::UrlTest { outbound: "Node-A", status: 0 },
                ExpectedCall::UrlTest { outbound: "Node-B", status: 0 },
            ],
            false,
        ))
    }));

    run("speed_test_failure_notices", proxy_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        expand_group(b, p, "Proxy")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "55")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "142")?;
        set_url_test(mock, mock::Mode::Fail(7, "fixture".into()))?;
        click_clear(b, p, &node_pill("Proxy", "Node-A"), None, false)?;
        wait_mock(mock, "failed URLTest Node-A", |rows| {
            rows.len() == 1
                && rows[0].method == "URLTest"
                && rows[0].key == "Node-A"
                && rows[0].authorized
                && rows[0].status == Some(7)
        })?;
        wait_notice(b, p, "Node(\"Proxy\", \"Node-A\")", &["Node-A", "Test timed out"], "failure")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "55")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "142")?;
        click_clear(b, p, &group_pill("Auto"), None, false)?;
        wait_mock(mock, "failed URLTest Auto", |rows| {
            rows.len() == 2
                && rows.iter().any(|r| r.method == "URLTest" && r.key == "Node-A" && r.status == Some(7) && r.authorized)
                && rows.iter().any(|r| r.method == "URLTest" && r.key == "Auto" && r.status == Some(7) && r.authorized)
        })?;
        wait_notice(b, p, "Group(\"Auto\")", &["Auto", "Test failed"], "failure")?;
        wait_text_contains(b, p, &group_pill("Auto"), "55")?;
        Ok(expect_calls(
            &["URLTest"],
            vec![
                ExpectedCall::UrlTest { outbound: "Node-A", status: 7 },
                ExpectedCall::UrlTest { outbound: "Auto", status: 7 },
            ],
            false,
        ))
    }));

    run("speed_test_all_failure_button_state", proxy_state(), NO_EXTRA, Box::new(|b, p, mock, _origin| {
        expand_group(b, p, "Proxy")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "55")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "142")?;
        set_url_test(mock, mock::Mode::Fail(7, "fixture".into()))?;
        wait_selector(b, p, "#px-tools [data-p='all']:not([disabled])")?;
        let hold = mock.hold("URLTest");
        click_clear(b, p, "#px-tools [data-p='all']", None, false)?;
        wait_selector(b, p, "#px-tools [data-p='all'][disabled] .ui-spin")?;
        wait_mock(mock, "two in-flight failing URLTest requests", |rows| {
            let tests: Vec<_> = rows.iter().filter(|r| r.method == "URLTest").collect();
            let mut keys: Vec<&str> = tests.iter().map(|r| r.key.as_str()).collect();
            keys.sort_unstable();
            tests.len() == 2
                && keys == ["Node-A", "Node-B"]
                && tests.iter().all(|r| r.authorized && r.status.is_none())
        })?;
        wait_selector(b, p, "#px-tools [data-p='all'][disabled] .ui-spin")?;
        hold.release();
        wait_mock(mock, "both failing URLTest completed", |rows| {
            let tests: Vec<_> = rows.iter().filter(|r| r.method == "URLTest").collect();
            let mut keys: Vec<&str> = tests.iter().map(|r| r.key.as_str()).collect();
            keys.sort_unstable();
            tests.len() == 2
                && keys == ["Node-A", "Node-B"]
                && tests.iter().all(|r| r.authorized && r.status == Some(7))
        })?;
        wait_notice(
            b, p, "All",
            &["All", "Test complete: 0 succeeded, 2 failed"],
            "warn",
        )?;
        wait_selector(b, p, "#px-tools [data-p='all']:not([disabled])")?;
        wait_absent(b, p, "#px-tools [data-p='all'] .ui-spin")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "55")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "142")?;
        Ok(expect_calls(
            &["URLTest"],
            vec![
                ExpectedCall::UrlTest { outbound: "Node-A", status: 7 },
                ExpectedCall::UrlTest { outbound: "Node-B", status: 7 },
            ],
            false,
        ))
    }));

    let close_result = b.close();
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("proxy_speed_tests: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn proxy_layout_search_mobile_and_options() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, state: mock::State, viewport: Option<(u32, u32, bool)>,
        extra: &'static [(&'static str, &'static str)],
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, &str) -> Result<Expected>>| {
        match run_proxy_case(&mut b, &site, state, viewport, extra, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("expand_collapse_reload_persistence", proxy_state(), None, NO_EXTRA, Box::new(|b, p, mock, origin| {
        wait_selector(b, p, &card("Proxy"))?;
        wait_attr(b, p, &title("Proxy"), "aria-expanded", "false")?;
        wait_absent(b, p, &format!("{} .px-body", card("Proxy")))?;
        click_clear(b, p, &title("Proxy"), None, false)?;
        wait_attr(b, p, &title("Proxy"), "aria-expanded", "true")?;
        wait_selector(b, p, &node("Proxy", "Node-A"))?;
        wait_stored_json(b, p, origin, "nodekeep-rust-b/proxies-v1/cache/collapse-group-map", &json!({"Proxy": true}))?;
        click_clear(b, p, &title("Proxy"), None, false)?;
        wait_attr(b, p, &title("Proxy"), "aria-expanded", "false")?;
        wait_absent(b, p, &format!("{} .px-body", card("Proxy")))?;
        wait_stored_json(b, p, origin, "nodekeep-rust-b/proxies-v1/cache/collapse-group-map", &json!({"Proxy": false}))?;
        wait_attr(b, p, "#px-tools [data-p='toggle']", "aria-label", "Expand all")?;
        click_clear(b, p, "#px-tools [data-p='toggle']", None, false)?;
        wait_attr(b, p, "#px-tools [data-p='toggle']", "aria-label", "Collapse all")?;
        wait_selector(b, p, &format!("{} .px-body", card("Proxy")))?;
        wait_selector(b, p, &format!("{} .px-body", card("Auto")))?;
        wait_stored_json(b, p, origin, "nodekeep-rust-b/proxies-v1/cache/collapse-group-map", &json!({"Proxy": true, "Auto": true}))?;
        click_clear(b, p, "#px-tools [data-p='toggle']", None, false)?;
        wait_attr(b, p, "#px-tools [data-p='toggle']", "aria-label", "Expand all")?;
        wait_absent(b, p, &format!("{} .px-body", card("Proxy")))?;
        wait_absent(b, p, &format!("{} .px-body", card("Auto")))?;
        wait_stored_json(b, p, origin, "nodekeep-rust-b/proxies-v1/cache/collapse-group-map", &json!({"Proxy": false, "Auto": false}))?;
        click_clear(b, p, &title("Proxy"), None, false)?;
        wait_attr(b, p, &title("Proxy"), "aria-expanded", "true")?;
        wait_stored_json(b, p, origin, "nodekeep-rust-b/proxies-v1/cache/collapse-group-map", &json!({"Proxy": true, "Auto": false}))?;
        b.reload(&p)?;
        await_reload(b, &p, mock, 3)?;
        wait_attr(b, p, &title("Proxy"), "aria-expanded", "true")?;
        wait_attr(b, p, &title("Auto"), "aria-expanded", "false")?;
        wait_selector(b, p, &node("Proxy", "Node-A"))?;
        wait_absent(b, p, &format!("{} .px-body", card("Auto")))?;
        wait_stored_json(b, p, origin, "nodekeep-rust-b/proxies-v1/cache/collapse-group-map", &json!({"Proxy": true, "Auto": false}))?;
        Ok(Expected {
            methods: &[],
            documents: 3,
            disconnects: ExpectedDisconnects::Calls { calls: vec![], browser: false },
        })
    }));

    run("search_mode_and_clear", proxy_state(), None, NO_EXTRA, Box::new(|b, p, _mock, origin| {
        wait_selector(b, p, &card("Proxy"))?;
        wait_selector(b, p, &card("Auto"))?;
        b.fill(p, "#px-q", "PROXY")?;
        wait_selector(b, p, &card("Proxy"))?;
        wait_absent(b, p, &card("Auto"))?;
        b.fill(p, "#px-q", "no-such-group")?;
        wait_absent(b, p, &card("Proxy"))?;
        wait_absent(b, p, &card("Auto"))?;
        wait_text(b, p, "#px-list .px-empty", "No matching groups")?;
        click_clear(b, p, "#px-tools [data-p='clear']", None, false)?;
        wait_selector(b, p, &card("Proxy"))?;
        wait_selector(b, p, &card("Auto"))?;
        wait_absent(b, p, "#px-list .px-empty")?;
        b.fill(p, "#px-q", "Node-B")?;
        wait_absent(b, p, &card("Proxy"))?;
        wait_absent(b, p, &card("Auto"))?;
        wait_text(b, p, "#px-list .px-empty", "No matching groups")?;
        click_clear(b, p, "#px-tools [data-p='clear']", None, false)?;
        wait_selector(b, p, &card("Proxy"))?;
        wait_selector(b, p, &card("Auto"))?;
        click_clear(b, p, "#px-tools [data-p='mode']", None, false)?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/proxy-search-mode", "global")?;
        wait_attr(b, p, "#px-q", "placeholder", "Search nodes | Regex")?;
        wait_attr(b, p, "#px-tools [data-p='mode']", "title", "Node search")?;
        b.fill(p, "#px-q", "Node-B")?;
        wait_selector(b, p, &card("Proxy"))?;
        wait_selector(b, p, &card("Auto"))?;
        wait_selector(b, p, &format!("{} .px-dots i[data-node='Node-B']", card("Proxy")))?;
        wait_selector(b, p, &format!("{} .px-dots i[data-node='Node-B']", card("Auto")))?;
        wait_absent(b, p, "#px-list .px-card .px-dots i[data-node='Node-A']")?;
        b.fill(p, "#px-q", "no-such-node")?;
        wait_absent(b, p, &card("Proxy"))?;
        wait_absent(b, p, &card("Auto"))?;
        wait_text(b, p, "#px-list .px-empty", "No matching groups")?;
        click_clear(b, p, "#px-tools [data-p='clear']", None, false)?;
        wait_selector(b, p, &card("Proxy"))?;
        wait_selector(b, p, &card("Auto"))?;
        wait_selector(b, p, &format!("{} .px-dots i[data-node='Node-A']", card("Proxy")))?;
        click_clear(b, p, "#px-tools [data-p='mode']", None, false)?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/proxy-search-mode", "group")?;
        wait_attr(b, p, "#px-q", "placeholder", "Search groups | Regex")?;
        wait_attr(b, p, "#px-tools [data-p='mode']", "title", "Group search")?;
        Ok(Expected {
            methods: &[],
            documents: 2,
            disconnects: ExpectedDisconnects::Calls { calls: vec![], browser: false },
        })
    }));

    run("mobile_panel_select_and_close", proxy_state(), Some((390, 844, true)), AUTO_OFF, Box::new(|b, p, mock, _origin| {
        wait_selector(b, p, "#px-list .px-card[data-group='Proxy'].mini")?;
        wait_attr(b, p, &format!("{} .px-head", card("Proxy")), "data-p", "mobile")?;
        click_clear(b, p, &title("Proxy"), None, false)?;
        wait_selector(b, p, "#px-mobile[open]")?;
        wait_attr(b, p, "#px-mobile", "aria-label", "Proxy")?;
        wait_selector(b, p, "#px-mobile .px-node[data-node='Node-A'][aria-checked='true']")?;
        wait_selector(b, p, "#px-mobile .px-node[data-node='Node-B']")?;
        click_clear(b, p, "#px-mobile .px-node[data-node='Node-B'] .px-name", Some("#px-mobile"), false)?;
        wait_mock(mock, "mobile SelectOutbound", |rows| {
            rows.len() == 1
                && rows[0].method == "SelectOutbound"
                && rows[0].key == "Proxy→Node-B"
                && rows[0].authorized
                && rows[0].status == Some(0)
        })?;
        wait_attr(b, p, "#px-mobile .px-node[data-node='Node-B']", "aria-checked", "true")?;
        wait_attr(b, p, "#px-mobile .px-node[data-node='Node-A']", "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-B")?;
        b.key(p, "Escape", 27)?;
        wait_absent(b, p, "#px-mobile[open]")?;
        wait_selector(b, p, &card("Proxy"))?;
        Ok(expect_calls(
            &["SelectOutbound"],
            vec![ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 0 }],
            true,
        ))
    }));

    run("sort_latency_dynamic_reorder", proxy_state(), None, NO_EXTRA, Box::new(|b, p, mock, origin| {
        wait_selector(b, p, &card("Proxy"))?;
        click_clear(b, p, "#px-tools [data-open-dialog='px-settings']", None, false)?;
        wait_selector(b, p, "#px-settings[open]")?;
        click_clear(b, p, "#px-proxy-sort-type-trigger", Some("#px-settings"), false)?;
        wait_selector(b, p, "#ui-menu #ui-choice-3")?;
        wait_text(b, p, "#ui-choice-3", "Latency ascending")?;
        click_clear(b, p, "#ui-choice-3", Some("#px-settings"), true)?;
        wait_text(b, p, "#px-proxy-sort-type-trigger", "Latency ascending")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/proxy-sort-type", "latencyasc")?;
        wait_absent(b, p, "#ui-menu")?;
        click_clear(b, p, "#px-settings [data-close-dialog]", Some("#px-settings"), false)?;
        wait_absent(b, p, "#px-settings[open]")?;
        expand_group(b, p, "Proxy")?;
        let first_node = format!("{} .px-body .px-grid .px-node:first-child", card("Proxy"));
        wait_first_attr(b, p, &first_node, "data-node", "Node-A")?;
        {
            let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
            let a = state.outbounds.items.iter_mut().find(|i| i.tag == "Node-A")
                .ok_or_else(|| bad("missing Node-A outbound in mock state"))?;
            a.delay = 500;
            a.time = 1_900_000_000;
            let b_item = state.outbounds.items.iter_mut().find(|i| i.tag == "Node-B")
                .ok_or_else(|| bad("missing Node-B outbound in mock state"))?;
            b_item.delay = 100;
            b_item.time = 1_900_000_001;
            state.broadcast("SubscribeOutbounds");
        }
        wait_first_attr(b, p, &first_node, "data-node", "Node-B")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "500")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-B"), "100")?;
        set_url_delay(mock, 30)?;
        click_clear(b, p, &node_pill("Proxy", "Node-A"), None, false)?;
        wait_mock(mock, "single URLTest Node-A after reorder", |rows| {
            rows.len() == 1
                && rows[0].method == "URLTest"
                && rows[0].key == "Node-A"
                && rows[0].authorized
                && rows[0].status == Some(0)
        })?;
        wait_first_attr(b, p, &first_node, "data-node", "Node-A")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "30")?;
        Ok(expect_calls(
            &["URLTest"],
            vec![ExpectedCall::UrlTest { outbound: "Node-A", status: 0 }],
            false,
        ))
    }));

    run("hide_unavailable_toggle", hide_state(), None, NO_EXTRA, Box::new(|b, p, _mock, origin| {
        expand_group(b, p, "Proxy")?;
        wait_text_contains(b, p, &node_pill("Proxy", "Node-A"), "55")?;
        wait_selector(b, p, &node("Proxy", "Node-B"))?;
        click_clear(b, p, "#px-tools [data-open-dialog='px-settings']", None, false)?;
        wait_selector(b, p, "#px-settings[open]")?;
        wait_selector(b, p, "#px-settings [data-opt='hide-unavailable-proxies']")?;
        click_clear(b, p, "#px-settings [data-opt='hide-unavailable-proxies']", Some("#px-settings"), false)?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/hide-unavailable-proxies", "true")?;
        wait_absent(b, p, &node("Proxy", "Node-B"))?;
        wait_selector(b, p, &node("Proxy", "Node-A"))?;
        click_clear(b, p, "#px-settings [data-opt='hide-unavailable-proxies']", Some("#px-settings"), false)?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/hide-unavailable-proxies", "false")?;
        wait_selector(b, p, &node("Proxy", "Node-B"))?;
        click_clear(b, p, "#px-settings [data-close-dialog]", Some("#px-settings"), false)?;
        wait_absent(b, p, "#px-settings[open]")?;
        Ok(Expected {
            methods: &[],
            documents: 2,
            disconnects: ExpectedDisconnects::Calls { calls: vec![], browser: false },
        })
    }));

    run("paused_connections_auto_disconnect", paused_state(), None, NO_EXTRA, Box::new(|b, p, mock, _origin| {
        click_clear(b, p, "a[href='#/connections']", None, false)?;
        wait_selector(b, p, "#cn-list #cn-body")?;
        wait_text(b, p, "#ov-v0", "3")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-proxy-old']")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-other-old']")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-to-close']")?;
        wait_text(b, p, "[data-op=active] span", "3")?;
        click_clear(b, p, "[data-op=pause]", None, false)?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Resume")?;
        wait_text(b, p, "[data-op=active] span", "3")?;

        push_connection(mock, connection(
            "pause-proxy-new", "new-proxy.example.test", "rule-new-proxy",
            "10.0.0.8:44000", "10.0.0.4:443", 1000, 2000, &["Proxy", "Node-B"],
        ))?;
        push_connection(mock, connection(
            "pause-auto-new", "new-auto.example.test", "rule-new-auto",
            "10.0.0.9:45000", "10.0.0.5:443", 1000, 2000, &["Auto", "Node-B"],
        ))?;
        wait_text(b, p, "#ov-v0", "5")?;
        wait_absent(b, p, "#cn-body tr[data-id='pause-proxy-new']")?;
        wait_absent(b, p, "#cn-body tr[data-id='pause-auto-new']")?;
        wait_text(b, p, "[data-op=active] span", "3")?;

        {
            let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
            check(state.disconnect("pause-to-close"), "mock disconnect pause-to-close returned false")?;
        }
        wait_text(b, p, "#ov-v0", "4")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-to-close']")?;
        wait_text(b, p, "[data-op=active] span", "3")?;

        click_clear(b, p, "a[href='#/proxies']", None, false)?;
        wait_selector(b, p, &card("Proxy"))?;
        expand_group(b, p, "Proxy")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "true")?;
        click_clear(b, p, &node_name("Proxy", "Node-B"), None, false)?;
        wait_mock(mock, "paused switch and two matching disconnects", |rows| {
            let selects: Vec<_> = rows.iter().filter(|r| r.method == "SelectOutbound").collect();
            let closes: Vec<_> = rows.iter().filter(|r| r.method == "CloseConnection").collect();
            rows.len() == 3
                && selects.len() == 1
                && selects[0].key == "Proxy→Node-B"
                && selects[0].authorized
                && selects[0].status == Some(0)
                && closes.len() == 2
                && closes.iter().all(|r| r.authorized && r.status == Some(0))
                && sorted(closes.iter().map(|r| r.key.clone()).collect())
                    == vec!["pause-proxy-new", "pause-proxy-old"]
        })?;
        wait_text(b, p, "#ov-v0", "2")?;
        wait_attr(b, p, &node("Proxy", "Node-B"), "aria-checked", "true")?;
        wait_attr(b, p, &node("Proxy", "Node-A"), "aria-checked", "false")?;
        wait_text_contains(b, p, &group_now("Proxy"), "Node-B")?;
        wait_absent(b, p, "#px-list .px-card[data-group='Proxy'].busy")?;
        check(
            sorted(active_ids(mock)?) == vec!["pause-auto-new", "pause-other-old"],
            format!("wrong active connections after paused switch: {:?}", active_ids(mock)?),
        )?;
        check(
            sorted(closed_ids(mock)?) == vec!["pause-proxy-new", "pause-proxy-old", "pause-to-close"],
            format!("wrong closed connections after paused switch: {:?}", closed_ids(mock)?),
        )?;

        click_clear(b, p, "a[href='#/connections']", None, false)?;
        wait_selector(b, p, "#cn-list #cn-body")?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Resume")?;
        wait_text(b, p, "[data-op=active] span", "3")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-proxy-old']")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-other-old']")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-to-close']")?;
        wait_absent(b, p, "#cn-body tr[data-id='pause-proxy-new']")?;
        wait_absent(b, p, "#cn-body tr[data-id='pause-auto-new']")?;
        Ok(expect_calls(
            &["SelectOutbound", "CloseConnection"],
            vec![
                ExpectedCall::Select { group: "Proxy", outbound: "Node-B", status: 0 },
                ExpectedCall::Close { id: "pause-proxy-old", status: 0 },
                ExpectedCall::Close { id: "pause-proxy-new", status: 0 },
            ],
            true,
        ))
    }));

    run("paused_proxy_rates_follow_live_traffic", paused_speed_state(), None, NO_EXTRA, Box::new(|b, p, mock, _origin| {
        let upload = format!("{} .px-speed span[aria-label='Upload speed']", card("Proxy"));
        let download = format!("{} .px-speed span[aria-label='Download speed']", card("Proxy"));
        update_connection(mock, "pause-speed-a", 1000, 2000)?;
        wait_text(b, p, "#ov-v0", "1")?;
        wait_text(b, p, &upload, "1 kB/s")?;
        wait_text(b, p, &download, "2 kB/s")?;

        click_clear(b, p, "a[href='#/connections']", None, false)?;
        wait_selector(b, p, "#cn-list #cn-body")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-speed-a']")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Pause")?;
        click_clear(b, p, "[data-op=pause]", None, false)?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Resume")?;
        wait_text(b, p, "[data-op=active] span", "1")?;

        update_connection(mock, "pause-speed-a", 1200, 3400)?;
        let mut fresh = connection(
            "pause-speed-new", "speed-new.example.test", "rule-speed-new",
            "10.0.0.12:47000", "10.0.0.7:443", 2000, 5600, &["Proxy", "Node-A"],
        );
        fresh.uplink = 2000;
        fresh.downlink = 5600;
        push_connection(mock, fresh)?;
        wait_text(b, p, "#ov-v0", "2")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-speed-a']")?;
        wait_absent(b, p, "#cn-body tr[data-id='pause-speed-new']")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Resume")?;

        click_clear(b, p, "a[href='#/proxies']", None, false)?;
        wait_selector(b, p, &card("Proxy"))?;
        wait_text(b, p, &upload, "3.2 kB/s")?;
        wait_text(b, p, &download, "9 kB/s")?;

        update_connection(mock, "pause-speed-a", 4100, 12000)?;
        wait_text(b, p, &upload, "6.1 kB/s")?;
        wait_text(b, p, &download, "17.6 kB/s")?;

        click_clear(b, p, "a[href='#/connections']", None, false)?;
        wait_selector(b, p, "#cn-list #cn-body")?;
        wait_text(b, p, "#ov-v0", "2")?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Resume")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        wait_selector(b, p, "#cn-body tr[data-id='pause-speed-a']")?;
        wait_absent(b, p, "#cn-body tr[data-id='pause-speed-new']")?;
        Ok(expect_calls(&[], vec![], false))
    }));

    let close_result = b.close();
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("proxy_layout_search_mobile_and_options: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}
