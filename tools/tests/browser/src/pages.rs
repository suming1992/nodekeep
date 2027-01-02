//! Daily connection-page browser checks on a restricted loopback HTTP origin.
#[path="pages/common.rs"]
mod common;
#[path="pages/proxy.rs"]
mod proxy;
#[path="pages/settings.rs"] mod settings;
use super::*;
use common::*;
use std::sync::Arc;

const BASE_COLUMNS: [&str; 10] = [
    "close", "host", "type", "rule", "chains", "ul", "dl", "upload", "download", "time",
];

fn wait_first_card(b: &mut Browser, p: &Page, expected: &str) -> Result<()> {
    let selector = "#cn-body .cn-row:first-child";
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, "first card data-id=None (no row)".to_string())),
            Ok(_) => match b.attr(p, selector, "data-id") {
                Ok(actual) => Ok((actual.as_deref() == Some(expected), format!("first card data-id={actual:?}"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("first card node changed while reading data-id: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("first card node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("first card data-id {expected:?}"),
    )
}

fn wait_first_table_row(b: &mut Browser, p: &Page, expected: &str) -> Result<()> {
    let selector = "#cn-list #cn-body tr:first-child";
    wait_cond(
        || match b.node(p, selector) {
            Ok(0) => Ok((false, "first table row data-id=None (no row)".to_string())),
            Ok(_) => match b.attr(p, selector, "data-id") {
                Ok(actual) => Ok((actual.as_deref() == Some(expected), format!("first table row data-id={actual:?}"))),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("first table row node changed while reading data-id: {e}")))
                }
                Err(e) => Err(e),
            },
            Err(e) if transient_node_error(&e) => {
                Ok((false, format!("first table row node changed while querying: {e}")))
            }
            Err(e) => Err(e),
        },
        &format!("first table row data-id {expected:?}"),
    )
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
        check_text(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='host']", "example.com:443")?;
        check_text(b, p, "#cn-body tr[data-id='conn-2'] td[data-col='host']", "api.test:443")?;
        check_text(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='chains']", "Node-A → Proxy")?;
        check_text(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='upload']", "10 kB")?;
        check_text(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='download']", "20 kB")?;
        wait_text(b, p, "[data-op=active] span", "2")?;

        push_connection(mock, connection(
            "conn-3", "new.example.test", "rule-new",
            "10.0.0.7:51003", "10.0.0.3:443", 11000, 22000, &["Proxy", "Node-A"],
        ))?;
        wait_present(b, p, "#cn-body tr[data-id='conn-3']")?;
        check_text(b, p, "#cn-body tr[data-id='conn-3'] td[data-col='host']", "new.example.test:443")?;
        check_text(b, p, "#cn-body tr[data-id='conn-3'] td[data-col='upload']", "11 kB")?;
        wait_text(b, p, "[data-op=active] span", "3")?;

        update_connection(mock, "conn-1", 500, 700)?;
        wait_text_contains(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='download']", "20.7 kB")?;
        check_text(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='upload']", "10.5 kB")?;
        check_text(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='dl']", "700 B/s")?;
        check_text(b, p, "#cn-body tr[data-id='conn-1'] td[data-col='ul']", "500 B/s")?;

        {
            let mut state = mock.state.lock().map_err(|_| state_poisoned())?;
            let ok = state.disconnect("conn-2");
            check(ok, "mock disconnect conn-2 returned false")?;
        }
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "#cn-tab-all")?;
        wait_attr(b, p, "#cn-tab-all", "aria-pressed", "true")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        let closed_close = b.node(p, "#cn-body tr[data-id='conn-2'] [data-op='close']")?;
        check(closed_close == 0, format!("closed row has a close button: node={closed_close}"))?;
        let active_close = b.node(p, "#cn-body tr[data-id='conn-1'] [data-op='close']")?;
        check(active_close != 0, format!("active row missing close button: node={active_close}"))?;
        click(b, p, "[data-op=active]")?;
        wait_attr(b, p, "[data-op=active]", "aria-pressed", "true")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        b.wait(p, "#cn-body tr[data-id='conn-3']")?;
        let _ = origin;
        Ok(Expected { methods: &[], documents: 2, ..Default::default() })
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
        wait_present(b, p, "#cn-list .cn-empty")?;
        wait_text(b, p, "[data-op=active] span", "0 / 2")?;
        click(b, p, "[data-op=clear]")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "2")?;
        Ok(Expected { methods: &[], documents: 2, ..Default::default() })
    }));

    run("sort_table_storage", base_state(), None, Box::new(|b, p, _mock, origin| {
        wait_first_table_row(b, p, "conn-2")?;
        click(b, p, "th[data-key='download'][data-op='sort']")?;
        wait_first_table_row(b, p, "conn-1")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["sorts"] == json!([{"id":"download","desc":true}]), format!("sorts after first click: {cfg}"))?;
        check(cfg["sort"] == "host" && cfg["desc"] == false, format!("table sort must not change card sort: {cfg}"))?;
        click(b, p, "th[data-key='download'][data-op='sort']")?;
        wait_first_table_row(b, p, "conn-2")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["sorts"] == json!([{"id":"download","desc":false}]), format!("sorts after second click: {cfg}"))?;
        Ok(Expected { methods: &[], documents: 2, ..Default::default() })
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
        Ok(Expected { methods: &[], documents: 2, ..Default::default() })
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
        wait_attr(b, p, "#cn-tab-all", "aria-pressed", "true")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_text(b, p, "#cn-tab-all span", "2")?;
        let closed_close = b.node(p, "#cn-body tr[data-id='conn-2'] [data-op='close']")?;
        check(closed_close == 0, format!("closed row without close: node={closed_close}"))?;
        click(b, p, "#cn-tab-all")?;
        b.wait(p, "#ui-menu #ui-choice-1")?;
        wait_text(b, p, "#ui-choice-1", "Closed")?;
        click(b, p, "#ui-choice-1")?;
        wait_text(b, p, "#cn-tab-all span", "1")?;
        let label = text_of(b, p, "#cn-tab-all")?;
        check(label.starts_with("Closed"), format!("closed-only label, got {label:?}"))?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        let close_head = b.node(p, "#cn-list thead th[data-key='close']")?;
        check(close_head == 0, format!("close column hidden in closed-only: node={close_head}"))?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["closed_only"] == true, format!("closed_only not stored: {cfg}"))?;
        check_single_close(&disconnect_records(mock)?, "conn-2", 0)?;

        b.reload(p)?;
        await_reload(b, p, mock, 3)?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_attr(b, p, "[data-op=active]", "aria-pressed", "true")?;
        wait_text(b, p, "#cn-tab-all", "Closed")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        click(b, p, "#cn-tab-all")?;
        wait_attr(b, p, "#cn-tab-all", "aria-pressed", "true")?;
        wait_present(b, p, "#cn-list .cn-empty")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        Ok(Expected { methods: &[], documents: 3, ..Default::default() })
    }));

    run("pause_resume_live_count", base_state(), None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "#ov-v0", "2")?;
        click(b, p, "[data-op=pause]")?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Resume")?;
        push_connection(mock, connection(
            "conn-pause", "paused.example.test", "rule-pause",
            "10.0.0.5:53000", "10.0.0.9:443", 5000, 9000, &["Proxy", "Node-A"],
        ))?;
        wait_text(b, p, "#ov-v0", "3")?;
        click(b, p, "#cn-scope")?;
        wait_attr(b, p, "#cn-scope", "aria-pressed", "true")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-pause']")?;
        let c1 = b.node(p, "#cn-body tr[data-id='conn-1']")?;
        let c2 = b.node(p, "#cn-body tr[data-id='conn-2']")?;
        check(c1 != 0, format!("conn-1 not visible while paused: node={c1}"))?;
        check(c2 != 0, format!("conn-2 not visible while paused: node={c2}"))?;
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "[data-op=pause]")?;
        wait_attr(b, p, "[data-op=pause]", "aria-label", "Pause")?;
        b.wait(p, "#cn-body tr[data-id='conn-pause']")?;
        wait_text(b, p, "[data-op=active] span", "3")?;
        wait_text(b, p, "#ov-v0", "3")?;
        Ok(Expected { methods: &[], documents: 2, ..Default::default() })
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
        wait_attr(b, p, ".cn-group", "aria-expanded", "true")?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        click(b, p, ".cn-group")?;
        wait_attr(b, p, ".cn-group", "aria-expanded", "false")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        Ok(Expected { methods: &[], documents: 2, ..Default::default() })
    }));

    let close_result = b.close();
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
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        let closed: Vec<&str> = state.closed.iter().map(|c| c.id.as_str()).collect();
        check(
            active == ["conn-2"],
            format!("only conn-2 remains active; active={active:?}, closed={closed:?}"),
        )?;
        check(closed.contains(&"conn-1"), format!("conn-1 moved to closed; active={active:?}, closed={closed:?}"))?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Single("conn-1".into(), 0) })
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
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        check(active.len() == 2, format!("both rows stay active after failed close; active={active:?}"))?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Single("conn-1".into(), 9) })
    }));

    run("disconnect_all_unfiltered", base_state(), None, Box::new(|b, p, mock, _origin| {
        wait_text(b, p, "[data-op=active] span", "2")?;
        click(b, p, "[data-op=batch]")?;
        wait_disconnects(mock, 1, false, "close all request")?;
        let records = disconnect_records(mock)?;
        check_close_all(&records)?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        wait_present(b, p, "#cn-list .cn-empty")?;
        wait_text(b, p, "[data-op=active] span", "0")?;
        let state = mock.state.lock().map_err(|_| state_poisoned())?;
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        let closed: Vec<&str> = state.closed.iter().map(|c| c.id.as_str()).collect();
        check(
            active.is_empty() && closed.len() == 2,
            format!("both rows moved to closed; active={active:?}, closed={closed:?}"),
        )?;
        Ok(Expected { methods: &["CloseAllConnections"], documents: 2, disconnects: ExpectedDisconnects::All })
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
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        check(active == ["conn-2"], format!("conn-2 survives filtered batch; active={active:?}"))?;
        drop(state);
        click(b, p, "[data-op=clear]")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-1']")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Single("conn-1".into(), 0) })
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
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        let closed: Vec<&str> = state.closed.iter().map(|c| c.id.as_str()).collect();
        check(
            active.is_empty() && closed.len() == 2,
            format!("search-all closed both; active={active:?}, closed={closed:?}"),
        )?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Two(vec!["shared-1", "shared-2"]) })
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
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        let closed: Vec<&str> = state.closed.iter().map(|c| c.id.as_str()).collect();
        check(
            active.is_empty() && closed.len() == 2,
            format!("source-all closed both; active={active:?}, closed={closed:?}"),
        )?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Two(vec!["source-1", "source-2"]) })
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
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        let closed: Vec<&str> = state.closed.iter().map(|c| c.id.as_str()).collect();
        check(
            active.is_empty() && closed.len() == 2,
            format!("inner-all closed both; active={active:?}, closed={closed:?}"),
        )?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Two(vec!["inner-1", "inner-2"]) })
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
        let active: Vec<&str> = state.connections.iter().map(|c| c.id.as_str()).collect();
        check(active == ["conn-2"], format!("conn-2 survives after navigation; active={active:?}"))?;
        drop(state);
        click(b, p, "[data-op=clear]")?;
        b.wait(p, "#cn-body tr[data-id='conn-2']")?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Single("conn-1".into(), 0) })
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
        let closed: Vec<&str> = state.closed.iter().map(|c| c.id.as_str()).collect();
        check(
            state.connections.len() == 79 && closed.contains(&target.as_str()),
            format!(
                "long-list expected 79 active and closed {target}, got {} active, closed={closed:?}",
                state.connections.len()
            ),
        )?;
        Ok(Expected { methods: &["CloseConnection"], documents: 2, disconnects: ExpectedDisconnects::Single(target.clone(), 0) })
    }));

    let close_result = b.close();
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
        let overview_hidden = b.node(p, "#cn-overview[hidden]")?;
        check(overview_hidden != 0, format!("overview hidden on raw tab: matching node={overview_hidden}"))?;
        let raw = text_of(b, p, "#cn-raw")?;
        check(
            raw.contains("daemon.Connection") && raw.contains("conn-1"),
            format!(
                "raw JSON content missing markers: daemon.Connection={}, conn-1={}, length={}",
                raw.contains("daemon.Connection"), raw.contains("conn-1"), raw.len()
            ),
        )?;
        check_attr(b, p, "#cn-detail [data-op='raw']", "aria-selected", "true")?;
        click(b, p, "#cn-detail [data-op='proxies']")?;
        b.wait(p, "#cn-proxies:not([hidden])")?;
        let raw_hidden = b.node(p, "#cn-raw[hidden]")?;
        check(raw_hidden != 0, format!("raw hidden on proxies tab: matching node={raw_hidden}"))?;
        b.wait(p, "#cn-proxies [data-group='Proxy']")?;
        wait_cond(
            || match b.text(p, "#cn-proxies .px-path") {
                Ok(Some(text)) => {
                    let path = text.trim();
                    Ok((
                        path.contains("Proxy") && path.contains("Node-A"),
                        format!("#cn-proxies .px-path text={path:?}"),
                    ))
                }
                Ok(None) => Ok((false, "#cn-proxies .px-path missing".into())),
                Err(e) if transient_node_error(&e) => {
                    Ok((false, format!("#cn-proxies .px-path node changed while reading text: {e}")))
                }
                Err(e) => Err(e),
            },
            "#cn-proxies .px-path containing Proxy and Node-A",
        )?;
        click(b, p, "#cn-detail [data-op='dismiss']")?;
        wait_absent(b, p, "#cn-detail dialog[open]")?;
        Ok(Expected { methods: &[], documents: 2, ..Default::default() })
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
        check(
            first == expected_columns,
            format!("columns after removal: expected {expected_columns:?}, got {first:?}, full cfg={cfg}"),
        )?;
        click(b, p, "#cn-fields [data-sort-list='available'] [data-key='host'][data-op='add-field']")?;
        b.wait(p, "#cn-fields [data-sort-list='columns'] [data-key='host'][data-op='remove-field']")?;
        expected_columns.push("host".into());
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        let second: Vec<String> = cfg["columns"].as_array().cloned().unwrap_or_default()
            .iter().filter_map(|v| v.as_str().map(String::from)).collect();
        check(
            second == expected_columns,
            format!("columns after re-adding host: expected {expected_columns:?}, got {second:?}, full cfg={cfg}"),
        )?;
        click(b, p, "#cn-dialog [data-close-dialog]")?;
        wait_absent(b, p, "#cn-dialog[open]")?;
        b.wait(p, "#cn-list thead th:last-child[data-key='host']")?;

        click(b, p, "#cn-quick")?;
        wait_attr(b, p, "#cn-quick", "aria-pressed", "true")?;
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
        await_reload(b, p, mock, 3)?;
        b.wait(p, "#cn-body tr[data-id='conn-1']")?;
        wait_absent(b, p, "#cn-body tr[data-id='conn-2']")?;
        b.wait(p, "#cn-list thead th:last-child[data-key='host']")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(cfg["columns"] == json!(expected_columns), format!("columns not persisted: {cfg}"))?;
        check(cfg["quick"] == true && cfg["exclude"] == "api", format!("quick settings not persisted: {cfg}"))?;
        Ok(Expected { methods: &[], documents: 3, ..Default::default() })
    }));

    run("responsive_card_layout", base_state(), Some((390, 844, true)), Box::new(|b, p, mock, origin| {
        b.wait(p, "#connections[data-layout=card]")?;
        let table = b.node(p, "#cn-list table")?;
        check(table == 0, format!("card mode has no table: table node={table}"))?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='host']")?;
        check_text(b, p, ".cn-row[data-id='conn-1'] [data-col='host']", "example.com:443")?;
        check_text(b, p, ".cn-row[data-id='conn-1'] [data-col='chains']", "Node-A → Proxy")?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='download']")?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='dl']")?;
        wait_first_card(b, p, "conn-2")?;
        wait_text(b, p, "#cn-sort-trigger", "Host")?;
        check_attr(b, p, "#cn-direction", "aria-label", "A → Z")?;
        click(b, p, "#cn-sort-trigger")?;
        b.wait(p, "#ui-menu #ui-choice-8")?;
        wait_text(b, p, "#ui-choice-8", "DL")?;
        click(b, p, "#ui-choice-8")?;
        wait_text(b, p, "#cn-sort-trigger", "DL")?;
        wait_first_card(b, p, "conn-1")?;
        check_attr(b, p, "#cn-direction", "aria-label", "Largest first")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(
            cfg["sort"] == "download" && cfg["desc"] == true,
            format!("card sort after selecting DL: {cfg}"),
        )?;
        click(b, p, "#cn-direction")?;
        wait_attr(b, p, "#cn-direction", "aria-label", "Smallest first")?;
        wait_first_card(b, p, "conn-2")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(
            cfg["sort"] == "download" && cfg["desc"] == false,
            format!("card sort after direction toggle: {cfg}"),
        )?;
        b.reload(p)?;
        await_reload(b, p, mock, 3)?;
        b.wait(p, "#connections[data-layout=card]")?;
        b.wait(p, ".cn-row[data-id='conn-1'] [data-col='host']")?;
        check_text(b, p, ".cn-row[data-id='conn-1'] [data-col='host']", "example.com:443")?;
        wait_text(b, p, "#cn-sort-trigger", "DL")?;
        check_attr(b, p, "#cn-direction", "aria-label", "Smallest first")?;
        wait_first_card(b, p, "conn-2")?;
        let cfg = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(
            cfg["sort"] == "download" && cfg["desc"] == false,
            format!("card sort not persisted after reload: {cfg}"),
        )?;
        click(b, p, ".cn-row[data-id='conn-1'] [data-op='close']")?;
        wait_disconnects(mock, 1, true, "narrow card close request")?;
        let records = disconnect_records(mock)?;
        check_single_close(&records, "conn-1", 0)?;
        wait_absent(b, p, ".cn-row[data-id='conn-1']")?;
        wait_present(b, p, ".cn-row[data-id='conn-2']")?;
        wait_text(b, p, "[data-op=active] span", "1")?;
        Ok(Expected {
            methods: &["CloseConnection"],
            documents: 3,
            disconnects: ExpectedDisconnects::Single("conn-1".into(), 0),
        })
    }));

    let close_result = b.close();
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("connections_detail_settings_layout: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}
