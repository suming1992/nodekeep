//! Daily settings-page browser checks on a restricted loopback HTTP origin.

use super::common::*;
use super::super::package;
use crate::{bad, json, mock, Browser, Page, Result, Value};
use std::sync::Arc;

const CONFIG_ROUTE: &str =
    "#/settings?section=generalSettings&setting=generalSettings.zashboardSettings.actions";
const SETTINGS_ROUTE: &str = "#/settings";

const EXPORT_SEED: &[(&str, &str)] = &[
    ("nodekeep-rust-b/proxies-v1/low-latency", "555"),
    ("nodekeep-rust-b/proxies-v1/medium-latency", "999"),
    ("nodekeep-rust-b/proxies-v1/font", "SystemUI"),
    ("nodekeep-rust-b/proxies-v1/emoji", "noto-color-emoji"),
];

const RESET_SEED: &[(&str, &str)] = &[
    ("nodekeep-rust-b/proxies-v1/low-latency", "555"),
    ("nodekeep-rust-b/proxies-v1/medium-latency", "999"),
    ("nodekeep-rust-b/proxies-v1/font", "SystemUI"),
    ("nodekeep-rust-b/proxies-v1/emoji", "noto-color-emoji"),
    ("nodekeep-rust-b/connections-v1", r#"{"history":["conn-old"],"labels":{"x":"y"}}"#),
    ("nodekeep-rust-b/logs-v1", r#"{"history":["log-old"],"level":"warn"}"#),
    ("nodekeep-rust-b/proxies-v1/cache/collapse-group-map", r#"{"Proxy":false}"#),
    ("nodekeep-rust-b/traffic-order-v1", "1"),
];

fn base_state() -> mock::State {
    let mut state = mock::State::default();
    state.token = Some(SYNTHETIC_SECRET.into());
    state
}

fn second_mock<'a>(second: Option<&'a mock::Mock>) -> Result<&'a mock::Mock> {
    second.ok_or_else(|| bad("missing second mock backend"))
}

fn settings_wait_no_blockers(
    b: &mut Browser,
    p: &Page,
    allowed_dialogs: &[&str],
    allow_menu: bool,
) -> Result<()> {
    wait_notices_clear(b, p)?;
    if allow_menu {
        wait_present(b, p, "#ui-menu")?;
    } else {
        wait_absent(b, p, "#ui-menu")?;
    }
    if allowed_dialogs.is_empty() {
        wait_absent(b, p, "dialog[open]")?;
    } else {
        let mut exclusions = String::new();
        for selector in allowed_dialogs {
            wait_present(b, p, &format!("{selector}[open]"))?;
            exclusions.push_str(&format!(":not({selector})"));
        }
        wait_absent(b, p, &format!("dialog[open]{exclusions}"))?;
    }
    Ok(())
}

fn settings_click(
    b: &mut Browser,
    p: &Page,
    selector: &str,
    allowed_dialogs: &[&str],
    allow_menu: bool,
) -> Result<()> {
    settings_wait_no_blockers(b, p, allowed_dialogs, allow_menu)?;
    b.wait(p, selector)?;
    b.click_selector(p, selector)
}

fn free_loopback_port() -> Result<u16> {
    for port in 48100u16..=48199 {
        if let Ok(listener) = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)) {
            drop(listener);
            return Ok(port);
        }
    }
    Err(bad("no free loopback port for unreachable endpoint"))
}

fn get_version(authorized: bool, status: u16, min: usize, max: usize) -> ReqExpect {
    ReqExpect {
        method: "GetVersion",
        websocket: false,
        authorized,
        status,
        min,
        max,
    }
}

fn streams(count: usize) -> Vec<ReqExpect> {
    STREAM_METHODS
        .iter()
        .map(|method| ReqExpect {
            method,
            websocket: true,
            authorized: true,
            status: 0,
            min: count,
            max: count,
        })
        .collect()
}

fn primary_endpoint(mock: &mock::Mock) -> String {
    format!("http://127.0.0.1:{}/edge", mock.server.port)
}

fn second_endpoint(mock: &mock::Mock) -> String {
    format!("http://127.0.0.1:{}", mock.server.port)
}

fn check_backend(
    prefs: &StoredPrefs,
    index: usize,
    id: &str,
    endpoint: &str,
    label: &str,
    password: &str,
    what: &str,
) -> Result<()> {
    let Some(backend) = prefs.backends.get(index) else {
        return Err(bad(&format!("{what}: backend index {index} missing")));
    };
    check(
        backend.id == id
            && backend.endpoint == endpoint
            && backend.label.as_deref() == Some(label)
            && backend.password_matches(password),
        format!(
            "{what}: backend {index} mismatch: id={} endpoint={} label={:?} password_matches={}",
            backend.id,
            backend.endpoint,
            backend.label,
            backend.password_matches(password)
        ),
    )
}

