use super::{mock::*, websocket as ws, wire::*, *};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpStream},
    fs,
};
fn post(port: u16, name: &str, data: &[u8]) -> Result<BufReader<TcpStream>> {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    write!(
        s,
        "POST {SERVICE}/{name} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: {CONTENT_TYPE}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        data.len()
    )?;
    for bytes in data.chunks(3) {
        s.write_all(bytes)?;
    }
    Ok(BufReader::new(s))
}
fn chunk(s: &mut impl BufRead) -> Result<Vec<u8>> {
    let mut line = String::new();
    s.read_line(&mut line)?;
    let size = usize::from_str_radix(line.trim(), 16).map_err(Error::other)?;
    assert!(size < 8 << 20);
    let mut b = vec![0; size];
    s.read_exact(&mut b)?;
    let mut end = [0; 2];
    s.read_exact(&mut end)?;
    assert_eq!(& end, b"\r\n");
    Ok(b)
}
fn open(port: u16, method: &str) -> Result<BufReader<TcpStream>> {
    let mut r = ws::connect(port, &format!("{SERVICE}/{method}"), true)?;
    ws::send(
        r.get_mut(),
        true,
        2,
        b"content-type: application/grpc-web+proto\r\nx-grpc-web: 1\r\n",
    )?;
    ws::send(r.get_mut(), true, 2, &[0; 6])?;
    ws::send(r.get_mut(), true, 2, &[1])?;
    Ok(r)
}
fn message(s: &mut BufReader<TcpStream>) -> Result<(u8, Vec<u8>)> {
    let mut w = s.get_ref().try_clone()?;
    ws::receive(s, true, |op, b| ws::send(&mut w, true, op, b))
}
pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}
fn record(port: u16) -> Result<Vec<String>> {
    let mut rows = vec![];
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
        let mut r = post(port, name, &request)?;
        let (line, h) = head(&mut r)?;
        assert!(line.starts_with("HTTP/1.1 200 "));
        assert_eq!(h["content-type"], CONTENT_TYPE);
        if let Some(code) = h.get("grpc-status") {
            rows.push(format!("HTTP {name} < status={code} {}", h["grpc-message"]));
            continue;
        }
        let mut b = vec![];
        r.read_to_end(&mut b)?;
        for (flag, payload) in frames(&b)? {
            rows.push(format!("HTTP {name} < {}", hex(& frame(flag, payload))))
        }
    }
    for name in [
        "SubscribeGroups",
        "SubscribeStatus",
        "SubscribeConnections",
        "SubscribeOutbounds",
    ] {
        let mut r = post(port, name, &EMPTY_REQUEST)?;
        let (_, h) = head(&mut r)?;
        assert_eq!(h["transfer-encoding"], "chunked");
        let b = chunk(&mut r)?;
        assert_eq!(frames(& b) ?.len(), 1);
        rows.push(format!("HTTP {name} > 0000000000"));
        rows.push(format!("HTTP {name} < {}", hex(& b)));
        drop(r);
        let mut r = open(port, name)?;
        rows.push(
            format!(
                "WS {name} > 02 {}",
                hex(b"content-type: application/grpc-web+proto\r\nx-grpc-web: 1\r\n")
            ),
        );
        rows.push(format!("WS {name} > 02 000000000000"));
        rows.push(format!("WS {name} > 02 01"));
        let (op, data) = message(&mut r)?;
        assert_eq!((op,& data), (2,& b));
        rows.push(format!("WS {name} < {op:02x} {}", hex(& data)));
        ws::send(r.get_mut(), true, 8, &[])?;
        rows.push(format!("WS {name} > 08"));
        let (op, data) = message(&mut r)?;
        assert_eq!(op, 8);
        rows.push(format!("WS {name} < {op:02x} {}", hex(& data)));
    }
    Ok(rows)
}
#[test]
fn standards() -> Result<()> {
    assert_eq!(
        hex(& frame(0,& Version { version : "1.12.0".into(), api : 1 }
        .encode_to_vec())), "000000000a0a06312e31322e301001"
    );
    assert_eq!(hex(& trailer(0, "")), "8000000010677270632d7374617475733a20300d0a");
    assert_eq!(
        hex(& frame(0,& Log { reset : true, messages : vec![LogMessage { level : 4,
        message : "A".into() }] } .encode_to_vec())), "00000000090a0508041201411001"
    );
    assert_eq!(
        frames(& [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 7]) ?, vec![(0,& [] [..]), (0,& [7]
        [..])]
    );
    assert!(frames(& [0, 0, 0, 0, 3, 1]).is_err());
    let mut fragmented = &[2, 1, 7, 137, 1, 4, 128, 1, 8][..];
    let mut pong = false;
    assert_eq!(
        ws::receive(& mut fragmented, true,| op, b | { pong = op == 10 && b == [4];
        Ok(()) }) ?, (2, vec![7, 8])
    );
    assert!(pong);
    Ok(())
}
#[test]
#[ignore = "requires local guard"]
fn protocol() -> Result<()> {
    let mut empty = State::default();
    empty.connections.clear();
    let mock = Mock::start(empty, None)?;
    let mut rows = record(mock.server.port)?;
    drop(mock);
    let mut state = State::default();
    state.connections = vec![ConnectionRow {
        id: "sim-1".into(), domain: "sim-alpha.test".into(), downlink: 120000,
        rule: "rule-sim".into(), ..Default::default()
    }];
    let mock = Mock::start(state, None)?;
    rows.extend(pushed_frames(mock.server.port, Some(&mock))?);
    check_rows(rows);
    Ok(())
}

