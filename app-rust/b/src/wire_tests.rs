use std::collections::{BTreeMap, BTreeSet};
use std::fs;

// 协议文件里与 wire.rs 名称不同的消息，在这里逐项列出。
const MESSAGE_NAMES: &[(&str, &[&str])] = &[
    ("LogMessage", &["Log.Message"]),
    ("ConnectionRow", &["Connection"]),
    ("Interval", &["SubscribeStatusRequest", "SubscribeConnectionsRequest"]),
    ("Outbounds", &["OutboundList"]),
    ("SelectOutbound", &["SelectOutboundRequest"]),
    ("UrlTest", &["URLTestRequest"]),
];

// 蛇形/驼峰换算或名称确实不同的字段，在这里逐项列出 wire 字段对应的协议字段。
const FIELD_NAMES: &[(&str, &str, &str)] = &[
    ("Version", "api", "apiVersion"),
    ("Groups", "groups", "group"),
    ("Group", "kind", "type"),
    ("GroupItem", "kind", "type"),
    ("GroupItem", "time", "urlTestTime"),
    ("GroupItem", "delay", "urlTestDelay"),
    ("Status", "upload_total", "uplinkTotal"),
    ("Status", "download_total", "downlinkTotal"),
    ("Status", "traffic_available", "trafficAvailable"),
    ("Status", "upload", "uplink"),
    ("Status", "download", "downlink"),
    ("ConnectionEvent", "kind", "type"),
    ("ConnectionEvent", "uplink_delta", "uplinkDelta"),
    ("ConnectionEvent", "downlink_delta", "downlinkDelta"),
    ("ConnectionEvent", "closed_at", "closedAt"),
    ("ConnectionRow", "inbound_type", "inboundType"),
    ("ConnectionRow", "ip_version", "ipVersion"),
    ("ConnectionRow", "from_outbound", "fromOutbound"),
    ("ConnectionRow", "created_at", "createdAt"),
    ("ConnectionRow", "closed_at", "closedAt"),
    ("ConnectionRow", "uplink_total", "uplinkTotal"),
    ("ConnectionRow", "downlink_total", "downlinkTotal"),
    ("ConnectionRow", "outbound_type", "outboundType"),
    ("ConnectionRow", "chain_list", "chainList"),
    ("ConnectionRow", "process_info", "processInfo"),
    ("ProcessInfo", "process_id", "processId"),
    ("ProcessInfo", "user_id", "userId"),
    ("ProcessInfo", "user_name", "userName"),
    ("ProcessInfo", "process_path", "processPath"),
    ("ProcessInfo", "package_names", "packageNames"),
    ("Outbounds", "items", "outbounds"),
    ("SelectOutbound", "group", "groupTag"),
    ("SelectOutbound", "outbound", "outboundTag"),
    ("UrlTest", "outbound", "outboundTag"),
];

