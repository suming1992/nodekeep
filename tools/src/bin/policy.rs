// Run from the repository root. Compile directly with rustc in CI.
// Legacy script edits and HTML/SVG require inventory updates and human review.
// Review this checker and all workflow pins independently before trusting them.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const BASE: &str = "d684c26483c02ad0bbb2bded015c3f1051fc51b6";
const VERIFY: &str = ".github/workflows/verify.yml";
const POLICY: &str = "tools/src/bin/policy.rs";
const PROCESS: &str = "tools/src/bin/nk-dashboard/process.rs";
const PROCESS_BLOB: &str = "c5a36df8301d2db169af2d25f701d3b82760dbaf";
const GET: &str = "tools/src/bin/nk-release/get.rs";
const GET_BLOB: &str = "fd5e1ad90c781ba9bef25c61692a4c8ef99ab119";
const LAUNCH: &str = "tools/tests/browser/src/launch.rs";
const LAUNCH_BLOB: &str = "bd194861391dc8407f9a3690afc9d24c8ef29179";
const PINS: &[(&str, &str)] = &[
    (LAUNCH, LAUNCH_BLOB),
    ("tools/tests/browser/Cargo.toml", "b695a11e186a5c17627312fa9b75d2e92c77e090"),
    ("tools/tests/browser/Cargo.lock", "28ac6e5abfb2d58297fdb00dec69441d16e074df"),
    (PROCESS, PROCESS_BLOB),
    (GET, GET_BLOB),
    (VERIFY, "6b07e416045c2474df206bcccdc3686da8aa42d1"),
    (".github/workflows/release.yml", "16bf763115f61e0558f43787845f4d3ebe895ac9"),
    ("tools/tests/workflows/Cargo.toml", "3454af57b436584fdbbd70c43edb02d971c58834"),
    ("tools/tests/workflows/Cargo.lock", "1eb1f51e01a2301c9453a8636453d879b07b6fdc"),
    (".github/workflows/dashboard-local.yml", "85ff60ff29079fcabbfe8248f2eec8e4002dcc2c"),
    ("tools/Cargo.toml", "a456b86af5049976891596b9923f2ea057ce8990"),
    ("tools/Cargo.lock", "e5cf53bcc85aa00616defc9eae6dc062731565d4"),
    ("app-rust/b/Cargo.toml", "a972cc242c66c646cf08fa333549b715fc44c55e"),
    ("app-rust/b/Cargo.lock", "345eed0721d92cb507aaf774a3f96849a7b609d2"),
];


fn legacy(path: &str) -> bool {
    path == ".husky/pre-commit"
        || [".js", ".mjs", ".sh", ".py"].iter().any(|ext| path.ends_with(ext))
}

