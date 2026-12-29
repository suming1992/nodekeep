use memchr::memchr;

const ESC: u8 = 0x1b;

// Return the end of a complete 7-bit escape sequence. A truncated introducer
// must never fall through to the two-byte escape case.
fn end(bytes: &[u8], mut i: usize) -> Option<usize> {
    let first = *bytes.get(i)?;
    let final_min = match first {
        b'[' => {
            i += 1;
            while matches!(bytes.get(i), Some(0x30..=0x3f)) {
                i += 1;
            }
            0x40
        }
        b']' | b'P' | b'X' | b'^' | b'_' => {
            // OSC may also use BEL. Do not consume another line or a nested
            // escape when a control string has lost its terminator.
            i += 1;
            loop {
                match *bytes.get(i)? {
                    ESC => return (bytes.get(i + 1) == Some(&b'\\')).then_some(i + 2),
                    7 if first == b']' => return Some(i + 1),
                    b'\r' | b'\n' => return None,
                    _ => i += 1,
                }
            }
        }
        _ => 0x30,
    };
    while matches!(bytes.get(i), Some(0x20..=0x2f)) {
        i += 1;
    }
    (final_min..=0x7e).contains(bytes.get(i)?).then_some(i + 1)
}

pub fn clean(text: String) -> String {
    let Some(mut esc) = memchr(ESC, text.as_bytes()) else {
        return text;
    };
    let mut bytes = text.into_bytes();
    let (mut start, mut write) = (esc, esc);
    loop {
        let next = if let Some(after) = end(&bytes, esc + 1) {
            bytes.copy_within(start..esc, write);
            write += esc - start;
            start = after;
            after
        } else {
            esc + 1
        };
        let Some(offset) = memchr(ESC, &bytes[next..]) else { break };
        esc = next + offset;
    }
    bytes.copy_within(start.., write);
    bytes.truncate(write + bytes.len() - start);
    // Both endpoints of every removed range are ASCII byte boundaries.
    String::from_utf8(bytes).expect("terminal cleanup preserves UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_log_prefix_and_connection() {
        let raw = "\x1b[36mINFO\x1b[0m[0035] [\x1b[38;5;49m218903544\x1b[0m 0ms] inbound/mixed[mixed-in]: inbound connection";
        let body = clean(raw.into());
        assert_eq!(body, "INFO[0035] [218903544 0ms] inbound/mixed[mixed-in]: inbound connection");
        assert_eq!(body.split(' ').next(), Some("INFO[0035]"));
    }

    #[test]
    fn truecolor_and_multiple_styles() {
        assert_eq!(clean("\x1b[1;38;2;1;2;3ma\x1b[0m\x1b[48:2::11:22:33mb\x1b[m".into()), "ab");
    }

    #[test]
    fn ordinary_brackets_and_plain_allocation() {
        let s = "[36m [123 2.4s] rule[12] [2001:db8::1]:443  😊\n ".to_owned();
        let ptr = s.as_ptr();
        let out = clean(s);
        assert_eq!(out.as_ptr(), ptr);
        assert_eq!(out, "[36m [123 2.4s] rule[12] [2001:db8::1]:443  😊\n ");
    }

    #[test]
    fn incomplete_and_malformed() {
        for suffix in ["\x1b", "\x1b[", "\x1b[36", "\x1b[38:2:", "\x1b]8;;link", "\x1bPdata", "\x1b[1😊", "\x1b("] {
            assert_eq!(clean(format!("\x1b[m{suffix}")), suffix);
        }
        assert_eq!(clean("\x1b[31\x1b[0m!".into()), "\x1b[31!");
    }

    #[test]
    fn multiline_preserves_text() {
        assert_eq!(clean("  \x1b[32m中\r\n\t😊\x1b[0m \n\x1b[2\nok".into()), "  中\r\n\t😊 \n\x1b[2\nok");
    }

    #[test]
    fn other_terminal_controls() {
        assert_eq!(clean("\x1b[?25l\x1b[2K\x1b]8;;url\x07link\x1b]8;;\x1b\\\x1bPdata\x1b\\\x1b(B".into()), "link");
    }

    #[test]
    fn megabyte_in_place() {
        let plain = "x".repeat(1024 * 1024);
        let ptr = plain.as_ptr();
        let plain = clean(plain);
        assert_eq!(plain.as_ptr(), ptr);
        let raw = format!("\x1b[36m{plain}\x1b[0m");
        let ptr = raw.as_ptr();
        let out = clean(raw);
        assert_eq!(out.as_ptr(), ptr);
        assert_eq!(out, plain);
    }
}
// Parse only for the type menu. Keep the original level, timing and connection
// prefix in the row, including when searching, copying or exporting it.
pub fn kind(body: &str) -> &str {
    fn digits(s: &str) -> bool {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
    }
    fn valid_duration(duration: &str) -> bool {
        fn number(s: &str) -> bool {
            digits(s) || s.split_once('.').is_some_and(|(a,b)| digits(a) && digits(b))
        }
        if let Some(ms) = duration.strip_suffix("ms") {
            return number(ms);
        }
        let Some(value) = duration.strip_suffix('s') else { return false };
        // sing-box uses cumulative minutes (61m5s). Also accept 1h1m5s.
        if let Some((minutes, seconds)) = value.split_once('m') {
            return number(seconds) && (digits(minutes)
                || minutes.split_once('h').is_some_and(|(h,m)| digits(h) && digits(m)));
        }
        number(value)
    }
    let mut rest = body.trim_start();
    if let Some((level, tail)) = rest.split_once('[')
        && matches!(level, "PANIC" | "FATAL" | "ERROR" | "WARN" | "WARNING" | "INFO" | "DEBUG" | "TRACE")
        && let Some((seconds, tail)) = tail.split_once(']')
        && digits(seconds)
    {
        rest = tail.trim_start();
    }
    if let Some(tail) = rest.strip_prefix('[')
        && let Some((prefix, tail)) = tail.split_once(']')
        && let Some((id, duration)) = prefix.split_once(' ')
        && digits(id)
        && valid_duration(duration)
    {
        rest = tail.trim_start();
    }
    let Some(end) = rest.find(['[', ':']) else { return "unknown" };
    let name = &rest[..end];
    // Tags are user text and may contain brackets themselves.
    if rest.as_bytes()[end] == b'[' && !rest[end..].lines().next().is_some_and(|line| line.contains("]:")) {
        return "unknown";
    }
    // Bound the vocabulary: arbitrary prose, endpoint names and identifiers
    // must not create a new filter for every line.
    match name {
        "dns" | "router" | "connection" | "network" | "clash-api" | "cache-file"
        | "ntp" | "certificate" | "route" | "rule-set" | "sing-box"
        | "v2ray-api" | "netns" | "httpclient" | "clash-mode" | "reference" => name,
        _ => match name.split_once('/') {
            Some(("inbound" | "outbound" | "endpoint" | "service" | "dns" | "transport" | "certificate-provider", protocol))
                if matches!(protocol, "mixed" | "direct" | "socks" | "http" | "https" | "api"
                    | "urltest" | "selector" | "block" | "dns" | "tun" | "tproxy" | "redirect"
                    | "shadowsocks" | "shadowtls" | "vmess" | "vless" | "trojan" | "naive"
                    | "hysteria" | "hysteria2" | "tuic" | "anytls" | "wireguard" | "tailscale"
                    | "tor" | "ssh" | "local" | "udp" | "tcp" | "tls" | "quic" | "h3"
                    | "fakeip" | "hosts" | "dhcp" | "resolved" | "sni" | "derp" | "ccm"
                    // The remaining types of sing-box 1.14.12 (constant/proxy.go and dns.go).
                    | "bridge" | "snell" | "shadowsocksr" | "openconnect" | "openvpn" | "openvpn-client"
                    | "openvpn-server" | "cloudflared" | "ssm-api" | "ocm" | "oom-killer" | "usbip-server"
                    | "usbip-client" | "hysteria-realm" | "acme" | "cloudflare-origin-ca" | "legacy" | "mdns") => name,
            _ => "unknown",
        },
    }
}

