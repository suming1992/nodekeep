// Run from the repository root. CI checks a clean checkout before running Cargo.
// The inventory can attest changes to legacy scripts but cannot add paths or
// change workflow pins. Review this checker independently before trusting it.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const BASE: &str = "d684c26483c02ad0bbb2bded015c3f1051fc51b6";
const VERIFY: &str = ".github/workflows/verify.yml";
const POLICY: &str = "tools/src/bin/policy.rs";
const PINS: &[(&str, &str)] = &[
    (VERIFY, "025cbc90637e03c31ae56ad998dbe1e0063699af"),
    ("tools/.gitignore", "b83d22266ac8aa2f8df2edef68082c789727841d"),
    ("tools/Cargo.toml", "1f7ca158eccdbf6a293f129b8775568308185b57"),
    ("tools/Cargo.lock", "ee2f144ba3f077bb7329379eedf4d77195406a60"),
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
    if !["tools/src/", "tools/tests/", "rust/", "app-rust/a/", "app-rust/b/"]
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

fn allowed(path: &str, blob: &str, base: Option<&str>, record: Option<&str>) -> bool {
    if let Some((_, pin)) = PINS.iter().find(|(name, _)| *name == path) {
        return blob == *pin && (path != VERIFY || record == Some(blob));
    }
    if path == "tools/policy.tsv" {
        return true;
    }
    if path.ends_with(".rs") {
        return base == Some(blob)
            || fs::read_to_string(path).is_ok_and(|text| source(path, &text));
    }
    base.is_some() && record == Some(blob) && (legacy(path) || base == Some(blob))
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
        assert!(base.contains_key(path) && !path.ends_with(".rs")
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
        for p in ["README.md", "public/icon.svg", "readme/pc.png", "package.json"] {
            assert!(!allowed(p, "new", Some("old"), Some("new")));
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