fn source(path: &str, text: &str) -> Result<(), String> {
    if !["tools/src/", "tools/tests/", "rust/", "app-rust/"]
        .iter().any(|root| path.starts_with(root))
        || !path.ends_with(".rs") || path.ends_with("/build.rs")
        || !path.bytes().all(|c| c.is_ascii_alphanumeric() || b"/_-.".contains(&c))
        || path.contains("..") || text.contains('\0')
    {
        return Err("Rust 路径或内容不合规，请使用源码目录内的 UTF-8 .rs 文件，禁止 build.rs".into());
    }
    // The checker itself uses Git and contains the forbidden signatures.
    if path == POLICY {
        return Ok(());
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    for sig in ["#!/", "#[proc_macro",
      "inline_js", "eval(", "Runtime.evaluate", "Command::new(", "process::Command", "<script",
      "console.log(", "module.exports", "require(", "javascript:",
      "document.querySelector(", "process.exit("] {
        if compact.contains(sig) { return Err(format!("Rust 命中禁用片段 {sig:?}，请移除或申请独审")); }
    }
    Ok(())
}

#[path = "nk-dashboard/styles.rs"]
mod styles;

fn check_styles(sheets: &[(&str, &str); 8]) -> Result<(), String> {
    let names = ["connections.css", "controls.css", "logs.css", "overview.css",
        "proxies.css", "settings.css", "style.css", "themes.css"];
    for (&(name, css), expected) in sheets.iter().zip(names) {
        if name != expected || !content(name, css.as_bytes()) {
            return Err(format!("invalid stylesheet: expected {expected}"));
        }
    }
    Ok(())
}

fn markup(path: &str) -> bool {
    path.ends_with(".html") || path.ends_with(".svg")
}

fn media(ext: &str, b: &[u8]) -> bool {
    let be = |i| u32::from_be_bytes(b[i..i+4].try_into().unwrap()) as usize;
    let le = |i| u32::from_le_bytes(b[i..i+4].try_into().unwrap()) as usize;
    match ext {
        "png" => {
            if b.len() < 57 || !b.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
                || be(16) == 0 || be(20) == 0 { return false; }
            let mut p = 8;
            let mut data = false;
            while p + 12 <= b.len() {
                let end = p + 12 + be(p);
                if end > b.len() { return false; }
                let mut crc = u32::MAX;
                for byte in &b[p+4..end-4] {
                    crc ^= *byte as u32;
                    for _ in 0..8 {
                        crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb88320 } else { 0 };
                    }
                }
                if !crc != be(end-4) as u32 { return false; }
                match &b[p+4..p+8] {
                    b"IDAT" if be(p) > 0 => data = true,
                    b"IEND" => return data && be(p) == 0 && end == b.len(),
                    _ => {}
                }
                p = end;
            }
            false
        }
        "jpg" | "jpeg" => b.starts_with(&[255,216,255]) && b.ends_with(&[255,217])
            && b.windows(2).any(|w| w == [255,218]) && b.len() > 32,
        "webp" => b.len() > 24 && b.starts_with(b"RIFF") && le(4)+8 == b.len()
            && &b[8..15] == b"WEBPVP8" && le(16)+20 <= b.len(),
        "ico" => b.len() > 22 && b.starts_with(&[0,0,1,0]) && b[4] != 0
            && le(14) > 0 && le(18) >= 22 && le(18)+le(14) <= b.len(),
        "woff" | "woff2" => b.len() > 48 && be(8) == b.len()
            && b.starts_with(if ext == "woff" { b"wOFF" } else { b"wOF2" }),
        "ttf" | "otf" => {
            if b.len() < 12 || !b.starts_with(if ext == "ttf" { b"\0\x01\0\0" } else { b"OTTO" }) {
                return false;
            }
            let count = u16::from_be_bytes([b[4],b[5]]) as usize;
            count > 0 && 12 + count*16 <= b.len()
                && (0..count).all(|i| be(20+i*16)+be(24+i*16) <= b.len())
        }
        _ => false,
    }
}

fn content(path: &str, bytes: &[u8]) -> bool {
    let name = path.rsplit('/').next().unwrap();
    let ext = name.rsplit_once('.').map_or("", |(_,e)| e);
    if media(ext,bytes) { return true; }
    let Ok(raw) = std::str::from_utf8(bytes) else { return false; };
    if raw.contains('\0') { return false; }
    if ext == "md" || matches!(name, ".gitignore" | ".editorconfig") { return true; }
    let text = raw.trim_start_matches('\u{feff}').trim();
    if text.starts_with("#!") { return false; }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    if ["<script", "javascript:", "console.log(", "process.exit(", "module.exports",
        "document.queryselector(", "window.location", "-run:", "eval(", "require(", "alert(", "expression(", "function(){",
        "importos", "print(", "exportdefault", "addeventlistener("]
        .iter().any(|s| compact.contains(s)) { return false; }
    match ext {
        "txt" => !["const ", "var ", "let ", "function ", "import ", "export ",
            "echo ", "exec ", "python ", "node ", "sh ", "curl "].iter().any(|p| text.starts_with(p)),
        "css" => (text.contains('{') && text.contains('}')) || text.starts_with("@import "),
        "frag" | "vert" | "glsl" => compact.contains("voidmain(") && compact.contains('}'),
        _ if name == "version" => text.starts_with(|c: char| c.is_ascii_digit())
            && text.bytes().all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b)),
        _ if name == "repository" => text.split('/').count() == 2 && text.split('/').all(|s|
            !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))),
        _ => false,
    }
}