#[cfg(test)]
mod types {
    use super::*;
    #[test]
    fn disconnect_durations_preserve_text() {
        for duration in ["87ms", "3s", "4.20s", "12m5s", "61m5s", "1h2m3s"] {
            let text = format!("INFO[0095] [42 {duration}] connection: connection upload closed");
            let body = clean(text.clone());
            assert_eq!(kind(&body), "connection");
            assert_eq!(body, text);
        }
        for duration in ["1mms", "1h2s", "m5s", "1h2m3m4s", "12m", "1h2ms"] {
            assert_eq!(kind(&format!("[42 {duration}] connection: closed")), "unknown");
        }
    }

    #[test]
    fn nested_and_colon_tags() {
        for tag in ["[Trojan] HK-01", "香港 [IPLC] 01", "HK: 01", "[HK: 02] Node A"] {
            let text = format!("DEBUG[0001] [7 12m5s] outbound/trojan[{tag}]: connected");
            assert_eq!(kind(&text), "outbound/trojan");
        }
    }

    #[test]
    fn prefixes_only_affect_classification() {
        for (line, expected) in [
            ("INFO[0001] [419234986 0ms] inbound/mixed[mixed-in]: …", "inbound/mixed"),
            ("DEBUG[0000] dns: router: ignored", "dns"),
            ("[1029 87ms] connection: …", "connection"),
            ("[9 1.25s] outbound/direct[tag:1]: …", "outbound/direct"),
            ("router: rule[17] => [::1]", "router"),
            ("INFO[0000] sing-box started (0.1s)", "unknown"),
            ("random123: dns: …", "unknown"),
            ("INFO[1] [4 2ms] dns: first\nrouter: next", "dns"),
            ("INFO[0095] [9 1m0s] connection: connection upload closed", "connection"),
            ("ERROR[5123] [9 83m12s] connection: connection download closed", "connection"),
            ("INFO[1] [9 87ms] outbound/vless[a [b] 01]: outbound connection", "outbound/vless"),
            ("INFO[1] [9 87ms] outbound/trojan[[a] b]: outbound connection", "outbound/trojan"),
            ("INFO[1] outbound/direct[open\n]: next", "unknown"),
            ("INFO[1] service/ssm-api[s]: started", "service/ssm-api"),
        ] {
            assert_eq!(kind(line), expected);
        }
    }
}
