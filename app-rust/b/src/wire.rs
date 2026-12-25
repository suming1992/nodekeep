use prost::Message;

// daemon/started_service.proto, as reflected in src/gen/daemon/started_service_pb.ts.
pub const SERVICE: &str = "/daemon.StartedService";
pub const CONTENT_TYPE: &str = "application/grpc-web+proto";
pub const EMPTY_REQUEST: [u8; 5] = [0; 5];

#[derive(Message)]
pub struct Version {
    #[prost(string, tag = "1")]
    pub version: String,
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

#[derive(Message)]
pub struct Groups {
    #[prost(message, repeated, tag = "1")]
    pub groups: Vec<Group>,
}

#[derive(Message)]
pub struct Group {
    #[prost(string, tag = "1")]
    pub tag: String,
    #[prost(string, tag = "4")]
    pub selected: String,
}

#[derive(Message)]
pub struct Status {
    #[prost(bool, tag = "5")]
    pub traffic_available: bool,
    #[prost(uint64, tag = "6")]
    pub upload: u64,
    #[prost(uint64, tag = "7")]
    pub download: u64,
}

#[derive(Message)]
pub struct ConnectionEvents {
    #[prost(message, repeated, tag = "1")]
    pub events: Vec<ConnectionEvent>,
    #[prost(bool, tag = "2")]
    pub reset: bool,
}

#[derive(Message)]
pub struct ConnectionEvent {
    #[prost(int32, tag = "1")]
    pub kind: i32,
    #[prost(string, tag = "2")]
    pub id: String,
    #[prost(message, optional, tag = "3")]
    pub connection: Option<ConnectionRow>,
    #[prost(uint64, tag = "4")]
    pub upload: u64,
    #[prost(uint64, tag = "5")]
    pub download: u64,
}

#[derive(Message)]
pub struct ConnectionRow {
    #[prost(string, tag = "1")]
    pub id: String,
    #[prost(string, tag = "7")]
    pub destination: String,
    #[prost(string, tag = "8")]
    pub domain: String,
    #[prost(uint64, tag = "16")]
    pub upload: u64,
    #[prost(uint64, tag = "17")]
    pub download: u64,
}
