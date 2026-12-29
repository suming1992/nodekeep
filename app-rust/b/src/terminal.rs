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
        && let Some(n) = duration.strip_suffix("ms").or_else(|| duration.strip_suffix('s'))
        && (digits(n) || n.split_once('.').is_some_and(|(a,b)| digits(a) && digits(b)))
    {
        rest = tail.trim_start();
    }
    let Some(end) = rest.find(['[', ':']) else { return "unknown" };
    let name = &rest[..end];
    if rest.as_bytes()[end] == b'[' && !rest[end..].split_once(']').is_some_and(|(_, tail)| tail.starts_with(':')) {
        return "unknown";
    }
    // Bound the vocabulary: arbitrary prose, endpoint names and identifiers
    // must not create a new filter for every line.
    match name {
        "dns" | "router" | "connection" | "network" | "clash-api" | "cache-file"
        | "ntp" | "certificate" | "route" | "rule-set" | "sing-box" => name,
        _ => match name.split_once('/') {
            Some(("inbound" | "outbound" | "endpoint" | "service" | "dns" | "transport", protocol))
                if matches!(protocol, "mixed" | "direct" | "socks" | "http" | "https" | "api"
                    | "urltest" | "selector" | "block" | "dns" | "tun" | "tproxy" | "redirect"
                    | "shadowsocks" | "shadowtls" | "vmess" | "vless" | "trojan" | "naive"
                    | "hysteria" | "hysteria2" | "tuic" | "anytls" | "wireguard" | "tailscale"
                    | "tor" | "ssh" | "local" | "udp" | "tcp" | "tls" | "quic" | "h3"
                    | "fakeip" | "hosts" | "dhcp" | "resolved" | "sni" | "derp" | "ccm") => name,
            _ => "unknown",
        },
    }
}

#[cfg(test)]
mod types {
    use super::*;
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
        ] {
            assert_eq!(kind(line), expected);
        }
    }
}
