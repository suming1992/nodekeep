//! Only this pinned module may start the system HTTP client.
//! Neither secrets nor response metadata cross the process argument boundary.
use std::io::{Read, Write};
use std::process::Command;
use std::process::Stdio;
use super::{Reply, Result};

fn safe(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_graphic()
        && !matches!(b, b'"' | b'\'' | b'\\'))
}

fn config(url: &str, token: Option<&str>) -> Result<String> {
    if !safe(url) || url.len() > 16384 {
        return Err("invalid request URL".into());
    }
    let mut input = format!("url = \"{url}\"\nuser-agent = \"NodeKeep-Release-Workflow\"\n");
    if let Some(secret) = token {
        if !url.starts_with("https://api.github.com/repos/suming1992/nodekeep/")
            || !safe(secret) || secret.len() > 4096 {
            return Err("invalid authenticated request".into());
        }
        input.push_str(&format!("header = \"Authorization: Bearer {secret}\"\n"));
        input.push_str("header = \"Accept: application/vnd.github+json\"\n");
        input.push_str("header = \"X-GitHub-Api-Version: 2022-11-28\"\n");
    } else {
        let host = url.strip_prefix("https://").and_then(|s| s.split_once('/'))
            .map(|(host, _)| host).ok_or("artifact redirect must be HTTPS")?;
        if !host.split('.').all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            || !(host.ends_with(".blob.core.windows.net") || host.ends_with(".githubusercontent.com")
                || host.ends_with(".actions.github.com")) {
            return Err("artifact redirect host rejected".into());
        }
    }
    Ok(input)
}

fn parse(bytes: Vec<u8>) -> Result<Reply> {
    let end = bytes.windows(4).take(65536).position(|w| w == b"\r\n\r\n")
        .ok_or("invalid response headers")?;
    let head = std::str::from_utf8(&bytes[..end]).map_err(|_| "invalid response headers")?;
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|s| s.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok()).ok_or("invalid HTTP status")?;
    let mut location = None;
    let mut json = false;
    for line in lines {
        let (name, value) = line.split_once(':').ok_or("invalid response header")?;
        if name.eq_ignore_ascii_case("location") && location.replace(value.trim().to_owned()).is_some() {
            return Err("ambiguous artifact redirect".into());
        }
        if name.eq_ignore_ascii_case("content-type") {
            json = value.contains("json");
        }
    }
    Ok(Reply { status, location, json, body: bytes[end+4..].to_vec() })
}

pub(super) fn get(url: &str, token: Option<&str>) -> Result<Reply> {
    let input = config(url, token)?;
    let mut child = Command::new("/usr/bin/curl")
        .env_clear()
        .args(["-q", "--config", "-", "--proto", "=https", "--max-redirs", "0",
            "--noproxy", "*", "--globoff", "--max-time", "60", "--max-filesize", "134217728",
            "--request", "GET", "--silent", "--include"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|_| "HTTPS client unavailable")?;
    let limit = 134217728 + 65536;
    let mut bytes = Vec::new();
    let sent = child.stdin.take().unwrap().write_all(input.as_bytes()).is_ok();
    let read = child.stdout.take().unwrap().take(limit+1).read_to_end(&mut bytes);
    if !sent || read.is_err() || bytes.len() as u64 > limit {
        let _ = child.kill();
        let _ = child.wait();
        return Err("HTTPS response read failed or exceeded limit".into());
    }
    match child.wait().map_err(|_| "HTTPS client failed")?.code() {
        Some(0) => parse(bytes),
        Some(28) => Err("HTTPS timeout".into()),
        Some(63) => Err("HTTPS response exceeded limit".into()),
        Some(35 | 60) => Err("TLS verification failed".into()),
        _ => Err("HTTPS transport failed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_origin_and_config_boundaries() {
        let api = "https://api.github.com/repos/suming1992/nodekeep/releases";
        let blob = "https://example.blob.core.windows.net/file?sig=fixture";
        assert!(config(api, Some("fixture")).unwrap().contains("application/vnd.github+json"));
        assert!(!config(blob, None).unwrap().contains("Authorization"));
        assert!(config(blob, Some("fixture")).is_err());
        for s in ["http://example.blob.core.windows.net/file", "https://evil.org/file",
            "https://example.blob.core.windows.net@evil.org/file", "https://api.github.com.evil.org/"] {
            assert!(config(s, None).is_err());
            assert!(config(s, Some("fixture")).is_err());
        }
        for suffix in ["\n", "\r", "\\", "\"", "'", "\0", "\t", " "] {
            assert!(config(&format!("{api}{suffix}"), Some("fixture")).is_err());
            assert!(config(api, Some(&format!("fixture{suffix}"))).is_err());
        }
    }
}