// wire.rs 只有 SERVICE 路径常量；面板各模块直接用字符串传方法名，这里列出源码位置并核对协议 RPC。
const METHOD_SITES: &[(&str, &str, &str)] = &[
    ("GetVersion", "transport.rs", "/GetVersion"),
    ("CloseConnection", "transport.rs", r#""CloseConnection""#),
    ("CloseAllConnections", "transport.rs", r#""CloseAllConnections""#),
    ("SelectOutbound", "proxies.rs", r#""SelectOutbound""#),
    ("URLTest", "proxies.rs", r#""URLTest""#),
    ("SubscribeOutbounds", "session.rs", r#""SubscribeOutbounds""#),
    ("SubscribeGroups", "session.rs", r#""SubscribeGroups""#),
    ("SubscribeStatus", "session.rs", r#""SubscribeStatus""#),
    ("SubscribeConnections", "session.rs", r#""SubscribeConnections""#),
    ("SubscribeLog", "session.rs", r#""SubscribeLog""#),
];

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Num(i64),
    Sym(char),
    Str(String),
}

fn tokenize(text: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '/' {
            chars.next();
            if matches!(chars.peek(), Some('/')) {
                while let Some(n) = chars.next() {
                    if n == '\n' {
                        break;
                    }
                }
            } else if matches!(chars.peek(), Some('*')) {
                chars.next();
                while let Some(n) = chars.next() {
                    if n == '*' && matches!(chars.peek(), Some('/')) {
                        chars.next();
                        break;
                    }
                }
            } else {
                panic!("unexpected slash in proto");
            }
        } else if c.is_ascii_alphabetic() || c == '_' || c == '.' {
            let mut s = String::new();
            while let Some(&n) = chars.peek() {
                if n.is_ascii_alphanumeric() || n == '_' || n == '.' {
                    s.push(n);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Ident(s));
        } else if c.is_ascii_digit() || c == '-' {
            let mut s = String::new();
            if c == '-' {
                s.push('-');
                chars.next();
            }
            while let Some(&n) = chars.peek() {
                if n.is_ascii_digit() {
                    s.push(n);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Num(s.parse().unwrap()));
        } else if c == '"' {
            chars.next();
            let mut s = String::new();
            while let Some(n) = chars.next() {
                match n {
                    '"' => break,
                    '\\' => {
                        if let Some(e) = chars.next() {
                            s.push(e);
                        }
                    }
                    _ => s.push(n),
                }
            }
            out.push(Tok::Str(s));
        } else if "{}[]=;,()<>".contains(c) {
            chars.next();
            out.push(Tok::Sym(c));
        } else {
            panic!("unexpected proto character {c:?}");
        }
    }
    out
}

#[derive(Debug)]
struct ProtoField {
    name: String,
    number: i64,
    typ: String,
    repeated: bool,
    optional: bool,
}

#[derive(Debug, Default)]
struct ProtoMessage {
    fields: BTreeMap<String, ProtoField>,
}

#[derive(Debug)]
struct Proto {
    package: String,
    service: String,
    rpcs: BTreeSet<String>,
    messages: BTreeMap<String, ProtoMessage>,
    enums: BTreeMap<String, BTreeMap<String, i64>>,
}

impl Proto {
    fn resolve_message(&self, scope: &str, name: &str) -> Option<String> {
        if self.messages.contains_key(name) {
            return Some(name.to_owned());
        }
        let mut scoped = scope;
        loop {
            let candidate = format!("{scoped}.{name}");
            if self.messages.contains_key(&candidate) {
                return Some(candidate);
            }
            let (parent, _) = scoped.rsplit_once('.')?;
            scoped = parent;
        }
    }

    fn is_enum(&self, scope: &str, name: &str) -> bool {
        if self.enums.contains_key(name) {
            return true;
        }
        let mut scoped = scope;
        loop {
            if self.enums.contains_key(&format!("{scoped}.{name}")) {
                return true;
            }
            let Some((parent, _)) = scoped.rsplit_once('.') else {
                return false;
            };
            scoped = parent;
        }
    }
}

struct ProtoParser {
    toks: Vec<Tok>,
    pos: usize,
    out: Proto,
}

impl ProtoParser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Tok {
        let tok = self.toks[self.pos].clone();
        self.pos += 1;
        tok
    }

    fn ident(&mut self) -> String {
        match self.next() {
            Tok::Ident(s) => s,
            t => panic!("expected ident, got {t:?}"),
        }
    }

    fn sym(&mut self, c: char) {
        match self.next() {
            Tok::Sym(x) if x == c => {}
            t => panic!("expected {c}, got {t:?}"),
        }
    }

    fn eat_sym(&mut self, c: char) -> bool {
        if matches!(self.peek(), Some(Tok::Sym(x)) if *x == c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn skip_to_semi(&mut self) {
        loop {
            if matches!(self.next(), Tok::Sym(';')) {
                break;
            }
        }
    }

    fn skip_braces(&mut self) {
        let mut depth = 1usize;
        loop {
            match self.next() {
                Tok::Sym('{') => depth += 1,
                Tok::Sym('}') => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
    }

    fn parse(mut self) -> Proto {
        while let Some(tok) = self.peek().cloned() {
            match tok {
                Tok::Sym(';') => {
                    self.next();
                }
                Tok::Ident(kw) => {
                    self.next();
                    match kw.as_str() {
                        "syntax" | "import" | "option" => self.skip_to_semi(),
                        "package" => {
                            self.out.package = self.ident();
                            self.sym(';');
                        }
                        "message" => {
                            let name = self.ident();
                            self.parse_message(&name);
                        }
                        "enum" => {
                            let name = self.ident();
                            self.parse_enum(&name);
                        }
                        "service" => {
                            self.out.service = self.ident();
                            self.parse_service();
                        }
                        other => panic!("unexpected proto keyword: {other}"),
                    }
                }
                t => panic!("unexpected proto token: {t:?}"),
            }
        }
        self.out
    }

    fn parse_message(&mut self, full: &str) {
        self.out.messages.entry(full.to_owned()).or_default();
        self.sym('{');
        loop {
            if self.eat_sym('}') {
                break;
            }
            match self.next() {
                Tok::Ident(kw) if kw == "message" => {
                    let name = self.ident();
                    self.parse_message(&format!("{full}.{name}"));
                }
                Tok::Ident(kw) if kw == "enum" => {
                    let name = self.ident();
                    self.parse_enum(&format!("{full}.{name}"));
                }
                Tok::Ident(kw) if kw == "oneof" => {
                    let _ = self.ident();
                    self.sym('{');
                    loop {
                        if self.eat_sym('}') {
                            break;
                        }
                        match self.next() {
                            Tok::Ident(first) => {
                                let field = self.parse_field_rest(first);
                                self.out.messages.get_mut(full).unwrap()
                                    .fields.insert(field.name.clone(), field);
                            }
                            other => panic!("unexpected token in oneof {full}: {other:?}"),
                        }
                    }
                }
                Tok::Ident(kw) if kw == "reserved" || kw == "option" => {
                    self.skip_to_semi();
                }
                Tok::Ident(first) => {
                    let field = self.parse_field_rest(first);
                    self.out.messages.get_mut(full).unwrap()
                        .fields.insert(field.name.clone(), field);
                }
                other => panic!("unexpected token in message {full}: {other:?}"),
            }
        }
    }

    fn parse_field_rest(&mut self, first: String) -> ProtoField {
        let (label, mut typ) = if matches!(first.as_str(), "repeated" | "optional" | "required") {
            (first, self.ident())
        } else {
            (String::new(), first)
        };
        if typ == "map" {
            self.sym('<');
            let key = self.ident();
            self.sym(',');
            let value = self.ident();
            self.sym('>');
            typ = format!("map<{key},{value}>");
        }
        let name = self.ident();
        self.sym('=');
        let number = match self.next() {
            Tok::Num(n) => n,
            t => panic!("expected field number, got {t:?}"),
        };
        if self.eat_sym('[') {
            let mut depth = 1usize;
            loop {
                match self.next() {
                    Tok::Sym('[') => depth += 1,
                    Tok::Sym(']') => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        self.sym(';');
        ProtoField {
            name,
            number,
            typ,
            repeated: label == "repeated",
            optional: label == "optional",
        }
    }

    fn parse_enum(&mut self, full: &str) {
        self.out.enums.insert(full.to_owned(), BTreeMap::new());
        self.sym('{');
        loop {
            if self.eat_sym('}') {
                break;
            }
            match self.next() {
                Tok::Ident(kw) if kw == "option" || kw == "reserved" => {
                    self.skip_to_semi();
                }
                Tok::Ident(name) => {
                    self.sym('=');
                    let number = match self.next() {
                        Tok::Num(n) => n,
                        t => panic!("expected enum number, got {t:?}"),
                    };
                    self.sym(';');
                    self.out.enums.get_mut(full).unwrap().insert(name, number);
                }
                other => panic!("unexpected token in enum {full}: {other:?}"),
            }
        }
    }

    fn parse_service(&mut self) {
        self.sym('{');
        loop {
            if self.eat_sym('}') {
                break;
            }
            match self.next() {
                Tok::Ident(kw) if kw == "rpc" => {
                    let method = self.ident();
                    self.sym('(');
                    if matches!(self.peek(), Some(Tok::Ident(s)) if s == "stream") {
                        self.next();
                    }
                    let _request = self.ident();
                    self.sym(')');
                    assert_eq!(self.ident(), "returns");
                    self.sym('(');
                    if matches!(self.peek(), Some(Tok::Ident(s)) if s == "stream") {
                        self.next();
                    }
                    let _response = self.ident();
                    self.sym(')');
                    self.out.rpcs.insert(method);
                    if self.eat_sym('{') {
                        self.skip_braces();
                    } else {
                        self.sym(';');
                    }
                }
                Tok::Ident(kw) if kw == "option" => self.skip_to_semi(),
                Tok::Sym(';') => {}
                other => panic!("unexpected token in service: {other:?}"),
            }
        }
    }
}

fn parse_proto(text: &str) -> Proto {
    ProtoParser {
        toks: tokenize(text),
        pos: 0,
        out: Proto {
            package: String::new(),
            service: String::new(),
            rpcs: BTreeSet::new(),
            messages: BTreeMap::new(),
            enums: BTreeMap::new(),
        },
    }.parse()
}

#[derive(Debug)]
struct WireField {
    name: String,
    rust_type: String,
    kind: String,
    repeated: bool,
    optional: bool,
    tag: i64,
}

#[derive(Debug)]
struct WireMessage {
    name: String,
    fields: Vec<WireField>,
}

fn parse_wire(text: &str) -> Vec<WireMessage> {
    let mut messages = Vec::new();
    let mut current: Option<String> = None;
    let mut fields: Vec<WireField> = Vec::new();
    let mut derive_message = false;
    let mut pending_prost: Option<(String, bool, bool, i64)> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(name) = current.as_deref() {
            if line == "}" {
                messages.push(WireMessage {
                    name: name.to_owned(),
                    fields: std::mem::take(&mut fields),
                });
                current = None;
                pending_prost = None;
                continue;
            }
            if let Some(inner) = line.strip_prefix("#[prost(") {
                let inner = inner.strip_suffix(")]").expect("prost attribute");
                let mut kind = None;
                let mut repeated = false;
                let mut optional = false;
                let mut tag = None;
                for part in inner.split(',') {
                    let part = part.trim();
                    if part.starts_with("tag") {
                        let value = part.split_once('=').expect("tag value").1
                            .trim().trim_matches('"');
                        tag = Some(value.parse::<i64>().expect("tag number"));
                    } else if part == "repeated" {
                        repeated = true;
                    } else if part == "optional" {
                        optional = true;
                    } else if !part.is_empty() {
                        kind = Some(part.to_owned());
                    }
                }
                pending_prost = Some((
                    kind.expect("prost kind"),
                    repeated,
                    optional,
                    tag.expect("prost tag"),
                ));
            } else if let Some((kind, repeated, optional, tag)) = pending_prost.take() {
                let (field, typ) = line.strip_prefix("pub ")
                    .and_then(|rest| rest.split_once(':'))
                    .unwrap_or_else(|| panic!("expected pub field after prost, got {line:?}"));
                fields.push(WireField {
                    name: field.trim().to_owned(),
                    rust_type: typ.trim().trim_end_matches(',').trim().to_owned(),
                    kind,
                    repeated,
                    optional,
                    tag,
                });
            } else if line.starts_with("pub ") {
                panic!("wire field without prost attribute: {line}");
            }
            continue;
        }
        if line.starts_with("#[derive(") {
            let inner = line.strip_prefix("#[derive(").unwrap()
                .strip_suffix(")]").unwrap_or(line);
            derive_message = inner.split(',').map(str::trim)
                .any(|item| item == "Message" || item.ends_with("::Message"));
        } else if line.starts_with("#[") {
            continue;
        } else if let Some(rest) = line.strip_prefix("pub struct ") {
            if derive_message {
                assert!(fields.is_empty());
                current = Some(rest.trim_end_matches('{').trim().to_owned());
            }
            derive_message = false;
        } else if !line.is_empty() {
            derive_message = false;
        }
    }
    assert!(current.is_none(), "unterminated wire message");
    messages
}

fn wire_targets<'a>(name: &'a str) -> Vec<&'a str> {
    MESSAGE_NAMES.iter()
        .find(|(wire, _)| *wire == name)
        .map(|(_, targets)| targets.to_vec())
        .unwrap_or_else(|| vec![name])
}

fn wrapped<'a>(ty: &'a str, wrapper: &str) -> Option<&'a str> {
    ty.strip_prefix(wrapper)?.strip_suffix('>').map(str::trim)
}

fn is_scalar(typ: &str) -> bool {
    matches!(typ,
        "double" | "float" | "int32" | "int64" | "uint32" | "uint64"
        | "sint32" | "sint64" | "fixed32" | "fixed64" | "sfixed32" | "sfixed64"
        | "bool" | "string" | "bytes")
}

fn rust_base(kind: &str) -> &'static str {
    match kind {
        "string" => "String",
        "bool" => "bool",
        "int32" => "i32",
        "int64" => "i64",
        "uint32" => "u32",
        "uint64" => "u64",
        "bytes" => "Vec<u8>",
        other => panic!("unsupported wire prost type: {other}"),
    }
}

fn read_sources() -> (String, String) {
    let root = env!("CARGO_MANIFEST_DIR");
    let proto = fs::read_to_string(
        format!("{root}/../../vendor/sing-box/daemon/started_service.proto"))
        .expect("read started_service.proto");
    let wire = fs::read_to_string(format!("{root}/src/wire.rs"))
        .expect("read wire.rs");
    (proto, wire)
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn check_panel_enum_values(proto: &Proto) {
    let root = env!("CARGO_MANIFEST_DIR");
    let connection = proto.enums.get("ConnectionEventType")
        .expect("proto enum ConnectionEventType missing");
    for (name, value) in [
        ("CONNECTION_EVENT_NEW", 0),
        ("CONNECTION_EVENT_UPDATE", 1),
        ("CONNECTION_EVENT_CLOSED", 2),
    ] {
        assert_eq!(connection.get(name), Some(&value),
            "proto ConnectionEventType.{name} must be {value}");
    }
    let new = *connection.get("CONNECTION_EVENT_NEW").unwrap();
    let closed = *connection.get("CONNECTION_EVENT_CLOSED").unwrap();
    let connections = compact(&fs::read_to_string(format!("{root}/src/connections.rs"))
        .expect("read src/connections.rs"));
    let range = format!("!({new}..={closed}).contains(&event.kind)");
    assert!(connections.contains(&range),
        "src/connections.rs no longer rejects kinds outside proto ConnectionEventType {new}..={closed}, expected {range}");
    let closing = format!("letclosing=event.kind=={closed};");
    assert!(connections.contains(&closing),
        "src/connections.rs close check no longer matches proto CONNECTION_EVENT_CLOSED={closed}, expected {closing}");

    let log = proto.enums.get("LogLevel").expect("proto enum LogLevel missing");
    for (name, value) in [
        ("PANIC", 0),
        ("FATAL", 1),
        ("ERROR", 2),
        ("WARN", 3),
        ("INFO", 4),
        ("DEBUG", 5),
        ("TRACE", 6),
    ] {
        assert_eq!(log.get(name), Some(&value),
            "proto LogLevel.{name} must be {value}");
    }
    let logs = compact(&fs::read_to_string(format!("{root}/src/logs.rs"))
        .expect("read src/logs.rs"));
    let levels = "pubconstLEVELS:[&str;7]=[\"panic\",\"fatal\",\"error\",\"warning\",\"info\",\"debug\",\"trace\"];";
    assert!(logs.contains(levels),
        "src/logs.rs LEVELS order no longer matches proto LogLevel numeric values, expected {levels}");
    let settings = compact(&fs::read_to_string(format!("{root}/src/log_settings.rs"))
        .expect("read src/log_settings.rs"));
    let level = |name: &str| *log.get(name).unwrap();
    for (label, value) in [
        ("\"panic\"", level("PANIC")),
        ("\"fatal\"", level("FATAL")),
        ("\"error\"", level("ERROR")),
        ("\"warn\"|\"warning\"", level("WARN")),
        ("\"debug\"", level("DEBUG")),
        ("\"trace\"", level("TRACE")),
        ("_", level("INFO")),
    ] {
        let expected = format!("{label}=>Some({value})");
        assert!(settings.contains(&expected),
            "src/log_settings.rs threshold no longer matches proto LogLevel, expected {expected}");
    }
}

#[test]
fn wire_messages_match_proto() {
    let (proto_text, wire_text) = read_sources();
    let proto = parse_proto(&proto_text);
    let wires = parse_wire(&wire_text);
    assert!(!wires.is_empty());
    assert_eq!(
        wire_text.lines().filter(|line| line.trim_start().starts_with("#[prost(")).count(),
        wires.iter().map(|m| m.fields.len()).sum::<usize>(),
        "wire.rs has prost fields outside parsed Message structs"
    );
    let mut mapped_messages = BTreeSet::new();
    for (wire, targets) in MESSAGE_NAMES {
        assert!(mapped_messages.insert(*wire), "duplicate message mapping for wire::{wire}");
        assert!(wires.iter().any(|m| m.name == *wire),
            "message mapping references missing wire::{wire}");
        for target in *targets {
            assert!(proto.messages.contains_key(*target),
                "wire::{wire} maps to missing proto message {target}");
        }
    }
    let mut mapped_fields = BTreeSet::new();
    for (wire_msg, wire_field, proto_field) in FIELD_NAMES {
        assert!(mapped_fields.insert((*wire_msg, *wire_field)),
            "duplicate field mapping for wire::{wire_msg}.{wire_field}");
        assert_ne!(wire_field, proto_field,
            "field mapping is an identity for wire::{wire_msg}.{wire_field}");
        let message = wires.iter().find(|m| m.name == *wire_msg)
            .unwrap_or_else(|| panic!("field mapping references missing wire::{wire_msg}"));
        assert!(message.fields.iter().any(|f| f.name == *wire_field),
            "field mapping references missing wire::{wire_msg}.{wire_field}");
    }
    for message in &wires {
        let mut targets = wire_targets(&message.name);
        targets.sort();
        targets.dedup();
        for target in targets {
            let proto_message = proto.messages.get(target)
                .unwrap_or_else(|| panic!("wire::{} has no proto message {target}", message.name));
            for field in &message.fields {
                let proto_name = FIELD_NAMES.iter()
                    .find(|(m, f, _)| *m == message.name && *f == field.name)
                    .map(|(_, _, proto)| *proto)
                    .unwrap_or(field.name.as_str());
                let proto_field = proto_message.fields.get(proto_name)
                    .unwrap_or_else(|| panic!(
                        "wire::{}.{}: proto {target}.{proto_name} not found",
                        message.name, field.name));
                let where_ = format!("wire::{}.{}", message.name, field.name);
                assert_eq!(field.tag, proto_field.number,
                    "{where_}: tag {} != proto {target}.{proto_name} tag {}",
                    field.tag, proto_field.number);
                assert_eq!(field.repeated, proto_field.repeated,
                    "{where_}: repeated {} != proto {target}.{proto_name} repeated {}",
                    field.repeated, proto_field.repeated);
                if let Some(proto_type) = proto.resolve_message(target, &proto_field.typ) {
                    assert_eq!(field.kind, "message",
                        "{where_}: wire kind {} but proto {target}.{proto_name} is message {proto_type}",
                        field.kind);
                    assert!(!proto_field.optional,
                        "{where_}: proto {target}.{proto_name} is optional message");
                    if proto_field.repeated {
                        assert!(!field.optional,
                            "{where_}: repeated message field marked optional");
                    } else {
                        assert!(field.optional,
                            "{where_}: singular message field must be Option (optional)");
                    }
                    let inner = if field.repeated {
                        wrapped(&field.rust_type, "Vec<")
                    } else if field.optional {
                        wrapped(&field.rust_type, "Option<")
                    } else {
                        Some(field.rust_type.as_str())
                    }.unwrap_or_else(|| panic!(
                        "{where_}: rust type {} does not match message flags", field.rust_type));
                    assert!(wires.iter().any(|m| m.name == inner)
                        || MESSAGE_NAMES.iter().any(|(n, _)| *n == inner),
                        "{where_}: inner type {inner} is not a wire message");
                    let mapped = wire_targets(inner);
                    assert!(mapped.iter().any(|m| *m == proto_type),
                        "{where_}: field type {inner} maps to {mapped:?}, proto {target}.{proto_name} is {proto_type}");
                } else if proto.is_enum(target, &proto_field.typ) {
                    assert_eq!(field.kind, "int32",
                        "{where_}: wire kind {} for enum proto {target}.{proto_name} ({})",
                        field.kind, proto_field.typ);
                    assert_eq!(field.optional, proto_field.optional,
                        "{where_}: optional {} != proto {target}.{proto_name} optional {}",
                        field.optional, proto_field.optional);
                    let expected = match (field.repeated, field.optional) {
                        (true, _) => "Vec<i32>",
                        (false, true) => "Option<i32>",
                        (false, false) => "i32",
                    };
                    assert_eq!(field.rust_type, expected,
                        "{where_}: rust type {} != {expected}", field.rust_type);
                } else if is_scalar(&proto_field.typ) {
                    assert_eq!(field.kind, proto_field.typ,
                        "{where_}: wire kind {} != proto {target}.{proto_name} type {}",
                        field.kind, proto_field.typ);
                    assert_eq!(field.optional, proto_field.optional,
                        "{where_}: optional {} != proto {target}.{proto_name} optional {}",
                        field.optional, proto_field.optional);
                    let base = rust_base(&field.kind);
                    let expected = match (field.repeated, field.optional) {
                        (true, _) => format!("Vec<{base}>"),
                        (false, true) => format!("Option<{base}>"),
                        (false, false) => base.to_owned(),
                    };
                    assert_eq!(field.rust_type, expected,
                        "{where_}: rust type {} != {expected}", field.rust_type);
                } else {
                    panic!("{where_}: unsupported proto type {} at {target}.{proto_name}",
                        proto_field.typ);
                }
            }
        }
    }
    check_panel_enum_values(&proto);
}

#[test]
fn wire_service_matches_proto() {
    let (proto_text, _) = read_sources();
    let proto = parse_proto(&proto_text);
    assert!(!proto.package.is_empty(), "proto package missing");
    assert!(!proto.service.is_empty(), "proto service missing");
    assert_eq!(crate::wire::SERVICE, format!("/{}.{}", proto.package, proto.service),
        "wire::SERVICE does not match proto package and service");
    let root = env!("CARGO_MANIFEST_DIR");
    for (method, file, marker) in METHOD_SITES {
        assert!(proto.rpcs.contains(*method),
            "method {method} is not an RPC in proto service {}", proto.service);
        let source = fs::read_to_string(format!("{root}/src/{file}"))
            .unwrap_or_else(|e| panic!("read src/{file}: {e}"));
        assert!(source.contains(*marker),
            "src/{file} does not contain method {method} marker {marker:?}");
    }
}
