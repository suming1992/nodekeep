// Legacy offline archive suite. Constants are the independent verify-dist output.
use super::*;
use nodekeep_tools::{notes, outer};
#[path = "../../../tests/common/mod.rs"]
mod common;
use common::{archive, item, Item};

const HASH: &str = "2bd6e57cb352ed7c17a05daeddecad5375e1d0717ee58425d28cd6f8460b6c49";
const MANIFEST: &str = "bda6919e9dd3797051d8fb737b5453e03cd411d5f5606d963b2052caaec11b90";
const SUMMARY: &str = r#"{
  "zipSha256": "2bd6e57cb352ed7c17a05daeddecad5375e1d0717ee58425d28cd6f8460b6c49",
  "manifestSha256": "bda6919e9dd3797051d8fb737b5453e03cd411d5f5606d963b2052caaec11b90",
  "fileCount": 2,
  "totalBytes": 2,
  "licenseSha256": "72dfcfb0c470ac255cde83fb8fe38de8a128188e03ea5ba5b2a93adbea1062fa",
  "noticesSha256": "8ce86a6ae65d3692e7305e2c58ac62eebd97d3d943e093f577da25c36988246b"
}"#;

fn members() -> Vec<Item> {
    vec![item("dist/LICENSE", b"L"), item("dist/THIRD_PARTY_NOTICES.md", b"N")]
}

