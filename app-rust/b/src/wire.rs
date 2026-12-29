use prost::Message;

// daemon/started_service.proto, as reflected in src/gen/daemon/started_service_pb.ts.
pub const SERVICE: &str = "/daemon.StartedService";
pub const CONTENT_TYPE: &str = "application/grpc-web+proto";
pub const EMPTY_REQUEST: [u8; 5] = [0; 5];

#[derive(Message)]
pub struct Version {
    #[prost(string, tag = "1")]
    pub version: String,
    #[prost(int32, tag = "2")]
    pub api: i32,
}

#[derive(Message)]
pub struct Log {
    #[prost(message, repeated, tag = "1")]
    pub messages: Vec<LogMessage>,
    #[prost(bool, tag = "2")]
    pub reset: bool,
}

#[derive(Message)]
pub struct LogMessage {
    #[prost(int32, tag = "1")]
    pub level: i32,
    #[prost(string, tag = "2")]
    pub message: String,
}

pub fn status(data: &[u8]) -> Option<u16> {
    let text = std::str::from_utf8(data).ok()?;
    text.rsplit("\r\n").find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if !key.trim().eq_ignore_ascii_case("grpc-status") {
            return None;
        }
        Some(value.trim().parse().unwrap_or(2))
    })
}

#[derive(Clone, Message)]
pub struct Groups {
    #[prost(message, repeated, tag = "1")]
    pub groups: Vec<Group>,
}

#[derive(Clone, Message)]
pub struct Group {
    #[prost(string, tag = "1")]
    pub tag: String,
    #[prost(string, tag = "2")]
    pub kind: String,
    #[prost(bool, tag = "3")]
    pub selectable: bool,
    #[prost(string, tag = "4")]
    pub selected: String,
    #[prost(message, repeated, tag = "6")]
    pub items: Vec<GroupItem>,
}

#[derive(Clone, Message)]
pub struct GroupItem {
    #[prost(string, tag = "1")]
    pub tag: String,
    #[prost(string, tag = "2")]
    pub kind: String,
    #[prost(int64, tag = "3")]
    pub time: i64,
    #[prost(int32, tag = "4")]
    pub delay: i32,
}

#[derive(Message)]
pub struct Interval {
    #[prost(int64, tag = "1")]
    pub interval: i64,
}

#[derive(Message)]
pub struct Status {
    #[prost(uint64, tag = "1")]
    pub memory: u64,
    #[prost(int64, tag = "8")]
    pub upload_total: i64,
    #[prost(int64, tag = "9")]
    pub download_total: i64,
    #[prost(bool, tag = "5")]
    pub traffic_available: bool,
    #[prost(int64, tag = "6")]
    pub upload: i64,
    #[prost(int64, tag = "7")]
    pub download: i64,
}

#[derive(Message)]
pub struct ConnectionEvents {
    #[prost(message, repeated, tag = "1")]
    pub events: Vec<ConnectionEvent>,
    #[prost(bool, tag = "2")]
    pub reset: bool,
}

#[derive(Clone, Message, serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct ConnectionEvent {
    #[prost(int32, tag = "1")]
    pub kind: i32,
    #[prost(string, tag = "2")]
    pub id: String,
    #[prost(message, optional, tag = "3")]
    pub connection: Option<ConnectionRow>,
    #[prost(int64, tag = "4")]
    pub uplink_delta: i64,
    #[prost(int64, tag = "5")]
    pub downlink_delta: i64,
    #[prost(int64, tag = "6")]
    pub closed_at: i64,
}

#[derive(Clone, Message, serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct ConnectionRow {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "2")]
    pub inbound: String,
    #[prost(string, tag = "3")]
    pub inbound_type: String,
    #[prost(int32, tag = "4")]
    pub ip_version: i32,
    #[prost(string, tag = "5")]
    pub network: String,
    #[prost(string, tag = "6")]
    pub source: String,
    #[prost(string, tag = "7")]
    pub destination: String,
    #[prost(string, tag = "8")]
    pub domain: String,
    #[prost(string, tag = "9")]
    pub protocol: String,
    #[prost(string, tag = "10")]
    pub user: String,
    #[prost(string, tag = "11")]
    pub from_outbound: String,
    #[prost(int64, tag = "12")]
    pub created_at: i64,
    #[prost(int64, tag = "13")]
    pub closed_at: i64,
    #[prost(int64, tag = "14")]
    pub uplink: i64,
    #[prost(int64, tag = "15")]
    pub downlink: i64,
    #[prost(int64, tag = "16")]
    pub uplink_total: i64,
    #[prost(int64, tag = "17")]
    pub downlink_total: i64,
    #[prost(string, tag = "18")]
    pub rule: String,
    #[prost(string, tag = "19")]
    pub outbound: String,
    #[prost(string, tag = "20")]
    pub outbound_type: String,
    #[prost(string, repeated, tag = "21")]
    pub chain_list: Vec<String>,
    #[prost(message, optional, tag = "22")]
    pub process_info: Option<ProcessInfo>,
}

#[derive(Clone, Message, serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct ProcessInfo {
    #[prost(uint32, tag = "1")]
    pub process_id: u32,
    #[prost(int32, tag = "2")]
    pub user_id: i32,
    #[prost(string, tag = "3")]
    pub user_name: String,
    #[prost(string, tag = "4")]
    pub process_path: String,
    #[prost(string, repeated, tag = "5")]
    pub package_names: Vec<String>,
}

#[derive(Clone, Message, serde::Serialize)]
#[serde(rename_all="camelCase")]
pub struct CloseConnectionRequest {
    #[prost(string, tag = "1")]
    pub id: String,
}

#[derive(Message)]
pub struct Outbounds {
    #[prost(message, repeated, tag = "1")]
    pub items: Vec<GroupItem>,
}

#[derive(Message)]
pub struct SelectOutbound {
    #[prost(string, tag = "1")]
    pub group: String,
    #[prost(string, tag = "2")]
    pub outbound: String,
}

#[derive(Message)]
pub struct UrlTest {
    #[prost(string, tag = "1")]
    pub outbound: String,
}
