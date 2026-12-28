use crate::{wire::ConnectionRow as Row, settings::Language, logs::regex, sorting::Sort};
use serde::{Serialize, Deserialize};
use std::{collections::{BTreeMap, BTreeSet}, net::IpAddr};
pub const KEYS: [&str;
20] = ["close", "host", "type", "rule", "chains", "dl", "ul", "download", "upload", "time", "outbound", "process", "source", "port", "sniff", "destination", "geo", "addressType", "remote", "user"];
const EN: [&str;
20] = ["Close", "Host", "Type", "Rule", "Chains", "DL speed", "UL speed", "DL", "UL", "Connect time", "Outbound", "Process", "Source IP", "Source port", "Sniff host", "Resolved address", "GeoIP", "Resolved type", "Remote address", "Inbound user"];
const ZH: [&str;
20] = ["关闭", "主机", "类型", "规则", "代理链", "下载速度", "上传速度", "下载", "上传", "连接时间", "出站节点", "进程", "源IP", "源端口", "嗅探主机", "解析地址", "归属信息", "解析类型", "远端地址", "入站用户"];

pub fn title(k: &str, l: Language) -> &'static str {
    KEYS.iter().position(|v|*v == k).map(|i|l.text(EN[i], ZH[i])).unwrap_or("")
}

pub fn numeric(k: &str) -> bool {matches!(k, "dl"|"ul"|"download"|"upload")}