// Captured independently from the legacy server, with empty close payloads
// represented by the opcode alone (no trailing space).
pub(super) fn check_rows(rows: Vec<String>) {
    let expected = include_str!("golden.txt").lines().collect::<Vec<_>>();
    assert_eq!(expected.len(), 73);
    assert_eq!(rows.len(), expected.len());
    for (i, (actual, reference)) in rows.iter().zip(expected).enumerate() {
        assert_eq!(actual.trim_end(), reference, "frame {}", i + 1);
    }
}
#[test]
#[ignore = "requires the isolated legacy server on 48186"]
fn compare_legacy() -> Result<()> {
    let mut empty = State::default();
    empty.connections.clear();
    let mock = Mock::start(empty, None)?;
    let legacy = record(48186)?;
    let rust = record(mock.server.port)?;
    for row in &legacy {
        println!("legacy {row}")
    }
    for row in &rust {
        println!("rust {row}")
    }
    assert_eq!(legacy, rust);
    Ok(())
}
#[test]
#[ignore = "requires local guard"]
fn lifecycle() -> Result<()> {
    let mock = Mock::start(State::default(), None)?;
    let port = mock.server.port;
    let mut r = open(port, "SubscribeLog")?;
    wait_for(
        Duration::from_secs(2),
        Duration::from_millis(5),
        || Ok(mock.state.lock().unwrap().active("SubscribeLog") == 1),
    )?;
    let golden = [0, 0, 0, 0, 9, 10, 5, 8, 4, 18, 1, 65, 16, 1];
    {
        let mut st = mock.state.lock().unwrap();
        for b in golden.chunks(3) {
            st.push("SubscribeLog", Push::Bytes(b.to_vec()));
        }
        st.push("SubscribeLog", Push::Bytes(trailer(13, "bad stream")));
        st.push("SubscribeLog", Push::End);
    }
    let mut body = vec![];
    for _ in 0..5 {
        body.extend(message(&mut r)?.1)
    }
    assert_eq!(body, golden);
    assert_eq!(message(& mut r) ?.1, trailer(13, "bad stream"));
    assert_eq!(message(& mut r) ?.0, 8);
    let mut r = post(port, "SubscribeStatus", &EMPTY_REQUEST)?;
    head(&mut r)?;
    let b = chunk(&mut r)?;
    assert_eq!(Stats::decode(& b[5..]) ?.memory, 134217728);
    mock.state.lock().unwrap().push("SubscribeStatus", Push::End);
    assert!(chunk(& mut r) ?.is_empty());
    let mut r = post(port, "SubscribeLog", &EMPTY_REQUEST)?;
    head(&mut r)?;
    drop(r);
    wait_for(
        Duration::from_secs(2),
        Duration::from_millis(5),
        || Ok(mock.state.lock().unwrap().requests.last().unwrap().cancelled),
    )?;
    mock.state.lock().unwrap().delay = Duration::from_secs(2);
    drop(post(port, "GetVersion", &EMPTY_REQUEST)?);
    wait_for(
        Duration::from_secs(1),
        Duration::from_millis(5),
        || Ok(
            mock
                .state
                .lock()
                .unwrap()
                .requests
                .last()
                .is_some_and(|v| v.method == "GetVersion" && v.cancelled),
        ),
    )?;
    mock.state.lock().unwrap().token = Some("synthetic".into());
    let mut r = post(port, "GetVersion", &EMPTY_REQUEST)?;
    assert_eq!(head(& mut r) ?.1["grpc-status"], "16");
    let mut r = ws::connect(port, &format!("{SERVICE}/SubscribeLog"), true)?;
    ws::send(r.get_mut(), true, 1, b"authorization: Bearer wrong\r\n")?;
    assert_eq!(message(& mut r) ?.1, trailer(16, "Unauthenticated"));
    assert_eq!(message(& mut r) ?.0, 8);
    drop(mock);
    bind(Some(port))?;
    Ok(())
}
#[test]
#[ignore = "requires local guard"]
fn boundaries() -> Result<()> {
    let busy = bind(None)?;
    assert_eq!(busy.local_addr()?.ip(), Ipv4Addr::LOCALHOST);
    let port = busy.local_addr()?.port();
    assert!(bind(Some(port)).is_err());
    assert!(bind(Some(48099)).is_err());
    assert!(bind(Some(48200)).is_err());
    let server = Server::serve(
        None,
        |_| Response::new(200, "application/wasm", vec![77; 2 << 20]),
    )?;
    assert_ne!(port, server.port);
    let mut r = post(server.port, "large", &[])?;
    head(&mut r)?;
    let mut data = vec![];
    r.read_to_end(&mut data)?;
    assert_eq!(data, vec![77; 2 << 20]);
    let p = server.port;
    let _held = TcpStream::connect((Ipv4Addr::LOCALHOST, p))?;
    drop(server);
    bind(Some(p))?;
    println!("busy {port} skipped, {p} rebound, large response exact");
    let dir = std::path::PathBuf::from(
        format!("/private/tmp/nk-site-{}", std::process::id()),
    );
    fs::create_dir(&dir)?;
    let result = (|| {
        fs::write(dir.join("index.html"), "OK")?;
        let site = Site::load(&dir)?;
        assert_eq!(site.file("/", false).body, b"OK");
        assert_eq!(site.file("/absent", false).status, 404);
        assert_eq!(site.file("/absent", true).body, b"OK");
        for path in [
            "/../a",
            "/%2e%2e/a",
            "//a",
            "/%252e%252e/a",
            "/a%5cb",
            "/a%00b",
            "/a/./b",
        ] {
            assert_eq!(site.file(path, true).status, 403)
        }
        std::os::unix::fs::symlink("index.html", dir.join("link"))?;
        assert!(Site::load(& dir).is_err());
        fs::remove_file(dir.join("link"))?;
        fs::hard_link(dir.join("index.html"), dir.join("link"))?;
        assert!(Site::load(& dir).is_err());
        Ok(())
    })();
    fs::remove_dir_all(dir)?;
    result
}