const INVENTORY: &str = "tools/policy.tsv";
const RETIRED: &[&str] = &[
    "package.json", "pnpm-lock.yaml", "pnpm-workspace.yaml",
    "eslint.config.js", ".prettierrc.json", ".lintstagedrc.yaml", ".husky/pre-commit",
    "scripts/nk-archive-verify.mjs",
];

fn registered(blob: &str, record: Option<&str>) -> Result<(), String> {
    if record == Some(blob) { return Ok(()); }
    let rule = if record.is_none() { "缺少登记" } else { "登记摘要不匹配" };
    Err(format!("{rule}，请将 {blob} 和理由写入 {INVENTORY} 并提交独审"))
}

fn pinned(pins: &[(&str, &str)], path: &str, blob: &str) -> Result<bool, String> {
    let Some(expected) = pins.iter().find(|(name, _)| *name == path).map(|p| p.1) else {
        return Ok(false);
    };
    if expected != blob {
        return Err(format!("固定文件内容改变，请恢复原件，或将 {POLICY} 中 PINS 的摘要改为 {blob} 并提交独审"));
    }
    Ok(true)
}

fn check_file_with(path: &str, blob: &str, base: Option<&str>, record: Option<&str>,
    pins: &[(&str, &str)]) -> Result<(), String> {
    if RETIRED.iter().any(|old| path.eq_ignore_ascii_case(old)) {
        return Err("禁止恢复已移除的 Node 工具文件或提交钩子".into());
    }
    if pinned(pins, path, blob)? {
        if path.starts_with(".github/workflows/") { registered(blob, record)?; }
        return Ok(());
    }
    // A manifest in any parent directory can replace the pinned lock file.
    if matches!(path.rsplit('/').next(), Some("Cargo.toml" | "Cargo.lock")) {
        return Err(format!("依赖清单或锁文件没有固定，请将路径和 {blob} 写入 {POLICY} 的 PINS 并提交独审"));
    }
    if path == INVENTORY { return Ok(()); }
    if legacy(path) {
        if base.is_none() { return Err("禁止新增或改名脚本，请用 Rust 实现".into()); }
        return registered(blob, record);
    }
    if markup(path) {
        registered(blob, record)?;
        let s = fs::read_to_string(path).map_err(|_| "请恢复可读的 UTF-8 页面或图标")?;
        let valid = if path.ends_with(".svg") {
            s.to_lowercase().contains("<svg")
        } else {
            s.contains('<') && s.contains('>')
        };
        if valid { return Ok(()); }
        return Err("标记格式错误，请恢复 HTML 或 SVG 结构".into());
    }
    if base == Some(blob) { return Ok(()); }
    let bytes = fs::read(path).map_err(|_| "读取失败，请检查文件权限")?;
    if path.ends_with(".rs") {
        return source(path, std::str::from_utf8(&bytes).map_err(|_| "请将 Rust 源码保存为 UTF-8")?);
    }
    if content(path, &bytes) { return Ok(()); }
    // Registration must never override validation of a free-format asset.
    let name = path.rsplit('/').next().unwrap_or(path);
    let ext = name.rsplit_once('.').map(|(_,s)| s).unwrap_or("");
    if matches!(ext, "png"|"jpg"|"jpeg"|"webp"|"ico"|"woff"|"woff2"|"ttf"|"otf") {
        return Err("图片或字体结构不符，请恢复合法资源并移除附加数据".into());
    }
    if matches!(ext, "md"|"txt"|"css"|"frag"|"vert"|"glsl")
        || matches!(name, "version"|"repository"|".gitignore"|".editorconfig") {
        return Err("文本格式或内容检查失败，请核对编码、文件类型及脚本片段".into());
    }
    if base.is_some() { return registered(blob, record); }
    Err("不支持的新文件类型，请移除或改用已允许的源码或资源格式".into())
}