pub fn escape(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;") }

pub fn address(s: &str) -> (&str, &str) {
    if let Some((ip, p)) = s.rsplit_once(':') && (!ip.contains(':') || ip.ends_with(']')) {return (ip.trim_matches(['[', ']']), p)}
    (s.trim_matches(['[', ']']), "")
}

fn cidr(ip: IpAddr, key: &str) -> bool {
    let Some((net, bits)) = key.split_once('/') else {return false};
    let Ok(n) = bits.parse::<u32>() else {return false};
    match (ip, net.parse()) {
        (IpAddr::V4(a), Ok(IpAddr::V4(b))) => (u32::from(a)^u32::from(b)).leading_zeros()>=n,
        (IpAddr::V6(a), Ok(IpAddr::V6(b))) => (u128::from(a)^u128::from(b)).leading_zeros()>=n,
        _ => false
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Options {
    pub mode: String, pub closed_only: bool, pub quick: bool, pub exclude: String, pub hidden: bool,
    pub source_labels: Option<Vec<crate::log_settings::Label>>,
    pub labels: BTreeMap<String, String>, pub history: Option<Vec<String>>, pub full: bool, pub reverse: bool,
    pub columns: Vec<String>, pub widths: BTreeMap<String, i32>, pub pinned: BTreeMap<String, String>, pub manual: bool, pub small: bool,
    pub sorts: Vec<Sort>, pub groups: Vec<String>, pub expanded: BTreeSet<String>,
    pub lines: Vec<Vec<String>>, pub card_group: String, pub sort: String, pub desc: bool,
}

impl Default for Options {

    fn default() -> Self {
        Self {mode: "auto".into(), closed_only: false, quick: false, exclude: "direct|dns-out".into(), hidden: false, source_labels: None, labels: BTreeMap::new(), history: Some(vec![]), full: true, reverse: false,
            columns: KEYS[..10].iter().map(|s|s.to_string()).collect(), widths: BTreeMap::new(), pinned: BTreeMap::new(), manual: false, small: false, sorts: vec![], groups: vec![], expanded: BTreeSet::new(),
            lines: ["host time", "type download upload", "chains dl close"].map(|s|s.split_whitespace().map(String::from).collect()).to_vec(), card_group: String::new(), sort: "host".into(), desc: false}
    }
}

impl Options {

    pub fn migrate_labels(&mut self) {
        if self.source_labels.is_some() {return}
        let mut labels = Vec::new();
        for (backend, lines) in &self.labels {
            for (key, name) in lines.lines().filter_map(|line|line.split_once('=')) {
                if !key.is_empty() {
                    labels.push(crate::log_settings::Label {id:None,key:key.into(),label:name.into(),scope:Some(vec![backend.clone()])});
                }
            }
        }
        // Keep the old map untouched for rollback. An empty new list is authoritative.
        self.source_labels = Some(labels);
    }

    pub fn label(&self, ip: &str, backend: &str) -> String {
        if ip.is_empty() {return "Inner".into()}
        let bare = ip.split('%').next().unwrap_or(ip);
        let addr = bare.parse::<IpAddr>().ok();
        let rules = self.source_labels.as_deref().unwrap_or_default();
        for priority in 0..4 {
            for rule in rules {
                if rule.key.is_empty() || rule.label.is_empty() || rule.scope.as_ref().is_some_and(|ids|!ids.is_empty() && !ids.iter().any(|id|id==backend)) {continue}
                let (key,name)=(rule.key.as_str(),rule.label.as_str());
                if match priority {
                    0 => matches!(addr, Some(IpAddr::V6(_))) && bare.ends_with(key),
                    1 => bare == key,
                    2 => key.strip_prefix('/').and_then(|k|regex(k, "i")).is_some_and(|r|r.test(ip)),
                    _ => addr.is_some_and(|ip|cidr(ip, key)),
                } {return name.into()}
            }
        }
        ip.into()
    }
}

pub fn bytes(n: i64) -> String {
    let mut value = n as f64;
    let mut unit = "B";
    for next in ["kB", "MB", "GB", "TB", "PB", "EB"] {if value.abs()<1000. {break} value/=1000.;
        unit = next;}
    let precision = if value.abs()>=100. {0} else if value.abs()>=10. {1} else {2};
    let v = format!("{value:.precision$}").parse::<f64>().unwrap_or_default();
    format!("{v} {unit}")
}

pub fn start(r: &Row) -> i64 { if r.created_at<1_000_000_000_000 {r.created_at.saturating_mul(1000)} else {r.created_at} }

fn age(t: i64, l: Language) -> String {
    let s = ((js_sys::Date::now() as i64).saturating_sub(t)/1000).max(0);
    let (d, u, z) = match s {0..=44 => return l.text("a few seconds ago", "几秒前").into(), 45..=2699 => (60, "minute", "分钟"), 2700..=79199 => (3600, "hour", "小时"), 79200..=2246399 => (86400, "day", "天"), 2246400..=27647999 => (2592000, "month", "个月"), _ => (31536000, "year", "年")};
    let n = ((s+d/2)/d).max(1);
    if l == Language::Chinese {format!("{n} {z}前")} else if n == 1 {format!("{} {u} ago", if u == "hour" {"an"} else {"a"})} else {format!("{n} {u}s ago")}
}

pub struct Display<'a> {pub geo:&'a crate::geo::Geo, pub cfg: &'a Options, pub card: bool, pub backend: &'a str, pub lang: Language}

impl Display<'_> {

    pub fn value(&self, r: &Row, closed: bool, k: &str) -> String {
        let (dest, port) = address(&r.destination);
        let (ip, src_port) = address(&r.source);
        let chain = r.chain_list.first().unwrap_or(&r.outbound);
        match k {
            "host" => {let h = if r.domain.is_empty() {dest} else {&r.domain};
                if h.contains(':') {format!("[{h}]:{port}")} else {format!("{h}:{port}")}},
            "type" => format!("{} | {}", r.inbound_type, if r.network == "udp" && r.protocol == "quic" {"quic"} else {&r.network}),
            "rule" => r.rule.clone(), "chains" => {let mut list = r.chain_list.iter().map(String::as_str).collect::<Vec<_>>();
                if list.is_empty() {return chain.clone()}
                if (self.card || !self.cfg.full) && list.len()>2 {list = vec![list[0], list[list.len()-1]]}
                if !self.cfg.reverse {list.reverse()}list.join(" → ")},
            "dl"|"ul" => format!("{}/s", bytes(r.speed(k == "dl", closed))),
            "download" => bytes(r.downlink_total), "upload" => bytes(r.uplink_total), "time" => age(start(r), self.lang),
            "outbound" => chain.clone(), "process" => r.process_info.as_ref().and_then(|p|p.package_names.first().map(String::as_str).or_else( || p.process_path.rsplit(['/', '\\']).next())).filter(|v|!v.is_empty()).unwrap_or("-").into(),
            "source" => self.cfg.label(ip, self.backend), "port" => src_port.into(), "sniff" => fallback(&r.domain, "-"), "destination" => fallback(dest, &r.domain),
            "addressType" => match dest.parse::<IpAddr>() {Ok(IpAddr::V4(_)) => "IPv4", Ok(_) => "IPv6", _ => "FQDN"}.into(),
            "geo"=>self.geo.value(dest),
            "remote" => fallback(&r.destination, "-"), "user" => fallback(&r.user, &fallback(&r.inbound, "-")), _ => String::new()
        }
    }
}

fn fallback(s: &str, d: &str) -> String {if s.is_empty() {d} else {s}.into()}