#[test]
#[ignore = "requires local guard"]
fn mutations_and_abrupt_end() -> Result<()> {
    let mock = Mock::start(State::default(), None)?;
    let port = mock.server.port;
    let mut socket = ws::connect(port, &format!("{SERVICE}/SubscribeConnections"), true)?;
    ws::send(socket.get_mut(), true, 1, b"x-grpc-web: 1\r\n")?;
    ws::send(socket.get_mut(), true, 2, &[0, 0, 0])?;
    ws::send(socket.get_mut(), true, 2, &[0, 0, 0, 1])?;
    let (_, first) = message(&mut socket)?;
    let initial = ConnectionEvents::decode(&first[5..])?;
    assert_eq!(initial.events.len(), 2);
    let mut st = mock.state.lock().unwrap();
    st.events(ConnectionEvents {
        events: vec![ConnectionEvent {
            kind: 1, id: "conn-1".into(), uplink_delta: 17, ..Default::default()
        }], reset: false,
    }, true);
    assert_eq!(st.connections[0].uplink_total, 10017);
    assert!(st.disconnect("conn-1"));
    assert_eq!(st.closed.len(), 1);
    st.reset_connections();
    assert!(st.closed.is_empty() && st.connections.is_empty());
    st.push("SubscribeConnections", Push::Abort);
    drop(st);
    for expected in [1, 2] {
        let (_, bytes) = message(&mut socket)?;
        let batch = ConnectionEvents::decode(&bytes[5..])?;
        assert_eq!(batch.events[0].kind, expected);
    }
    assert_eq!(message(&mut socket)?.1, [0, 0, 0, 0, 2, 16, 1]);
    assert_eq!(message(&mut socket).unwrap_err().kind(), ErrorKind::UnexpectedEof);
    let request = frame(0, &UrlTest { outbound: "Node-A".into() }.encode_to_vec());
    for mode in [Mode::Unconfirmed, Mode::Fail(9, "fixture".into()), Mode::Confirm] {
        mock.state.lock().unwrap().url_test = mode.clone();
        let mut r = post(port, "URLTest", &request)?;
        let (_, h) = head(&mut r)?;
        assert_eq!(h.get("grpc-status").is_some(), matches!(mode, Mode::Fail(..)));
        let st = mock.state.lock().unwrap();
        assert_eq!(st.outbounds.items[0].delay == 321, mode == Mode::Confirm);
    }
    Ok(())
}