fn check_file(path: &str, blob: &str, base: Option<&str>, record: Option<&str>) -> Result<(), String> {
    check_file_with(path, blob, base, record, PINS)
}

#[cfg(test)]
fn blob_hash(bytes: &[u8]) -> Result<String, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("git").args(["hash-object", "--stdin"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()
        .map_err(|_| "仓库无法调用 Git，请检查 PATH")?;
    child.stdin.take().ok_or("无法写入 Git")?.write_all(bytes)
        .map_err(|_| "仓库无法调用 Git，请检查 PATH")?;
    let output = child.wait_with_output().map_err(|_| "仓库无法调用 Git，请检查 PATH")?;
    if !output.status.success() {
        return Err("仓库 git hash-object 失败，请从仓库根运行并确认历史包含基线".into());
    }
    String::from_utf8(output.stdout).map(|s| s.trim().to_owned())
        .map_err(|_| "仓库路径编码错误，请使用 UTF-8 文件名".into())
}

fn git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git").args(args).output()
        .map_err(|_| "仓库无法调用 Git，请检查 PATH")?;
    if !output.status.success() {
        return Err(format!("仓库 git {} 失败，请从仓库根运行并确认历史包含 {BASE}",args[0]));
    }
    String::from_utf8(output.stdout).map_err(|_| "仓库路径编码错误，请使用 UTF-8 文件名".into())
}

const REPO: &str = "suming1992/nodekeep";
const LEGAL: [&str; 3] = ["Copyright 2024 Zephyruso",
    "Permission is hereby granted, free of charge", "THE SOFTWARE IS PROVIDED"];
const DOCS: [&str; 3] = ["THIRD_PARTY_NOTICES.md", "public/THIRD_PARTY_NOTICES.md",
    "docs/release-notes.md"];

fn stable(version: &str) -> bool {
    version.split('.').count() == 3 && version.split('.').all(|part|
        !part.is_empty() && (part == "0" || !part.starts_with('0'))
            && part.bytes().all(|c| c.is_ascii_digit()))
}

fn package_files(read: impl Fn(&str) -> std::io::Result<String>) -> Result<(), String> {
    let file = |path: &str| read(path).map_err(|e| format!("{path}: {e}"));
    if file("app-rust/b/repository")? != REPO { return Err("unexpected repository".into()); }
    if !stable(&file("app-rust/b/version")?) { return Err("expected stable X.Y.Z".into()); }
    let license = file("LICENSE")?;
    for phrase in LEGAL {
        if !license.contains(phrase) { return Err(format!("LICENSE missing {phrase}")); }
    }
    for path in DOCS {
        if file(path)?.is_empty() { return Err(format!("empty {path}")); }
    }
    Ok(())
}

fn target(repo: &str, sha: &str, head: &str) -> Result<(), String> {
    if repo != REPO || sha != head || sha.len() != 40 {
        return Err("unexpected build repository or checkout".into());
    }
    Ok(())
}

fn eight(log: &str) -> Result<(), String> {
    let mut results = log.lines().filter(|s| s.starts_with("test result:"));
    if results.next().is_some_and(|s| s.starts_with("test result: ok. 8 passed; 0 failed; 0 ignored;"))
        && results.next().is_none() { return Ok(()); }
    Err("expected exactly eight passing data tests".into())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => check(),
        [mode] if mode == "--target" => {
            package_files(|p| fs::read_to_string(p))?;
            let var = |k: &str| std::env::var(k).map_err(|_| format!("missing {k}"));
            target(&var("GITHUB_REPOSITORY")?, &var("GITHUB_SHA")?, git(&["rev-parse", "HEAD"])?.trim_end())
        }
        [mode, log] if mode == "--eight" => eight(&fs::read_to_string(log).map_err(|e| e.to_string())?),
        [mode, version] if mode == "--rustc" && pinned_rust(version) => Ok(()),
        _ => Err("invalid policy arguments or unexpected Rust toolchain".into()),
    }
}

fn pinned_rust(version: &str) -> bool { version.starts_with("rustc 1.101.0 ") }

