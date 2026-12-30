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
const PINS: &[(&str, &str)] = &[
    (VERIFY, "e2d9c631527993c17b55e435e30fc584d484a958"),
    (".github/workflows/dashboard-local.yml", "5a83ba7585b30857dfcfdbb96d95d3cf0639c100"),
    ("tools/.gitignore", "b83d22266ac8aa2f8df2edef68082c789727841d"),
    ("tools/Cargo.toml", "166176b2e1f5b31c8b632c9324ff8f62c1bce6d9"),
    ("tools/Cargo.lock", "7a9f6c0b4ecc7d629b06a908f34a3fbaf70ad6f4"),
];

fn git(args: &[&str]) -> String {
    let output = Command::new("git").args(args).output().expect("git required");
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8(output.stdout).expect("non-UTF8 path")
}

fn legacy(path: &str) -> bool {
    path == ".husky/pre-commit"
        || [".js", ".mjs", ".sh", ".py"].iter().any(|ext| path.ends_with(ext))
}

fn source(path: &str, text: &str) -> bool {
    if !["tools/src/", "tools/tests/", "rust/", "app-rust/"]
        .iter().any(|root| path.starts_with(root))
        || !path.ends_with(".rs") || path.ends_with("/build.rs")
        || !path.bytes().all(|c| c.is_ascii_alphanumeric() || b"/_-.".contains(&c))
        || path.contains("..") || text.contains('\0')
    {
        return false;
    }
    // The checker itself uses Git and contains the forbidden signatures.
    if path == POLICY {
        return true;
    }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    !["#!/", "#[proc_macro", "include!", "include_str!", "include_bytes!",
      "inline_js", "eval(", "Runtime.evaluate", "Command::new(", "<script",
      "console.log(", "module.exports", "require(", "javascript:",
      "document.querySelector(", "process.exit(", "window.location"]
        .iter().any(|sig| compact.contains(sig))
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
    let text = raw.trim_start_matches('\u{feff}').trim();
    if text.starts_with("#!") || text.contains('\0') { return false; }
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    if ["<script", "javascript:", "console.log(", "process.exit(", "module.exports",
        "document.queryselector(", "window.location", "-run:", "eval(", "require(", "alert(", "expression(", "function(){",
        "importos", "print(", "exportdefault", "addeventlistener("]
        .iter().any(|s| compact.contains(s)) { return false; }
    if name == "Cargo.toml" || name == "Cargo.lock" {
        return text.contains('[') && text.contains('=') && !compact.contains("proc-macro=true")
            && !compact.contains("build=\"");
    }
    match ext {
        "md" | "txt" => !["const ", "var ", "let ", "function ", "import ", "export ",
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

fn allowed(path: &str, blob: &str, base: Option<&str>, record: Option<&str>) -> bool {
    if let Some((_, pin)) = PINS.iter().find(|(name, _)| *name == path) {
        return blob == *pin && (!path.starts_with(".github/workflows/") || record == Some(blob));
    }
    if path == "tools/policy.tsv" {
        return true;
    }
    if path.ends_with(".rs") {
        return base == Some(blob)
            || fs::read_to_string(path).is_ok_and(|text| source(path, &text));
    }
    if legacy(path) { return base.is_some() && record == Some(blob); }
    if markup(path) {
        return record == Some(blob) && fs::read_to_string(path).is_ok_and(|s| {
            let lower = s.to_lowercase();
            if path.ends_with(".svg") { lower.contains("<svg") }
            else { lower.contains('<') && lower.contains('>') }
        });
    }
    if base == Some(blob) { return true; }
    fs::read(path).is_ok_and(|bytes| content(path,&bytes))
}

fn main() {
    let tree = git(&["ls-tree", "-rz", BASE]);
    let mut base = BTreeMap::new();
    for row in tree.split_terminator('\0') {
        let (meta, path) = row.split_once('\t').unwrap();
        base.insert(path, meta.strip_prefix("100644 blob ").unwrap());
    }
    let inventory = fs::read_to_string("tools/policy.tsv").unwrap();
    let mut records = BTreeMap::new();
    for line in inventory.lines() {
        let mut fields = line.split('\t');
        let path = fields.next().unwrap();
        let hash = fields.next().unwrap();
        assert!((base.contains_key(path) || markup(path)) && !path.ends_with(".rs")
            && fields.next().is_some_and(|s| !s.trim().is_empty()) && fields.next().is_none()
            && hash.len() == 40 && hash.bytes().all(|c| c.is_ascii_hexdigit())
            && records.insert(path, hash).is_none(), "invalid record {path}");
    }
    for entry in git(&["ls-files", "--stage", "-z"]).split_terminator('\0') {
        assert!(entry.starts_with("100644 ") && entry.contains(" 0\t"),
            "invalid index mode or conflict {entry}");
    }
    let files = git(&["ls-files", "-z", "--cached", "--others", "--exclude-standard"]);
    let mut seen = BTreeSet::new();
    let mut folded = BTreeSet::new();
    for path in files.split_terminator('\0') {
        let meta = fs::symlink_metadata(path).expect("missing tracked file, stage deletions");
        assert!(meta.is_file() && meta.permissions().mode() & 0o111 == 0
            && folded.insert(path.to_lowercase()), "invalid mode or collision {path}");
        let hash = git(&["hash-object", "--no-filters", "--", path]);
        assert!(!base.iter().any(|(old,id)| legacy(old) && *old != path && *id == hash.trim()),
            "renamed script {path}");
        assert!(allowed(path, hash.trim(), base.get(path).copied(), records.get(path).copied()),
            "unapproved file or content {path}");
        seen.insert(path);
    }
    for path in base.keys().copied().filter(|p| !legacy(p) && !p.ends_with(".rs"))
        .chain(PINS.iter().map(|p| p.0)).chain([POLICY, "tools/policy.tsv"])
    {
        assert!(seen.contains(path), "required file missing {path}");
    }
    println!("Checked {} files against {BASE}", seen.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_new_or_renamed_files_even_with_a_record() {
        for p in ["new.js", "moved.mjs", "image.png", "note.md", "tool", "x.xyz"] {
            assert!(!allowed(p, "new", None, Some("new")));
        }
        assert!(!allowed("package.json", "new", Some("old"), Some("new")));
        assert!(!allowed("public/icon.svg", "new", Some("old"), None));
        assert!(content("docs/new.md", b"# Release"));
        assert!(content("a.css", b"body { color: red }"));
        for p in ["notes.md", "a.css", "public/icon.png", "image.jpg", "bin.woff2"] {
            assert!(!content(p, b"console.log(42)"));
        }
    }

    #[test]
    fn legacy_edits_require_matching_record() {
        for p in ["a.js", "a.mjs", "a.sh", "a.py", ".husky/pre-commit"] {
            assert!(!allowed(p, "new", Some("old"), Some("old")));
            assert!(allowed(p, "new", Some("old"), Some("new")));
        }
    }

    #[test]
    fn rejects_added_run_and_removed_policy_even_if_relisted() {
        for p in [VERIFY, ".github/workflows/release.yml", ".github/workflows/dashboard-local.yml"] {
            for change in ["added-run", "removed-check"] {
                assert!(!allowed(p, change, Some("old"), Some(change)));
            }
        }
    }

    #[test]
    fn rejects_disguised_and_embedded_programs() {
        assert!(!source("tools/src/build.rs", ""));
        for s in ["#!/bin/sh", "include !()", "eval (", "Command::new(", "#[proc_macro]"] {
            assert!(!source("tools/src/test.rs", s));
        }
        assert!(source("tools/src/test.rs", "fn main() {}"));
    }
}