/// Replay the same initial row and two pushes over both transports.
fn pushed_frames(port: u16, local: Option<&Mock>) -> Result<Vec<String>> {
    let mut connections = post(port, "SubscribeConnections", &EMPTY_REQUEST)?;
    let mut logs = post(port, "SubscribeLog", &EMPTY_REQUEST)?;
    for response in [&mut connections, &mut logs] {
        let (line, headers) = head(response)?;
        assert!(line.starts_with("HTTP/1.1 200 "));
        assert_eq!(headers["transfer-encoding"], "chunked");
        assert_eq!(headers["content-type"], CONTENT_TYPE);
    }
    let mut ws_connections = open(port, "SubscribeConnections")?;
    let mut ws_logs = open(port, "SubscribeLog")?;
    let mut rows = Vec::new();
    let mut capture = |label: &str, http: &mut BufReader<TcpStream>,
                       socket: &mut BufReader<TcpStream>| -> Result<Vec<u8>> {
        let data = chunk(http)?;
        let (opcode, payload) = message(socket)?;
        rows.push(format!("HTTP {label} {}", hex(&data)));
        rows.push(format!("WS {label} {opcode:02x} {}", hex(&payload)));
        assert_eq!(opcode, 2);
        assert_eq!(payload, data);
        let decoded = frames(&data)?;
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].0, 0);
        Ok(decoded[0].1.to_vec())
    };
    let first = capture("initial", &mut connections, &mut ws_connections)?;
    assert_eq!(ConnectionEvents::decode(first.as_slice())?.events[0].id, "sim-1");
    if let Some(mock) = local {
        wait_for(Duration::from_secs(1), Duration::from_millis(5), || {
            Ok(mock.state.lock().unwrap().active("SubscribeLog") == 2)
        })?;
        let mut state = mock.state.lock().unwrap();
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
    let next = capture("new", &mut connections, &mut ws_connections)?;
    assert_eq!(ConnectionEvents::decode(next.as_slice())?.events[0].id, "sim-2");
    let logs = capture("logs", &mut logs, &mut ws_logs)?;
    assert_eq!(Log::decode(logs.as_slice())?.messages.len(), 3);
    for (name, mut socket) in [("connections", ws_connections), ("logs", ws_logs)] {
        ws::send(socket.get_mut(), true, 8, &[])?;
        let (op, bytes) = message(&mut socket)?;
        assert_eq!(op, 8);
        rows.push(format!("WS {name} close {op:02x} {}", hex(&bytes)));
    }
    Ok(rows)
}

#[test]
#[ignore = "requires the isolated legacy server on 48186 and timed pushes"]
fn compare_legacy_pushes() -> Result<()> {
    let legacy = pushed_frames(48186, None)?;
    let mut state = State::default();
    state.connections = vec![ConnectionRow {
        id: "sim-1".into(), domain: "sim-alpha.test".into(), downlink: 120000,
        rule: "rule-sim".into(), ..Default::default()
    }];
    let mock = Mock::start(state, None)?;
    let rust = pushed_frames(mock.server.port, Some(&mock))?;
    for row in &legacy { println!("legacy {row}"); }
    for row in &rust { println!("rust {row}"); }
    assert_eq!(legacy, rust);
    Ok(())
}