fn check() -> Result<(), String> {
    package_files(|p| fs::read_to_string(p))?;
    let tree = git(&["ls-tree", "-rz", BASE])?;
    let mut base = BTreeMap::new();
    for row in tree.split_terminator('\0') {
        let (meta, path) = row.split_once('\t').ok_or("基线格式错误，请核对 Git 历史")?;
        let id = meta.strip_prefix("100644 blob ").ok_or("基线模式错误，请恢复指定提交")?;
        base.insert(path, id);
    }
    let inventory = fs::read_to_string(INVENTORY)
        .map_err(|_| format!("{INVENTORY} 缺失或不可读，请恢复 UTF-8 登记表"))?;
    let mut records = BTreeMap::new();
    for (i,line) in inventory.lines().enumerate() {
        let mut fields = line.split('\t');
        let path = fields.next().unwrap_or("");
        let hash = fields.next().unwrap_or("");
        if (!base.contains_key(path) && !markup(path)) || path.ends_with(".rs") {
            return Err(format!("{INVENTORY} 第 {} 行路径未获准，请仅登记基线非 Rust 文件或 HTML/SVG",i+1));
        }
        if !fields.next().is_some_and(|s| !s.trim().is_empty()) || fields.next().is_some()
            || hash.len() != 40 || !hash.bytes().all(|c| c.is_ascii_hexdigit())
            || records.insert(path, hash).is_some() {
            return Err(format!("{INVENTORY} 第 {} 行 {path:?} 无效，请按路径、40 位摘要、理由用制表符分隔并去重",i+1));
        }
    }
    for entry in git(&["ls-files", "--stage", "-z"])?.split_terminator('\0') {
        let (meta,path) = entry.split_once('\t').ok_or("索引异常，请核对 Git 状态")?;
        if !meta.starts_with("100644 ") || !meta.ends_with(" 0") {
            return Err(format!("{path:?} 索引模式或冲突不合规，请解决冲突并暂存普通非可执行文件"));
        }
    }
    let files = git(&["ls-files", "-z", "--cached", "--others", "--exclude-standard"])?;
    let mut seen = BTreeSet::new();
    let mut folded = BTreeSet::new();
    for path in files.split_terminator('\0') {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(format!("{path:?} 不可读取，请检查权限")),
        };
        if !meta.is_file() || meta.permissions().mode() & 0o111 != 0 {
            return Err(format!("{path:?} 文件模式不合规，请移除链接或可执行位"));
        }
        if !folded.insert(path.to_lowercase()) {
            return Err(format!("{path:?} 大小写冲突，请改为唯一名称"));
        }
        seen.insert(path);
    }
    for path in PINS.iter().map(|p| p.0).chain([POLICY, INVENTORY]) {
        if !seen.contains(path) {
            return Err(format!("{path} 是必需的固定文件，请恢复原件"));
        }
    }
    check_styles(&styles::STYLES)?;
    // Hash bounded batches without shell expansion or Git clean filters.
    let paths: Vec<_> = seen.iter().copied().collect();
    for chunk in paths.chunks(32) {
        let mut args = vec!["hash-object","--no-filters","--"];
        args.extend_from_slice(chunk);
        let hashes = git(&args).map_err(|e| format!("{chunk:?} {e}，请检查文件权限"))?;
        if hashes.lines().count() != chunk.len() {
            return Err(format!("{chunk:?} 摘要数目不符，请检查检出目录"));
        }
        for (&path,hash) in chunk.iter().zip(hashes.lines()) {
            if base.iter().any(|(old,id)| legacy(old) && *old != path && *id == hash) {
                return Err(format!("{path:?} 与基线脚本同内容，请恢复原路径或迁移到 Rust"));
            }
            check_file(path, hash, base.get(path).copied(), records.get(path).copied())
                .map_err(|e| format!("{path:?} {e}"))?;
        }
    }
    println!("Checked {} files against {BASE}", seen.len());
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("policy: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_rejections() {
        let license = LEGAL.join("\n");
        let validate = |path: &str, bad: &str| package_files(|p| Ok(if p == path { bad }
            else { match p {
                "app-rust/b/repository" => REPO,
                "app-rust/b/version" => "0.10.9",
                "LICENSE" => &license,
                _ => "text",
            }}.to_owned()));
        validate("", "").unwrap();
        for bad in ["fork/nodekeep", "suming1992/nodekeep\n"] {
            assert!(validate("app-rust/b/repository", bad).is_err());
        }
        for bad in ["1.2", "1.2.3.4", "1.2.3\n", "1.2.3\njunk", "01.2.3", "1..3",
            "1.2.3-beta", "1.2.３", "+1.2.3", "1.02.3", "1.2.03"] {
            assert!(validate("app-rust/b/version", bad).is_err(), "{bad:?}");
        }
        for phrase in LEGAL {
            assert!(validate("LICENSE", &license.replace(phrase, "")).is_err(), "{phrase}");
        }
        for path in DOCS { assert!(validate(path, "").is_err(), "{path}"); }
    }

    #[test]
    fn runner_rejections() {
        let head = "a".repeat(40);
        target(REPO, &head, &head).unwrap();
        assert!(target("fork/nodekeep", &head, &head).is_err());
        assert!(target(REPO, &"b".repeat(40), &head).is_err());
        assert!(pinned_rust("rustc 1.101.0 (abc)"));
        assert!(!pinned_rust("rustc 1.101.01 (abc)"));
        let ok = "test result: ok. 8 passed; 0 failed; 0 ignored; 4 filtered out";
        eight(ok).unwrap();
        for bad in ["".into(), ok.replace("8", "7"), ok.replace("0 failed", "1 failed"),
            ok.replace("0 ignored", "1 ignored"), format!("{ok}\n{ok}")] {
            assert!(eight(&bad).is_err());
        }
    }

    #[test]
    fn normal_rust_edits() {
        for s in ["self.window.location()", "include!(\"a.rs\")", "include_str!(\"a.css\")",
            "include_bytes!(\"icon.png\")"] {
            assert!(source("app-rust/b/src/example.rs", s).is_ok());
        }
    }

    #[test]
    fn unpinned_tracked_rust_files_accept_a_comment() {
        // Use the checkout as input only. Cargo runs tests from tools/.
        let root = if std::path::Path::new(POLICY).exists() { "." } else { ".." };
        let paths = git(&["-C",root,"ls-files","-z","--","*.rs"]).unwrap();
        assert!(paths.split_terminator('\0').any(|p| p == POLICY));
        for path in paths.split_terminator('\0') {
            let mut text = fs::read_to_string(std::path::Path::new(root).join(path)).unwrap();
            text.push_str("\n// ordinary edit\n");
            if path == PROCESS || path == GET || path == LAUNCH {
                assert!(source(path, &text).is_err());
                continue;
            }
            assert!(source(path, &text).is_ok(), "{path}");
        }
    }

    #[test]
    fn fixed_browser_launcher_only() {
        let root = if std::path::Path::new(POLICY).exists() { "." } else { ".." };
        let hash = git(&["-C", root, "hash-object", "--no-filters", LAUNCH]).unwrap();
        assert_eq!(hash.trim(), LAUNCH_BLOB);
        assert!(check_file(LAUNCH, hash.trim(), None, None).is_ok());
        let text = fs::read_to_string(std::path::Path::new(root).join(LAUNCH)).unwrap();
        assert!(source("tools/tests/browser/src/other.rs", &text).is_err());
        assert!(check_file(LAUNCH, "changed", None, Some("changed")).is_err());
        let previous = "86f9faf8ea373dd5d8b8dc70de1cd63f5dc369b1";
        assert!(check_file(LAUNCH, previous, Some(previous), Some(previous)).is_err());
        assert_eq!(text.matches("Command::new(").count(), 1);
        for guard in [
            "/usr/bin/sandbox-exec", "--headless=new", "--use-mock-keychain",
            "--password-store=basic", "--remote-debugging-address=127.0.0.1",
            "(deny process-exec*)", "(deny signal)", "(deny file-write*)",
            "(deny mach-lookup", "GoogleUpdater", "Chrome framework=",
            "(deny lsopen)", "GoogleUpdater|[Kk]eystone", "CoreAuthentication",
            "local unix-socket", "remote unix-socket", "(Aperitif Alerts)",
            r#"    rules.push_str(r#"(deny mach-lookup
  (global-name-regex #"^com\.apple\.AuthenticationServicesCore\.")
  (global-name-regex #"^com\.apple\.AuthenticationServices\.")
  (global-name-regex #"^com\.apple\.locationd\.")
  (global-name "com.apple.CoreLocation.agent")
  (global-name-regex #"^com\.apple\.ctkd\.")
  (global-name-regex #"^com\.apple\.SafariLaunchAgent")
  (global-name-regex #"^com\.apple\.spotlight\.")
  (global-name-regex #"^com\.apple\.coreservices\.lsuseractivity")
  (global-name-regex #"^com\.apple\.pasteboard\.")
  (global-name-regex #"^com\.apple\.pbs\.")
  (global-name-regex #"^com\.apple\.synapse\.")
  (global-name-regex #"^com\.apple\.usernoted\."))
(deny mach-lookup (xpc-service-name "com.apple.SetStoreUpdateService"))"#,
            r#"    rules.push_str(r#"(deny mach-lookup
  (global-name "com.apple.coreservices.quarantine-resolver")
  (global-name "com.apple.coreservices.code-evaluation")
  (global-name "com.apple.iconservices")
  (global-name-regex #"^com\.apple\.iconservices\."))
"#,
        ] {
            assert!(text.contains(guard), "missing {guard}");
        }
    }

    #[test]
    fn fixed_get_module_only() {
        let root = if std::path::Path::new(POLICY).exists() { "." } else { ".." };
        let hash = git(&["-C",root,"hash-object","--no-filters",GET]).unwrap();
        assert_eq!(hash.trim(), GET_BLOB);
        assert!(check_file(GET, hash.trim(), None, None).is_ok());
        let text = fs::read_to_string(std::path::Path::new(root).join(GET)).unwrap();
        assert!(source("tools/src/other.rs", &text).is_err());
        assert!(check_file(GET, "wrong", None, Some("wrong")).is_err());
    }

    #[test]
    fn fixed_process_module_only() {
        let root = if std::path::Path::new(POLICY).exists() { "." } else { ".." };
        let hash = git(&["-C",root,"hash-object","--no-filters",PROCESS]).unwrap();
        assert_eq!(hash.trim(), PROCESS_BLOB);
        assert!(check_file(PROCESS, hash.trim(), None, None).is_ok());
        let text = fs::read_to_string(std::path::Path::new(root).join(PROCESS)).unwrap();
        assert!(source("tools/src/other.rs", &text).is_err());
        assert!(check_file(PROCESS, "wrong", None, Some("wrong")).is_err());
        assert!(source("tools/src/other.rs", "use std::process::Command as C;").is_err());
        assert!(source("tools/src/other.rs", "Command::new(\"git\")").is_err());
    }

    #[test]
    fn static_styles_keep_css_checks() {
        check_styles(&styles::STYLES).unwrap();
        for i in 0..8 {
            let mut sheets = styles::STYLES;
            sheets[i].1 = "body { color: red } window.location";
            assert!(check_styles(&sheets).is_err());
            sheets[i] = ("other.css", "body {}");
            assert!(check_styles(&sheets).is_err());
        }
    }

    #[test]
    fn documents_and_plain_config() {
        for p in ["notes.md",".gitignore","tools/.gitignore",".editorconfig"] {
            assert!(content(p, b"console.log(42)"));
            assert!(!content(p, b"before\0after"));
        }
        let root = if std::path::Path::new(POLICY).exists() { "." } else { ".." };
        let png = fs::read(std::path::Path::new(root).join("app-rust/b/web/icons/pwa-192x192.png")).unwrap();
        assert!(png.contains(&0) && content("icon.png", &png));
        assert!(content("a.css", b"body { color: red }"));
        for p in ["notes.txt","a.css","public/icon.png","image.jpg","bin.woff2"] {
            assert!(!content(p,b"console.log(42)"));
        }
    }

    #[test]
    fn legacy_edits_require_matching_record() {
        for p in ["a.js","a.mjs","a.sh","a.py"] {
            assert!(check_file(p,"new",None,Some("new")).is_err());
            assert!(check_file(p,"new",Some("old"),Some("old")).is_err());
            assert!(check_file(p,"new",Some("old"),Some("new")).is_ok());
        }
        assert!(registered("new",None).is_err());
        assert!(registered("new",Some("old")).is_err());
    }

    #[test]
    fn rejects_retired_tools_even_if_relisted() {
        for path in RETIRED {
            assert!(check_file(path,"old",Some("old"),Some("old")).is_err());
            assert!(check_file(&path.to_ascii_uppercase(),"new",None,None).is_err());
        }
    }

    #[test]
    fn rejects_changed_pins_even_if_relisted() {
        for p in PINS.iter().map(|p| p.0) {
            assert!(check_file(p,"new",Some("old"),Some("new")).is_err());
        }
    }

    #[test]
    fn rejects_disguised_and_embedded_programs() {
        assert!(source("tools/src/build.rs", "").is_err());
        for s in ["#!/bin/sh","eval (","Command::new(","#[proc_macro]","console.log(42)"] {
            assert!(source("tools/src/test.rs",s).is_err());
        }
    }

    #[test]
    fn dependency_files_are_pinned() {
        let root = if std::path::Path::new(POLICY).exists() { "." } else { ".." };
        let files = git(&["-C", root, "ls-files", "-z"]).unwrap();
        let names = ["Cargo.toml", "Cargo.lock"];
        let mut count = 0;
        for path in files.split_terminator('\0').filter(|p| names.contains(&p.rsplit('/').next().unwrap())) {
            let hash = git(&["-C", root, "hash-object", "--no-filters", path]).unwrap();
            assert!(check_file(path, hash.trim(), None, None).is_ok(), "{path}");
            count += 1;
        }
        assert!(count >= 8);
        // A parent workspace would bypass the pinned lock, so new files need pins too.
        for path in ["Cargo.toml", "Cargo.lock", "app-rust/Cargo.toml", "app-rust/Cargo.lock", "rust/Cargo.toml"] {
            assert!(check_file(path, "new", None, None).is_err(), "{path}");
            assert!(check_file(path, "same", Some("same"), Some("same")).is_err(), "{path}");
            assert!(check_file_with(path, "new", None, None, &[(path, "new")]).is_ok(), "{path}");
        }
    }

    #[test]
    fn dependency_edits_require_updated_pin() {
        let root = if std::path::Path::new(POLICY).exists() { "." } else { ".." };
        // Edit by shape, not by version, so a real dependency update does not break this test.
        for (path, from, to) in [
            ("app-rust/b/Cargo.toml", "\"=", "\"=9"),
            ("app-rust/b/Cargo.toml", "[dependencies]\n", "[dependencies]\nextra = \"=1.0.0\"\n"),
            ("app-rust/b/Cargo.lock", "version = \"", "version = \"9"),
            ("app-rust/b/Cargo.lock", "checksum = \"", "checksum = \"0"),
        ] {
            let text = fs::read_to_string(std::path::Path::new(root).join(path)).unwrap();
            let edited = text.replacen(from, to, 1);
            assert_ne!(text, edited, "{path} {from}");
            let blob = blob_hash(edited.as_bytes()).unwrap();
            let error = check_file(path, &blob, Some("old"), Some(&blob)).unwrap_err();
            assert!(error.contains(&blob) && error.contains(POLICY), "{error}");
            let updated: Vec<_> = PINS.iter().map(|&(name, hash)| {
                (name, if name == path { blob.as_str() } else { hash })
            }).collect();
            assert!(check_file_with(path, &blob, Some("old"), Some(&blob), &updated).is_ok(), "{path}");
        }
    }
}