macro_rules! cases {
    ($run:ident; $($name:ident => $id:literal),*) => {
        $(#[test] fn $name() { $run($id); })*
    };
}

cases!(notes_case; r001 => 1, r048 => 48, r049 => 49, r050 => 50, r051 => 51, r052 => 52, r053 => 53, r054 => 54, r055 => 55, r056 => 56);
fn notes_case(case: usize) {
    let fixed = include_bytes!("../../../../docs/release-notes.md");
    assert_eq!(notes(fixed).unwrap().as_bytes(), fixed);
    if case == 1 { return; }
    let (id, data, reason) = [
        (48, &b""[..], "must not be empty"),
        (49, b" \n", "must not be blank"),
        (50, b"a\0b", "forbidden control"),
        (51, b"a\rb", "forbidden control"),
        (52, b"a\tb", "forbidden control"),
        (53, "a\u{85}b".as_bytes(), "forbidden control"),
        (54, "a\u{202e}b".as_bytes(), "forbidden control"),
        (55, b"\xff", "must be valid UTF-8"),
        (56, &[b'x'; 65537], "exceed size limit"),
    ].into_iter().find(|row| row.0 == case).unwrap();
    assert!(notes(data).unwrap_err().contains(reason), "R{id:03}");
}

cases!(checksums_case; r002 => 2, r005 => 5, r006 => 6, r007 => 7, r008 => 8, r009 => 9, r010 => 10, r011 => 11);
fn checksums_case(case: usize) {
    fn read(s: &str) -> Result<&str, String> { checksum(s.as_bytes(), "dist.zip") }
    let good = format!("{HASH}  dist.zip\n");
    assert_eq!(read(&good).unwrap(), HASH);
    if case == 2 { return; }
    let (id, text) = [
        (5, format!("{good}{HASH}  other.zip\n")),
        (6, format!("{HASH}  other.zip\n")),
        (7, format!("{HASH} *dist.zip\n")),
        (8, format!("{}  dist.zip\n", HASH.to_uppercase())),
        (9, format!("{HASH}  dist.zip\r\n")),
        (10, format!("{HASH}   dist.zip\n")),
        (11, String::new()),
    ].into_iter().find(|row| row.0 == case).unwrap();
    let expected = if id == 9 { "control characters" } else { "exactly one line" };
    assert!(read(&text).unwrap_err().contains(expected), "R{id:03}");
}

struct Temp(std::path::PathBuf);
impl Temp {
    fn new(label: &str) -> Self {
        let path = env::temp_dir().join(format!("nk-archive-{label}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

cases!(dist_case; r003 => 3, r012 => 12, r013 => 13, r014 => 14, r015 => 15, r016 => 16, r017 => 17, r018 => 18, r019 => 19, r020 => 20, r021 => 21, r022 => 22, r023 => 23, r024 => 24, r025 => 25, r026 => 26, r027 => 27, r028 => 28, r029 => 29, r030 => 30, r031 => 31, r032 => 32, r033 => 33, r034 => 34, r035 => 35, r036 => 36);
fn dist_case(case: usize) {
    let disk = Temp::new(&format!("dist-{case}"));
    fs::write(disk.0.join("LICENSE"), b"L").unwrap();
    fs::write(disk.0.join("THIRD_PARTY_NOTICES.md"), b"N").unwrap();
    let valid = archive(&members());
    let ok = dist(&valid, Expected {
        dir: Some(&disk.0), license: Some(b"L"), notices: Some(b"N"),
        count: Some(2), manifest: Some(MANIFEST),
    }).unwrap();
    assert_eq!((ok.files.len(), ok.manifest.as_str()), (2, MANIFEST));
    if case == 3 { return; }
    let (id, name, reason) = [
        (12, "dist/../evil", "invalid archive path segment"),
        (13, "/dist/evil", "absolute archive entry"),
        (14, "dist\\evil", "backslash"),
        (15, "README.md", "file entry outside"),
        (16, "dist/extra", "archive file count differs"),
        (17, "dist/LICENSE", "duplicate archive entry"),
        (18, "dist/license", "case-insensitive duplicate"),
        (19, "dist/link", "symbolic link"),
        (20, "dist/fifo", "special file"),
        (21, "", "archive is missing dist/LICENSE"),
        (22, "", "archive is missing dist/THIRD_PARTY_NOTICES.md"),
        (23, "", "dist/LICENSE is not byte-identical"),
        (24, "", "dist/THIRD_PARTY_NOTICES.md is not byte-identical"),
        (25, "dist/empty/", "extra directory"),
        (26, "other/", "directory entry outside"),
        (27, "dist/method", "unsupported zip compression"),
        (28, "dist/enc", "encrypted zip entry"),
        (29, "dist/crc", "CRC mismatch"),
        (30, "dist/size", "uncompressed size mismatch"),
        (31, "dist/bad\nname", "control character"),
        (32, "dist/LICENSE/child", "file path conflicts"),
        (33, "", "dist file count 2 differs from expected 99"),
        (34, "", "dist manifest SHA-256 differs"),
        (35, "", "zip entry count"),
        (36, "", "zip EOCD not found"),
    ].into_iter().find(|row| row.0 == case).unwrap();
    let mut entries = members();
    let mut expected = Expected { license: Some(b"L"), notices: Some(b"N"), ..Default::default() };
    let mut extra = item(name, if name.ends_with('/') { b"" } else { b"x" });
    match id {
        16 => expected.dir = Some(&disk.0),
        19 => extra.mode = 0o120777,
        20 => extra.mode = 0o010644,
        21 | 22 => { entries.remove(id - 21); }
        23 => entries[0] = item("dist/LICENSE", b"tampered"),
        24 => entries[1] = item("dist/THIRD_PARTY_NOTICES.md", b"tampered"),
        27 => extra.method = 12,
        28 => extra.flags |= 1,
        29 => extra.crc ^= 1,
        30 => extra.size = 99,
        33 => expected.count = Some(99),
        34 => expected.manifest = Some("0000000000000000000000000000000000000000000000000000000000000000"),
        35 => entries.clear(),
        _ => {}
    }
    if !name.is_empty() { entries.push(extra); }
    let mut zip = archive(&entries);
    if id == 36 { *zip.last_mut().unwrap() ^= 0xff; }
    let error = dist(&zip, expected).err().unwrap_or_else(|| panic!("R{id:03} accepted"));
    assert!(error.starts_with(reason), "R{id:03} {error}");
}

cases!(outer_case; r004 => 4, r037 => 37, r038 => 38, r039 => 39, r040 => 40, r041 => 41, r042 => 42, r043 => 43);
fn outer_case(case: usize) {
    let names = ["dist.zip", "dist.zip.sha256", "dist-build-info.txt"];
    let zip = archive(&members());
    let side = format!("{HASH}  dist.zip\n");
    let files = vec![item(names[0], &zip), item(names[1], side.as_bytes()), item(names[2], b"a=b\n")];
    let good = outer(&archive(&files), &names).unwrap();
    assert_eq!(good.len(), 3);
    assert_eq!(good[names[0]], zip);
    assert_eq!(good[names[1]], side.as_bytes());
    assert_eq!(good[names[2]], b"a=b\n");
    if case == 4 { return; }
    let (id, reason) = [
        (37, "must contain exactly"), (38, "must contain exactly"),
        (39, "unexpected or missing"), (40, "must not contain directory"),
        (41, "symbolic link"), (42, "duplicate archive entry"), (43, "invalid archive path"),
    ].into_iter().find(|row| row.0 == case).unwrap();
    let mut bad = files.clone();
    match id {
        37 => bad.push(item("extra.txt", b"x")),
        38 => bad.truncate(2),
        39 => bad[1].name = "sha256.txt".into(),
        40 => bad.push(item("dir/", b"")),
        41 => bad[0].mode = 0o120777,
        42 => bad.push(files[0].clone()),
        43 => bad.push(item("../bad", b"x")),
        _ => unreachable!(),
    }
    let error = outer(&archive(&bad), &names).unwrap_err();
    assert!(if id == 42 { error.starts_with(reason) } else { error.contains(reason) }, "R{id:03} {error}");
}

cases!(cli_case; r044 => 44, r045 => 45, r046 => 46, r047 => 47);
fn cli_case(case: usize) {
    let tmp = Temp::new(&format!("cli-{case}"));
    let path = |name: &str| tmp.0.join(name).to_str().unwrap().to_owned();
    fs::write(path("zip"), archive(&members())).unwrap();
    fs::write(path("sha"), format!("{HASH}  dist.zip\n")).unwrap();
    fs::write(path("license"), b"L").unwrap();
    fs::write(path("notices"), b"N").unwrap();
    let args = vec!["verify-dist".into(), "--zip".into(), path("zip"), "--sha256-file".into(),
        path("sha"), "--license".into(), path("license"), "--notices".into(), path("notices")];
    let cli = |extra: &[&str]| run(args.iter().cloned().chain(extra.iter().map(|s| s.to_string())));
    if case == 44 { return assert_eq!(cli(&["--print-manifest-sha"]).unwrap(), MANIFEST); }
    if case == 45 { return assert_eq!(cli(&[]).unwrap(), SUMMARY); }
    fs::write(path("sha"), format!("{}  dist.zip\n", "0".repeat(64))).unwrap();
    if case == 46 { return assert!(cli(&[]).unwrap_err().contains("differs from sha256 file")); }
    for (argv, reason) in [
        ("verify-dist --zip x", "missing required option"),
        ("frobnicate", "usage:"),
        ("verify-dist --notes-file README.md", "unexpected option"),
        ("verify-dist --zip x --zip y", "duplicate option"),
        ("verify-dist --zip", "missing value"),
        ("verify-dist extra", "unexpected argument"),
    ] {
        assert!(run(argv.split_whitespace().map(str::to_owned)).unwrap_err().starts_with(reason), "{argv}");
    }
}
