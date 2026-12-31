use super::*;
use sha2::{Digest, Sha256};
use std::io::Write;

fn check_paths(data: &[u8]) -> Result<()> {
    let home = env::var("HOME")?;
    if home.len() > 1 {
        let prefix = format!("{home}/");
        ensure!(!data.windows(prefix.len()).any(|s| s == prefix.as_bytes()), "local home path");
    }
    for (i, &b) in data.iter().enumerate() {
        if !matches!(b, b'/' | b':') { continue; }
        let rest = &data[i..];
        let tail = if let Some(t) = rest.strip_prefix(b"/Users/").or_else(|| rest.strip_prefix(b"/home/")) {
            t
        } else if b == b':' && i > 0 && data[i-1].is_ascii_alphabetic()
            && rest.len() >= 8 && b"/\\".contains(&rest[1]) && &rest[2..7] == b"Users"
            && b"/\\".contains(&rest[7]) {
            &rest[8..]
        } else { continue };
        if let Some(n) = tail.iter().position(|b| b"/\\\0".contains(b)) {
            ensure!(n == 0 || tail[n] == 0, "local user path");
        }
    }
    Ok(())
}

fn write(out: &Path, key: &str, data: &[u8], atomic: bool) -> Result<()> {
    check_paths(data)?;
    let file = out.join(key);
    fs::create_dir_all(file.parent().unwrap())?;
    let tmp = if atomic { out.join(format!("{key}.tmp")) } else { file.clone() };
    fs::File::create_new(&tmp)?.write_all(data)?;
    if atomic { fs::rename(tmp, file)?; }
    Ok(())
}

// JSON keys are relative asset paths. Keep the legacy ASCII escapes and insertion order.
fn quote(name: &str) -> String {
    let mut s = String::from("\"");
    for c in name.encode_utf16() {
        match c {
            34 => s.push_str("\\\""),
            92 => s.push_str("\\\\"),
            32..=126 => s.push(c as u8 as char),
            _ => s.push_str(&format!("\\u{c:04x}")),
        }
    }
    s + "\""
}

pub fn replace(text: &str, marker: &str, count: usize, value: &str) -> Result<String> {
    ensure!(text.matches(marker).count() == count, "unexpected template marker count: {marker}");
    Ok(text.replace(marker, value))
}

fn strip(files: &mut Assets, name: &str) -> Result<Vec<u8>> {
    let data = &mut files.iter_mut().find(|(k,_)| k == name).ok_or("missing WASM")?.1;
    check_paths(data)?;
    let stripped = wasm::strip(data)?;
    Ok(std::mem::replace(data, stripped))
}