fn export_entries() -> Result<Vec<String>> {
    let dir = crate::cdp::settings_test_fs::owned_dir(crate::cdp::settings_test_fs::EXPORT_DIR)?;
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

fn audit(
    b: &Browser,
    p: &Page,
    mark: usize,
    primary: &mock::Mock,
    second: Option<&mock::Mock>,
    other: &[OtherRule],
    what: &str,
) -> Result<()> {
    let mut endpoints = vec![SettingsEndpoint {
        mock: primary,
        base: primary_endpoint(primary),
    }];
    if let Some(m) = second {
        endpoints.push(SettingsEndpoint {
            mock: m,
            base: second_endpoint(m),
        });
    }
    check_browser_vs_mock(b, p, mark, &endpoints, other, what)
}

fn rule_9090() -> OtherRule {
    OtherRule {
        url: "http://127.0.0.1:9090/daemon.StartedService/GetVersion".into(),
        min: 0,
        max: 1,
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn settings_backends() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let profile = settings_profile_root()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, setup: SettingsSetup,
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, Option<&mock::Mock>, &str, usize) -> Result<Expected>>| {
        match run_settings_case(&mut b, &site, base_state(), setup, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("backend_add_immediate_submit_and_reload", SettingsSetup {
        route: SETTINGS_ROUTE,
        extra_settings: &[],
        second: Some(SettingsSecond {
            token: SYNTHETIC_SECRET,
            password: SYNTHETIC_SECRET,
            label: "Second",
            seed: false,
            active: false,
        }),
        end: SettingsEnd::Online,
        allowed_9090: (0, 1),
        uses_download: false,
    }, Box::new(|b, p, primary, second, origin, mark| {
        let second = second_mock(second)?;
        let port = second.server.port;
        settings_click(b, p, "#settings .st-status[data-action=be-list]", &[], false)?;
        wait_present(b, p, "#be-manager[open]")?;
        settings_click(b, p, "#be-manager [data-action=be-add]", &["#be-manager"], false)?;
        wait_present(b, p, "#backend-form")?;
        b.fill(p, "#be-port", &port.to_string())?;
        wait_attr(b, p, "#be-state", "data-phase", "password")?;
        b.fill(p, "#be-label", "Second")?;
        b.fill(p, "#token", SYNTHETIC_SECRET)?;
        settings_click(b, p, "#be-save", &["#be-manager"], false)?;
        wait_absent(b, p, "#be-manager[open]")?;
        wait_attr(b, p, "#connection-status", "data-phase", "online")?;
        wait_streams(second)?;
        let prefs = wait_stored_prefs(b, p, origin, "new backend active", |prefs| {
            prefs.backends.len() == 2
                && prefs.backends[1].endpoint == second_endpoint(second)
                && prefs.backends[1].label.as_deref() == Some("Second")
                && prefs.backends[1].password_matches(SYNTHETIC_SECRET)
                && prefs.active_id.as_deref() == Some(prefs.backends[1].id.as_str())
        })?;
        check_backend(
            &prefs,
            1,
            &prefs.backends[1].id.clone(),
            &second_endpoint(second),
            "Second",
            SYNTHETIC_SECRET,
            "B1 after add",
        )?;
        let before_opens = settings_opens(second)?;
        b.reload(p)?;
        wait_settings_reload(b, p, second, 3, &before_opens)?;
        wait_text(b, p, "#be-current", "Second")?;
        wait_attr(b, p, "#connection-status", "data-phase", "online")?;
        let prefs = wait_stored_prefs(b, p, origin, "reloaded active backend", |prefs| {
            prefs.backends.len() == 2
                && prefs.backends[1].endpoint == second_endpoint(second)
                && prefs.backends[1].label.as_deref() == Some("Second")
                && prefs.backends[1].password_matches(SYNTHETIC_SECRET)
                && prefs.active_id.as_deref() == Some(prefs.backends[1].id.as_str())
        })?;
        check_backend(
            &prefs,
            0,
            "synthetic-backend",
            &primary_endpoint(primary),
            "Synthetic",
            SYNTHETIC_SECRET,
            "B1 reload first backend",
        )?;
        settings_click(b, p, "#settings .st-status[data-action=be-list]", &[], false)?;
        wait_present(b, p, "#be-manager[open]")?;
        wait_present(b, p, ".be-row[data-sort-item='0']")?;
        wait_present(b, p, ".be-row[data-sort-item='1']")?;
        wait_attr(b, p, ".be-row[data-sort-item='1']", "aria-current", "true")?;
        wait_attr(b, p, ".be-row[data-sort-item='0']", "aria-current", "false")?;
        let mut primary_rows = vec![get_version(true, 0, 1, 1)];
        primary_rows.extend(streams(0));
        check_mock_requests(primary, &primary_rows, "B1 primary")?;
        let mut second_rows = vec![
            // Unauthenticated preview attempts depend on timing and are not fixed.
            get_version(false, 16, 1, 4),
            get_version(true, 0, 3, 3),
        ];
        second_rows.extend(streams(2));
        check_mock_requests(second, &second_rows, "B1 second")?;
        audit(b, p, mark, primary, Some(second), &[rule_9090()], "B1")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 3,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    run("backend_validation_and_bad_endpoint_or_password", SettingsSetup {
        route: SETTINGS_ROUTE,
        extra_settings: &[],
        second: Some(SettingsSecond {
            token: SYNTHETIC_SECRET,
            password: SYNTHETIC_SECRET,
            label: "Second",
            seed: false,
            active: false,
        }),
        end: SettingsEnd::Online,
        allowed_9090: (0, 1),
        uses_download: false,
    }, Box::new(|b, p, primary, second, origin, mark| {
        let second = second_mock(second)?;
        let port = second.server.port;
        settings_click(b, p, "#settings .st-status[data-action=be-list]", &[], false)?;
        wait_present(b, p, "#be-manager[open]")?;
        settings_click(b, p, "#be-manager [data-action=be-add]", &["#be-manager"], false)?;
        wait_present(b, p, "#backend-form")?;
        b.fill(p, "#be-port", &port.to_string())?;
        wait_attr(b, p, "#be-state", "data-phase", "password")?;
        b.fill(p, "#be-host", "http://127.0.0.1")?;
        wait_text(b, p, "#be-host-error", "Select the protocol separately")?;
        wait_present(b, p, "#be-host[data-invalid]")?;
        wait_present(b, p, "#be-save[disabled]")?;
        b.fill(p, "#be-port", "abc")?;
        wait_text(b, p, "#be-port-error", "Numbers only")?;
        wait_present(b, p, "#be-save[disabled]")?;
        b.fill(p, "#be-host", "127.0.0.1")?;
        b.fill(p, "#be-port", &port.to_string())?;
        wait_attr(b, p, "#be-state", "data-phase", "password")?;
        wait_absent(b, p, "#be-host[data-invalid]")?;
        wait_absent(b, p, "#be-port[data-invalid]")?;
        b.fill(p, "#be-path", "/wrong")?;
        wait_attr(b, p, "#be-state", "data-phase", "failed")?;
        wait_text_contains(b, p, "#be-state", "Protocol mismatch")?;
        wait_text_contains(b, p, "#be-state", "HTTP 404")?;
        b.fill(p, "#be-path", "")?;
        wait_attr(b, p, "#be-state", "data-phase", "password")?;
        let unreachable = free_loopback_port()?;
        b.fill(p, "#be-port", &unreachable.to_string())?;
        wait_attr(b, p, "#be-state", "data-phase", "failed")?;
        wait_text_contains(b, p, "#be-state", "Unreachable")?;
        b.fill(p, "#be-port", &port.to_string())?;
        wait_attr(b, p, "#be-state", "data-phase", "password")?;
        b.fill(p, "#token", "synthetic-wrong-password")?;
        settings_click(b, p, "#be-save", &["#be-manager"], false)?;
        wait_attr(b, p, "#be-state", "data-phase", "failed")?;
        wait_text_contains(b, p, "#be-state", "Auth failed")?;
        wait_text_contains(b, p, "#be-state", "Wrong password: the backend rejected the credentials.")?;
        wait_present(b, p, "#token[data-invalid]")?;
        let prefs = stored_prefs(b, p, origin)?;
        check(prefs.backends.len() == 1, format!("B2 saved backend after wrong password: {}", prefs.backends.len()))?;
        b.fill(p, "#token", SYNTHETIC_SECRET)?;
        settings_click(b, p, "#be-save", &["#be-manager"], false)?;
        wait_absent(b, p, "#be-manager[open]")?;
        wait_attr(b, p, "#connection-status", "data-phase", "online")?;
        wait_streams(second)?;
        let prefs = wait_stored_prefs(b, p, origin, "second backend saved", |prefs| {
            prefs.backends.len() == 2
                && prefs.backends[1].endpoint == second_endpoint(second)
                && prefs.backends[1].label.as_deref() == Some("Second")
                && prefs.backends[1].password_matches(SYNTHETIC_SECRET)
                && prefs.active_id.as_deref() == Some(prefs.backends[1].id.as_str())
        })?;
        check_backend(
            &prefs,
            1,
            &prefs.backends[1].id.clone(),
            &second_endpoint(second),
            "Second",
            SYNTHETIC_SECRET,
            "B2 final save",
        )?;
        check_mock_requests(primary, &[], "B2 primary")?;
        let mut second_rows = vec![
            // Unauthenticated previews and the rejected password save share status 16.
            get_version(false, 16, 1, 8),
            get_version(true, 0, 2, 2),
        ];
        second_rows.extend(streams(1));
        check_mock_requests(second, &second_rows, "B2 second")?;
        audit(b, p, mark, primary, Some(second), &[
            OtherRule {
                url: format!("http://127.0.0.1:{port}/wrong/daemon.StartedService/GetVersion"),
                min: 1,
                max: 1,
            },
            OtherRule {
                url: format!("http://127.0.0.1:{unreachable}/daemon.StartedService/GetVersion"),
                min: 1,
                max: 1,
            },
            rule_9090(),
        ], "B2")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 2,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    run("backend_edit_active_switch_and_reload_persistence", SettingsSetup {
        route: SETTINGS_ROUTE,
        extra_settings: &[],
        second: Some(SettingsSecond {
            token: "second-secret",
            password: "second-secret",
            label: "Second",
            seed: true,
            active: false,
        }),
        end: SettingsEnd::Online,
        allowed_9090: (0, 0),
        uses_download: false,
    }, Box::new(|b, p, primary, second, origin, mark| {
        let second = second_mock(second)?;
        settings_click(b, p, "#settings .st-status[data-action=be-list]", &[], false)?;
        wait_present(b, p, "#be-manager[open]")?;
        wait_present(b, p, ".be-row[data-sort-item='0']")?;
        wait_present(b, p, ".be-row[data-sort-item='1']")?;
        wait_cond(
            || {
                let state = second.state.lock().map_err(|_| state_poisoned())?;
                let count = state.requests.iter().filter(|r| r.method == "GetVersion").count();
                let pending = state.requests.iter().filter(|r| r.status.is_none()).count();
                Ok((count == 1 && pending == 0, format!("second list probe count={count} pending={pending}")))
            },
            "initial inactive backend list probe",
        )?;
        settings_click(b, p, ".be-row[data-sort-item='0'] [data-action='be-edit-0']", &["#be-manager"], false)?;
        wait_present(b, p, "#backend-form")?;
        wait_attr(b, p, "#be-state", "data-phase", "password")?;
        {
            let mut state = primary.state.lock().map_err(|_| state_poisoned())?;
            state.token = Some("edited-secret".into());
        }
        b.fill(p, "#be-label", "Edited")?;
        b.fill(p, "#token", "edited-secret")?;
        let primary_opens_before = settings_opens(primary)?;
        settings_click(b, p, "#be-save", &["#be-manager"], false)?;
        wait_present(b, p, "#ui-messages [data-key='backend']")?;
        wait_settings_opens_after(primary, &primary_opens_before, "edited active backend reconnected")?;
        wait_attr(b, p, "#connection-status", "data-phase", "online")?;
        wait_streams(primary)?;
        let prefs = wait_stored_prefs(b, p, origin, "edited active backend", |prefs| {
            prefs.backends.len() == 2
                && prefs.backends[0].id == "synthetic-backend"
                && prefs.backends[0].endpoint == primary_endpoint(primary)
                && prefs.backends[0].label.as_deref() == Some("Edited")
                && prefs.backends[0].password_matches("edited-secret")
                && prefs.active_id.as_deref() == Some("synthetic-backend")
        })?;
        check_backend(
            &prefs,
            1,
            "second-backend",
            &second_endpoint(second),
            "Second",
            "second-secret",
            "B3 second seeded",
        )?;
        wait_present(b, p, "#be-manager[open]")?;
        wait_present(b, p, ".be-row[data-sort-item='1']")?;
        settings_click(b, p, ".be-row[data-sort-item='1'] [data-action='be-switch-1']", &["#be-manager"], false)?;
        wait_absent(b, p, "#be-manager[open]")?;
        wait_attr(b, p, "#connection-status", "data-phase", "online")?;
        wait_streams(second)?;
        wait_stored_prefs(b, p, origin, "switched to second", |prefs| {
            prefs.active_id.as_deref() == Some("second-backend")
                && prefs.backends.len() == 2
        })?;
        wait_cond(
            || {
                let state = primary.state.lock().map_err(|_| state_poisoned())?;
                let active = STREAM_METHODS.iter().filter(|method| state.active(method) > 0).count();
                Ok((active == 0, format!("primary active stream kinds={active}")))
            },
            "old backend streams closed",
        )?;
        wait_text(b, p, "#be-current", "Second")?;
        let before_opens = settings_opens(second)?;
        b.reload(p)?;
        wait_settings_reload(b, p, second, 3, &before_opens)?;
        wait_text(b, p, "#be-current", "Second")?;
        wait_stored_prefs(b, p, origin, "reloaded after switch", |prefs| {
            prefs.active_id.as_deref() == Some("second-backend")
                && prefs.backends.len() == 2
                && prefs.backends[0].label.as_deref() == Some("Edited")
                && prefs.backends[0].password_matches("edited-secret")
        })?;
        settings_click(b, p, "#settings .st-status[data-action=be-list]", &[], false)?;
        wait_present(b, p, "#be-manager[open]")?;
        wait_present(b, p, ".be-row[data-sort-item='0']")?;
        wait_present(b, p, ".be-row[data-sort-item='1']")?;
        wait_text_contains(b, p, ".be-row[data-sort-item='0']", "Edited")?;
        wait_attr(b, p, ".be-row[data-sort-item='1']", "aria-current", "true")?;
        let mut primary_rows = vec![
            // The unauthenticated preview attempt count is timing-dependent.
            get_version(false, 16, 1, 4),
            get_version(true, 0, 3, 3),
        ];
        primary_rows.extend(streams(1));
        check_mock_requests(primary, &primary_rows, "B3 primary")?;
        let mut second_rows = vec![get_version(true, 0, 4, 4)];
        second_rows.extend(streams(2));
        check_mock_requests(second, &second_rows, "B3 second")?;
        audit(b, p, mark, primary, Some(second), &[], "B3")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 3,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    run("backend_delete_active_and_last", SettingsSetup {
        route: SETTINGS_ROUTE,
        extra_settings: &[],
        second: Some(SettingsSecond {
            token: SYNTHETIC_SECRET,
            password: SYNTHETIC_SECRET,
            label: "Second",
            seed: true,
            active: true,
        }),
        end: SettingsEnd::Setup,
        allowed_9090: (1, 1),
        uses_download: false,
    }, Box::new(|b, p, primary, second, origin, mark| {
        let _second = second_mock(second)?;
        let _second_port = _second.server.port;
        settings_click(b, p, "#settings .st-status[data-action=be-list]", &[], false)?;
        wait_present(b, p, "#be-manager[open]")?;
        wait_present(b, p, ".be-row[data-sort-item='0']")?;
        wait_present(b, p, ".be-row[data-sort-item='1']")?;
        wait_attr(b, p, ".be-row[data-sort-item='1']", "aria-current", "true")?;
        wait_cond(
            || {
                let state = primary.state.lock().map_err(|_| state_poisoned())?;
                let count = state.requests.iter().filter(|r| r.method == "GetVersion").count();
                let pending = state.requests.iter().filter(|r| r.status.is_none()).count();
                Ok((count == 1 && pending == 0, format!("primary list probe count={count} pending={pending}")))
            },
            "initial inactive backend list probe",
        )?;
        settings_click(b, p, ".be-row[data-sort-item='1'] [data-action='be-delete-1']", &["#be-manager"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Delete backend")?;
        wait_text_contains(b, p, "#shared-confirm", "The saved address and password will be removed permanently.")?;
        wait_text_contains(b, p, "#shared-confirm", "Switch to")?;
        settings_click(b, p, "#shared-confirm [data-close-dialog]", &["#be-manager", "#shared-confirm"], false)?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        let prefs = stored_prefs(b, p, origin)?;
        check(
            prefs.backends.len() == 2
                && prefs.active_id.as_deref() == Some("second-backend")
                && prefs.backends[0].password_matches(SYNTHETIC_SECRET)
                && prefs.backends[1].password_matches(SYNTHETIC_SECRET),
            format!("B4 cancel delete changed preferences: {prefs:?}"),
        )?;
        settings_click(b, p, ".be-row[data-sort-item='1'] [data-action='be-delete-1']", &["#be-manager"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Delete backend")?;
        settings_click(b, p, "#shared-confirm [data-confirm]", &["#be-manager", "#shared-confirm"], false)?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        wait_attr(b, p, "#connection-status", "data-phase", "online")?;
        wait_streams(primary)?;
        wait_stored_prefs(b, p, origin, "deleted active backend", |prefs| {
            prefs.backends.len() == 1
                && prefs.backends[0].id == "synthetic-backend"
                && prefs.active_id.as_deref() == Some("synthetic-backend")
        })?;
        wait_present(b, p, "#be-manager[open]")?;
        wait_present(b, p, ".be-row[data-sort-item='0']")?;
        settings_click(b, p, ".be-row[data-sort-item='0'] [data-action='be-delete-0']", &["#be-manager"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "This is the last backend. You will return to setup.")?;
        settings_click(b, p, "#shared-confirm [data-confirm]", &["#be-manager", "#shared-confirm"], false)?;
        wait_present(b, p, "#be-setup #backend-form")?;
        wait_absent(b, p, "#be-manager[open]")?;
        wait_settings_9090_request(b, p, 1)?;
        wait_stored_prefs(b, p, origin, "deleted last backend", |prefs| {
            prefs.backends.is_empty() && prefs.active_id.is_none()
        })?;
        let mut primary_rows = vec![get_version(true, 0, 2, 2)];
        primary_rows.extend(streams(1));
        check_mock_requests(primary, &primary_rows, "B4 primary")?;
        check_mock_requests(_second, &[], "B4 second")?;
        audit(b, p, mark, primary, Some(_second), &[OtherRule {
            url: "http://127.0.0.1:9090/daemon.StartedService/GetVersion".into(),
            min: 1,
            max: 1,
        }], "B4")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 2,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    let close_result = b.close();
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if let Err(e) = verify_settings_profile_removed(&profile) {
        failures.push(format!("profile cleanup: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("settings_backends: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn settings_export_import() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let profile = settings_profile_root()?;
    prepare_settings_dirs()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, setup: SettingsSetup,
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, Option<&mock::Mock>, &str, usize) -> Result<Expected>>| {
        match run_settings_case(&mut b, &site, base_state(), setup, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("export_confirm_content_and_no_secrets", SettingsSetup {
        route: CONFIG_ROUTE,
        extra_settings: EXPORT_SEED,
        second: None,
        end: SettingsEnd::Online,
        allowed_9090: (0, 0),
        uses_download: true,
    }, Box::new(|b, p, primary, _, origin, mark| {
        clear_settings_export_file()?;
        b.set_settings_download_dir(crate::cdp::settings_test_fs::EXPORT_DIR)?;
        let before = raw_settings_snapshot(b, p, origin)?;
        settings_click(b, p, "#config", &[], false)?;
        wait_present(b, p, "#st-config[open]")?;
        settings_click(b, p, "#st-config [data-action=export-settings]", &["#st-config"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Export settings")?;
        wait_text_contains(b, p, "#shared-confirm", "Tokens in custom URLs will be included. Continue?")?;
        settings_click(b, p, "#shared-confirm [data-close-dialog]", &["#st-config", "#shared-confirm"], false)?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        let entries = export_entries()?;
        check(entries.is_empty(), format!("export cancel still produced files: {entries:?}"))?;
        let after = raw_settings_snapshot(b, p, origin)?;
        check_settings_unchanged(&before, &after, "E1 export cancel")?;
        settings_click(b, p, "#st-config [data-action=export-settings]", &["#st-config"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        settings_click(b, p, "#shared-confirm [data-confirm]", &["#st-config", "#shared-confirm"], false)?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        let text = wait_settings_export_file().map_err(|e| {
            bad(&format!("{e}; export events: {}", settings_export_diagnosis(b, p, mark)))
        })?;
        let data: Value = serde_json::from_str(&text)?;
        let obj = data.as_object().ok_or_else(|| bad("exported settings is not a JSON object"))?;
        check(!obj.is_empty(), "exported settings object is empty")?;
        check(
            obj.keys().all(|key| key.starts_with("config/")),
            format!("exported keys must start with config/: {:?}", obj.keys().collect::<Vec<_>>()),
        )?;
        check(
            obj.get("config/low-latency").and_then(Value::as_str) == Some("555")
                && obj.get("config/medium-latency").and_then(Value::as_str) == Some("999")
                && obj.get("config/font").and_then(Value::as_str) == Some("SystemUI")
                && obj.get("config/emoji").and_then(Value::as_str) == Some("noto-color-emoji")
                && obj.get("config/language").and_then(Value::as_str) == Some("en-US"),
            "exported values do not match the seeded settings",
        )?;
        for forbidden in [
            "synthetic-test",
            "synthetic-backend",
            "second-backend",
            "127.0.0.1",
            &primary.server.port.to_string(),
            "\"backends\"",
            "\"password\"",
            "\"endpoint\"",
            "nodekeep-rust-b/",
        ] {
            check(!text.contains(forbidden), format!("export contains forbidden text {forbidden:?}"))?;
        }
        b.clear_settings_download_dir()?;
        clear_settings_export_file()?;
        check_mock_requests(primary, &[], "E1 primary")?;
        audit(b, p, mark, primary, None, &[], "E1")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 2,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    run("import_roundtrip_restore_and_cancel", SettingsSetup {
        route: CONFIG_ROUTE,
        extra_settings: EXPORT_SEED,
        second: None,
        end: SettingsEnd::Online,
        allowed_9090: (0, 0),
        uses_download: true,
    }, Box::new(|b, p, primary, _, origin, mark| {
        clear_settings_export_file()?;
        b.set_settings_download_dir(crate::cdp::settings_test_fs::EXPORT_DIR)?;
        settings_click(b, p, "#config", &[], false)?;
        wait_present(b, p, "#st-config[open]")?;
        settings_click(b, p, "#st-config [data-action=export-settings]", &["#st-config"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        settings_click(b, p, "#shared-confirm [data-confirm]", &["#st-config", "#shared-confirm"], false)?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        let _exported = wait_settings_export_file().map_err(|e| {
            bad(&format!("{e}; export events: {}", settings_export_diagnosis(b, p, mark)))
        })?;
        b.clear_settings_download_dir()?;
        copy_export_to_fixture("roundtrip.json")?;
        clear_settings_export_file()?;
        settings_click(b, p, "#st-config [data-close-dialog]", &["#st-config"], false)?;
        wait_absent(b, p, "#st-config[open]")?;
        settings_click(b, p, "#emoji-trigger", &[], false)?;
        wait_text(b, p, "#ui-choice-0", "twemoji")?;
        settings_click(b, p, "#ui-choice-0", &[], true)?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/emoji", "twemoji")?;
        settings_click(b, p, "#font-trigger", &[], false)?;
        wait_text(b, p, "#ui-choice-2", "PingFang")?;
        settings_click(b, p, "#ui-choice-2", &[], true)?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/font", "PingFang")?;
        let before_import = raw_settings_snapshot(b, p, origin)?;
        settings_click(b, p, "#config", &[], false)?;
        wait_present(b, p, "#st-config[open]")?;
        b.set_settings_file_input(p, "roundtrip.json")?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Import settings")?;
        wait_text_contains(b, p, "#shared-confirm", "emoji")?;
        wait_text_contains(b, p, "#shared-confirm", "font")?;
        settings_click(b, p, "#shared-confirm [data-close-dialog]", &["#st-config", "#shared-confirm"], false)?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        let after_cancel = raw_settings_snapshot(b, p, origin)?;
        check_settings_unchanged(&before_import, &after_cancel, "E2 import cancel")?;
        wait_text(b, p, "#emoji-trigger", "twemoji")?;
        wait_text(b, p, "#font-trigger", "PingFang")?;
        b.set_settings_file_input(p, "roundtrip.json")?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Import settings")?;
        let before_opens = settings_opens(primary)?;
        settings_click(b, p, "#shared-confirm [data-confirm]", &["#st-config", "#shared-confirm"], false)?;
        wait_settings_reload(b, p, primary, 3, &before_opens)?;
        wait_text(b, p, "#emoji-trigger", "noto-color-emoji")?;
        wait_text(b, p, "#font-trigger", "SystemUI")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/emoji", "noto-color-emoji")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/font", "SystemUI")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/low-latency", "555")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/medium-latency", "999")?;
        let mut rows = vec![get_version(true, 0, 1, 1)];
        rows.extend(streams(1));
        check_mock_requests(primary, &rows, "E2 primary")?;
        audit(b, p, mark, primary, None, &[], "E2")?;
        remove_settings_fixture("roundtrip.json")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 3,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    run("import_bad_file_and_bad_value_rejected", SettingsSetup {
        route: CONFIG_ROUTE,
        extra_settings: EXPORT_SEED,
        second: None,
        end: SettingsEnd::Online,
        allowed_9090: (0, 0),
        uses_download: false,
    }, Box::new(|b, p, primary, _, origin, mark| {
        write_settings_fixture("bad-syntax.json", "{not json")?;
        write_settings_fixture("bad-value.json", r#"{"config/low-latency":"not-a-number"}"#)?;
        let before = raw_settings_snapshot(b, p, origin)?;
        settings_click(b, p, "#config", &[], false)?;
        wait_present(b, p, "#st-config[open]")?;
        let notice = "#ui-messages [data-key='settings']";
        b.set_settings_file_input(p, "bad-syntax.json")?;
        wait_present(b, p, notice)?;
        wait_attr(b, p, notice, "class", "failure")?;
        wait_text_contains(b, p, notice, "Import failed, settings unchanged")?;
        wait_text_contains(b, p, "#feedback", "Import failed, settings unchanged")?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        let after_bad = raw_settings_snapshot(b, p, origin)?;
        check_settings_unchanged(&before, &after_bad, "E3 bad syntax")?;
        b.set_settings_file_input(p, "bad-value.json")?;
        wait_present(b, p, notice)?;
        wait_attr(b, p, notice, "class", "failure")?;
        wait_text_contains(b, p, notice, "Import failed, settings unchanged low-latency")?;
        wait_text_contains(b, p, "#feedback", "Import failed, settings unchanged low-latency")?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        let after_value = raw_settings_snapshot(b, p, origin)?;
        check_settings_unchanged(&before, &after_value, "E3 bad value")?;
        check_mock_requests(primary, &[], "E3 primary")?;
        audit(b, p, mark, primary, None, &[], "E3")?;
        remove_settings_fixture("bad-syntax.json")?;
        remove_settings_fixture("bad-value.json")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 2,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    run("import_old_version_file_migrates_and_skip_notice", SettingsSetup {
        route: CONFIG_ROUTE,
        extra_settings: EXPORT_SEED,
        second: None,
        end: SettingsEnd::Online,
        allowed_9090: (0, 0),
        uses_download: false,
    }, Box::new(|b, p, primary, _, origin, mark| {
        write_settings_fixture(
            "old-version.json",
            r#"{"config/use-connecticon-card":"true","config/connecticon-table-size":"small","config/show-seleted-for-now-node":"true","config/legacy-removed-setting":"x"}"#,
        )?;
        settings_click(b, p, "#config", &[], false)?;
        wait_present(b, p, "#st-config[open]")?;
        b.set_settings_file_input(p, "old-version.json")?;
        wait_present(b, p, "#skip-notice:not([hidden])")?;
        wait_text(b, p, "#skip-count", "1")?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Import settings")?;
        wait_text_contains(b, p, "#shared-confirm", "connection-display-style")?;
        let before_opens = settings_opens(primary)?;
        settings_click(b, p, "#shared-confirm [data-confirm]", &["#st-config", "#shared-confirm"], false)?;
        wait_settings_reload(b, p, primary, 3, &before_opens)?;
        wait_present(b, p, "#skip-notice:not([hidden])")?;
        wait_text(b, p, "#skip-count", "1")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/connection-display-style", "card")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/connection-table-size", "small")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/show-selected-for-now-node", "true")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/low-latency", "555")?;
        wait_stored_raw(b, p, origin, "nodekeep-rust-b/proxies-v1/medium-latency", "999")?;
        let map = stored_map(b, p, origin)?;
        for old in [
            "nodekeep-rust-b/proxies-v1/use-connecticon-card",
            "nodekeep-rust-b/proxies-v1/connecticon-table-size",
            "nodekeep-rust-b/proxies-v1/show-seleted-for-now-node",
            "nodekeep-rust-b/proxies-v1/legacy-removed-setting",
        ] {
            check(!map.contains_key(old), format!("old setting key still stored: {old}"))?;
        }
        let connections = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(
            connections["mode"] == json!("card"),
            format!("connections-v1 mode after old import is {:?}", connections["mode"]),
        )?;
        let mut rows = vec![get_version(true, 0, 1, 1)];
        rows.extend(streams(1));
        check_mock_requests(primary, &rows, "E4 primary")?;
        audit(b, p, mark, primary, None, &[], "E4")?;
        remove_settings_fixture("old-version.json")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 3,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    let close_result = b.close();
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if let Err(e) = verify_settings_profile_removed(&profile) {
        failures.push(format!("profile cleanup: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("settings_export_import: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}

#[test]
#[ignore = "one registered Chrome launch"]
fn settings_reset_defaults() -> Result<()> {
    let site = Arc::new(package("base")?);
    let mut b = Browser::launch()?;
    let profile = settings_profile_root()?;
    let mut failures: Vec<String> = Vec::new();
    let mut run = |name: &str, setup: SettingsSetup,
        scenario: Box<dyn FnOnce(&mut Browser, &Page, &mock::Mock, Option<&mock::Mock>, &str, usize) -> Result<Expected>>| {
        match run_settings_case(&mut b, &site, base_state(), setup, scenario) {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                println!("FAIL {name}: {e}");
                failures.push(format!("{name}: {e}"));
            }
        }
    };

    run("reset_cancel_no_change", SettingsSetup {
        route: CONFIG_ROUTE,
        extra_settings: EXPORT_SEED,
        second: None,
        end: SettingsEnd::Online,
        allowed_9090: (0, 0),
        uses_download: false,
    }, Box::new(|b, p, primary, _, origin, mark| {
        let before = raw_settings_snapshot(b, p, origin)?;
        settings_click(b, p, "#config", &[], false)?;
        wait_present(b, p, "#st-config[open]")?;
        settings_click(b, p, "#st-config [data-action=reset-settings]", &["#st-config"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Reset settings")?;
        wait_text_contains(b, p, "#shared-confirm", "Reset settings and keep backends?")?;
        settings_click(b, p, "#shared-confirm [data-close-dialog]", &["#st-config", "#shared-confirm"], false)?;
        wait_absent(b, p, "#shared-confirm[open]")?;
        wait_present(b, p, "#st-config[open]")?;
        let after = raw_settings_snapshot(b, p, origin)?;
        check_settings_unchanged(&before, &after, "R1 reset cancel")?;
        wait_text(b, p, "#font-trigger", "SystemUI")?;
        wait_text(b, p, "#emoji-trigger", "noto-color-emoji")?;
        check_mock_requests(primary, &[], "R1 primary")?;
        audit(b, p, mark, primary, None, &[], "R1")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 2,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    run("reset_confirm_defaults_keeps_backends_history_cache", SettingsSetup {
        route: CONFIG_ROUTE,
        extra_settings: RESET_SEED,
        second: None,
        end: SettingsEnd::Online,
        allowed_9090: (0, 0),
        uses_download: false,
    }, Box::new(|b, p, primary, _, origin, mark| {
        let old_endpoint = primary_endpoint(primary);
        settings_click(b, p, "#config", &[], false)?;
        wait_present(b, p, "#st-config[open]")?;
        settings_click(b, p, "#st-config [data-action=reset-settings]", &["#st-config"], false)?;
        wait_present(b, p, "#shared-confirm[open]")?;
        wait_text_contains(b, p, "#shared-confirm", "Reset settings and keep backends?")?;
        let before_opens = settings_opens(primary)?;
        settings_click(b, p, "#shared-confirm [data-confirm]", &["#st-config", "#shared-confirm"], false)?;
        wait_settings_reload(b, p, primary, 3, &before_opens)?;
        let prefs = wait_stored_prefs(b, p, origin, "reset defaults prefs", |prefs| {
            prefs.backends.len() == 1
                && prefs.backends[0].id == "synthetic-backend"
                && prefs.backends[0].endpoint == old_endpoint
                && prefs.backends[0].label.as_deref() == Some("Synthetic")
                && prefs.backends[0].password_matches(SYNTHETIC_SECRET)
                && prefs.active_id.as_deref() == Some("synthetic-backend")
                && !prefs.has_language
                && !prefs.has_theme
        })?;
        check_backend(
            &prefs,
            0,
            "synthetic-backend",
            &old_endpoint,
            "Synthetic",
            SYNTHETIC_SECRET,
            "R2 kept backend",
        )?;
        let map = stored_map(b, p, origin)?;
        for key in [
            "nodekeep-rust-b/proxies-v1/low-latency",
            "nodekeep-rust-b/proxies-v1/medium-latency",
            "nodekeep-rust-b/proxies-v1/font",
            "nodekeep-rust-b/proxies-v1/emoji",
        ] {
            check(!map.contains_key(key), format!("slot still present after reset: {key}"))?;
        }
        let connections = stored_json(b, p, origin, "nodekeep-rust-b/connections-v1")?;
        check(
            connections == json!({"history":["conn-old"]}),
            format!("connections-v1 after reset: {connections}"),
        )?;
        let logs = stored_json(b, p, origin, "nodekeep-rust-b/logs-v1")?;
        check(
            logs == json!({"history":["log-old"]}),
            format!("logs-v1 after reset: {logs}"),
        )?;
        let cache = stored_json(b, p, origin, "nodekeep-rust-b/proxies-v1/cache/collapse-group-map")?;
        check(cache == json!({"Proxy":false}), format!("cache after reset: {cache}"))?;
        check(
            map.get("nodekeep-rust-b/traffic-order-v1").map(String::as_str) == Some("1"),
            "traffic-order marker lost after reset",
        )?;
        wait_present(b, p, "#font option[value='MiSans'][selected]")?;
        wait_present(b, p, "#emoji option[value='twemoji'][selected]")?;
        wait_text(b, p, "#backend-name", "Synthetic")?;
        let mut rows = vec![get_version(true, 0, 1, 1)];
        rows.extend(streams(1));
        check_mock_requests(primary, &rows, "R2 primary")?;
        audit(b, p, mark, primary, None, &[], "R2")?;
        Ok(Expected {
            methods: SETTINGS_METHODS,
            documents: 3,
            disconnects: ExpectedDisconnects::None,
        })
    }));

    let close_result = b.close();
    if let Err(e) = close_result {
        failures.push(format!("browser close: {e}"));
    }
    if let Err(e) = verify_settings_profile_removed(&profile) {
        failures.push(format!("profile cleanup: {e}"));
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(bad(&format!("settings_reset_defaults: {} scenario failure(s):\n{}", failures.len(), failures.join("\n"))))
    }
}