fn save_symbols(path: &Path, bytes: &[u8]) -> Result<()> {
    match fs::File::create_new(path) {
        Ok(mut file) => file.write_all(bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            ensure!(fs::symlink_metadata(path)?.is_file() && fs::read(path)? == bytes, "conflicting symbols");
        }
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

// The worker is built from the checkout at packaging time. Read its setup guard
// there too, even when nk-dashboard was compiled before the checkout changed.
// Fail closed if the guard is refactored instead of assuming fallback counts.
fn check_manifest_counts(source: &str, required: &str, optional: &str) -> Result<()> {
    let source: String = source.split_ascii_whitespace().collect();
    let start = "letfiles=Object::entries(files.unchecked_ref());letoptional=Object::entries(optional.unchecked_ref());";
    let (_, guard) = source.split_once(start).ok_or("missing worker manifest setup")?;
    ensure!(!guard.contains(start), "ambiguous worker manifest setup");
    let (files, lazy) = guard.strip_prefix("if!rules::version(&id)||files.length()!=")
        .and_then(|s| s.split_once("{returnErr(J::NULL)}"))
        .and_then(|(s, _)| s.split_once("||optional.length()!="))
        .ok_or("unrecognized worker manifest guard")?;
    for (label, json, limit) in [("required", required, files), ("optional", optional, lazy)] {
        // Count object keys just as Object.entries does, including index.html.
        let actual = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(json)?.len();
        ensure!(actual.to_string() == limit,
            "{label} manifest has {actual} entries, worker expects {limit}");
    }
    Ok(())
}

pub fn stage(config: &Config, bindings: &Path, out: &Path, fonts: Assets) -> Result<()> {
    let mut inputs = std::collections::BTreeMap::new();
    for base in [bindings, Path::new(if cfg!(test) { "../app-rust/b/web" } else { "app-rust/b/web" })] {
        for path in paths(base)? {
            ensure!(!path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("css")),
                "unexpected stylesheet {path:?}, edit styles.rs");
            let data = fs::read(base.join(&path))?;
            ensure!(inputs.insert(path, data).is_none(), "duplicate input");
        }
    }
    for (name, css) in styles::STYLES {
        ensure!(inputs.insert(PathBuf::from(name), css.as_bytes().to_vec()).is_none(), "duplicate stylesheet");
    }
    for name in ["index.html", "sw.js", "boot.js", "dashboard.js", "dashboard_bg.wasm",
        "style.css", "logs.css", "connections.css", "controls.css",
        "overview.css", "proxies.css", "settings.css", "themes.css", "manifest.webmanifest",
        "icons/icon.svg", "icons/favicon.svg", "icons/favicon-dark.svg", "icons/favicon.ico",
        "icons/apple-touch-icon.png", "icons/pwa-192x192.png", "icons/pwa-512x512.png",
        "icons/pwa-maskable-192x192.png", "icons/pwa-maskable-512x512.png"] {
        ensure!(inputs.contains_key(Path::new(name)), "missing asset: {name}");
    }
    inputs.remove(Path::new(NOTICE)).ok_or("missing notices")?;
    let glue=inputs.remove(Path::new("offline.js")).ok_or("missing worker bindings")?;
    let binary=inputs.remove(Path::new("offline_bg.wasm")).ok_or("missing worker module")?;
    let worker=inputs.get_mut(Path::new("sw.js")).ok_or("missing worker")?;
    *worker=embed(worker,&glue,&binary)?;
    let mut files = Assets::new();
    for (path, data) in inputs {
        ensure!(!path.starts_with("fonts"), "unexpected embedded font directory");
        files.push((path.to_str().ok_or("invalid asset name")?.to_owned(), data));
    }
    let earth = strip(&mut files, "lazy/earth.wasm")?;
    let optional = files.iter().filter_map(|(k,v)| k.strip_prefix("lazy/").map(|name|
        format!("{}:[{},\"{}\"]", quote(name), v.len(), sha256(v)))).collect::<Vec<_>>();
    let optional = format!("{{{}}}", optional.join(","));
    let boot = &mut files.iter_mut().find(|(k,_)| k == "boot.js").unwrap().1;
    *boot = replace(std::str::from_utf8(boot)?, "'@OPTIONAL@'", 1, &optional)?.into_bytes();
    let dashboard = strip(&mut files, "dashboard_bg.wasm")?;

    let mut hash = Sha256::new();
    for (key, data) in files.iter().chain(&fonts) {
        hash.update(key.as_bytes());
        hash.update([0]);
        hash.update(Sha256::digest(data));
    }
    let release = &format!("{:x}", hash.finalize())[..20];
    let symbols = Path::new(APP).join("target/symbols").join(release);
    fs::create_dir_all(&symbols)?;
    ensure!(!symbols.canonicalize()?.starts_with(out.canonicalize()?), "symbols inside dist");
    save_symbols(&symbols.join("dashboard_bg.wasm"), &dashboard)?;
    save_symbols(&symbols.join("earth.wasm"), &earth)?;

    for (key, bytes) in &config.legal { write(out, key, bytes, false)?; }
    let prefix = format!("assets/{release}");
    let mut sums = vec![];
    let mut index = String::new();
    let mut worker = String::new();
    for (key, data) in files.iter().chain(&fonts) {
        match key.as_str() {
            "index.html" => index = replace(std::str::from_utf8(data)?, "@RELEASE@", 12, release)?,
            "sw.js" => worker = replace(std::str::from_utf8(data)?, "@RELEASE@", 1, release)?,
            _ => {
                let name = format!("{prefix}/{key}");
                write(out, &name, data, false)?;
                if !key.starts_with("fonts/") && !key.starts_with("lazy/") {
                    sums.push(format!("{}:\"{}\"", quote(&format!("./{name}")), sha256(data)));
                }
            }
        }
    }
    let html = index.split_once("<html").ok_or("missing html")?.1.split_once('>').ok_or("invalid html")?.0;
    ensure!(html.split_whitespace().any(|s| s == format!("data-release=\"{release}\"")), "missing release");
    sums.push(format!("\"./index.html\":\"{}\"", sha256(index.as_bytes())));
    let required = format!("{{{}}}", sums.join(","));
    let source = fs::read_to_string(Path::new(APP).join("offline/worker/mod.rs"))?;
    check_manifest_counts(&source, &required, &optional)?;
    let worker = replace(&worker, "'@OPTIONAL@'", 1, &optional)?;
    let worker = replace(&worker, "'@CHECKSUMS@'", 1, &required)?;
    write(out, "index.html", index.as_bytes(), true)?;
    for name in ["sw.js", "nodekeep-beta-sw.js"] { write(out, name, worker.as_bytes(), true)?; }
    fonts::verify(out, Path::new(&prefix), &fonts)?;
    println!("{release} · {}", out.display());
    Ok(())
}

#[test]
fn worker_manifest_contract() {
    let source = include_str!("../../../../app-rust/b/offline/worker/mod.rs");
    let manifest = |n| format!("{{{}}}", (0..n).map(|i| format!("\"{i}\":0")).collect::<Vec<_>>().join(","));
    check_manifest_counts(source, &manifest(22), &manifest(8)).unwrap();
    for (required, optional) in [(21,8), (23,8), (22,7), (22,9), (8,22), (21,9)] {
        assert!(check_manifest_counts(source, &manifest(required), &manifest(optional)).is_err());
    }
    let changed = source.replace("files.length()!=22", "files.length()!=23");
    assert!(check_manifest_counts(&changed, &manifest(22), &manifest(8)).is_err());
    check_manifest_counts(&changed, &manifest(23), &manifest(8)).unwrap();
    let changed = source.replace("optional.length()!=8", "optional.length()!=9");
    assert!(check_manifest_counts(&changed, &manifest(22), &manifest(8)).is_err());
    check_manifest_counts(&changed, &manifest(22), &manifest(9)).unwrap();
    for bad in [String::new(), source.repeat(2), source.replace("!=", "==")] {
        assert!(check_manifest_counts(&bad, &manifest(22), &manifest(8)).is_err());
    }
}

#[test]
fn local_paths() {
    for name in ["/Users/dev/code", "/home/user/file", "C:\\Users\\me\\test", "C:/Users/abc/x"] {
        assert!(check_paths(name.as_bytes()).is_err());
    }
}

#[test]
fn symbols_and_missing_inputs() -> Result<()> {
    let tmp = Temp::new()?;
    let file = tmp.0.join("symbols");
    save_symbols(&file, b"one")?;
    save_symbols(&file, b"one")?;
    assert!(save_symbols(&file, b"two").is_err());
    let cfg = Config { version: String::new(), repository: String::new(), legal: vec![] };
    assert!(stage(&cfg, &tmp.0, &tmp.0, vec![]).unwrap_err().to_string().contains("missing asset"));
    Ok(())
}

pub(super) fn embed(template:&[u8],glue:&[u8],binary:&[u8])->Result<Vec<u8>> {
    check_paths(binary)?;
    let js=std::str::from_utf8(glue)?;
    for name in ["setup","install","activate","message","route"] {
        ensure!(js.contains(&format!("exports.{name} = {name};")), "missing worker export {name}");
    }
    let wasm=wasm::strip(binary)?;
    let encoded=embedded::encode(&wasm);
    ensure!(embedded::decode(&encoded).as_deref()==Some(wasm.as_slice()), "worker encoding");
    let bundle=format!("/*offline {} {}*/\n{js}",sha256(glue),sha256(&wasm));
    let shell=replace(std::str::from_utf8(template)?,"/*@GLUE@*/",1,&bundle)?;
    Ok(replace(&shell,"@RULES@",1,&encoded)?.into_bytes())
}
