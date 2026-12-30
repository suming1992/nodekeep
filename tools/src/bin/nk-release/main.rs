//! Read-only shadow preflight. No publish implementation or runtime test transport.
use nodekeep_tools::sha256;
use serde_json::Value;
use std::{env, fs, io::Write, path::Path};

const REPO: &str = "suming1992/nodekeep";
const WORKFLOW: &str = ".github/workflows/dashboard-local.yml";
const NAME: &str = "Build stable Rust dashboard";
const NOTES: &str = "docs/release-notes.md";
const NOTICE: &str = "THIRD_PARTY_NOTICES.md";
const FILES: [&str; 3] = ["nodekeep-dist.zip", "nodekeep-dist.zip.sha256", "dist-build-info.txt"];
const API: &str = "https://api.github.com/repos/suming1992/nodekeep";
type Result<T> = std::result::Result<T, String>;
type Env = std::collections::HashMap<String,String>;

macro_rules! ensure {
    ($ok:expr, $($arg:tt)*) => {
        if !$ok { return Err(format!($($arg)*)); }
    };
}
mod get;
mod tracked;
mod run;
mod artifact;
#[cfg(test)]
mod tests;

struct Reply {
    status: u16,
    location: Option<String>,
    json: bool,
    body: Vec<u8>,
}

type Transport<'a> = dyn FnMut(&str, Option<&str>) -> Result<Reply> + 'a;
struct Client<'a> {
    transport: &'a mut Transport<'a>,
    token: &'a str,
}
impl Client<'_> {
    fn api(&mut self, path: &str) -> Result<Reply> {
        (self.transport)(&format!("{API}/{path}"), Some(self.token))
            .map_err(|e| format!("GET {path}: {e}"))
    }
    fn json(&mut self, path: &str) -> Result<Value> {
        let r = self.api(path)?;
        if path.starts_with("git/ref/tags/") && r.status == 404 { return Ok(Value::Null); }
        ensure!(r.status == 200, "GET {path} returned HTTP {}", r.status);
        ensure!(r.json, "GET {path} response is not JSON");
        let v: Value = serde_json::from_slice(&r.body).map_err(|_| format!("GET {path} returned invalid JSON"))?;
        ensure!(!v.is_null(), "GET {path} returned null");
        Ok(v)
    }
    fn download(&mut self, id: u64) -> Result<Vec<u8>> {
        let mut r = self.api(&format!("actions/artifacts/{id}/zip"))?;
        ensure!(matches!(r.status,200|301|302|303|307|308), "artifact download returned HTTP {}",r.status);
        for _ in 0..3 {
            if !matches!(r.status, 301|302|303|307|308) { break; }
            let url = r.location.ok_or("artifact download redirect missing Location header")?;
            ensure!(url.starts_with("https://"), "artifact redirect must be HTTPS");
            r = (self.transport)(&url, None).map_err(|_| "signed artifact request failed")?;
        }
        ensure!(r.status == 200, "artifact download failed with HTTP {}",r.status);
        Ok(r.body)
    }
}

fn hex(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(|b| b.is_ascii_digit() || matches!(b,b'a'..=b'f'))
}
fn regular(root: &Path, path: &str) -> Result<Vec<u8>> {
    let file = root.join(path);
    ensure!(file.symlink_metadata().is_ok_and(|s| s.is_file()), "{path} must be a regular file (not a symlink)");
    fs::read(file).map_err(|_| format!("cannot read {path}"))
}
fn positive(s: &str) -> Option<u64> {
    if s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) { return None; }
    s.parse().ok().filter(|n| (1..=9007199254740991).contains(n))
}

struct Input<'a> {
    sha: &'a str,
    tag: &'a str,
    version: String,
    run: u64,
    attempt: u64,
    hashes: [&'a str;3],
    approval: &'a str,
}
impl<'a> Input<'a> {
    fn read(e: &'a Env, root: &Path) -> Result<Self> {
        let get = |k: &str| -> Result<&'a str> {
            let s = e.get(k).filter(|s| !s.is_empty()).ok_or_else(|| format!("missing required input/env {k}"))?;
            ensure!(!s.chars().any(char::is_control), "{k} contains control characters");
            Ok(s)
        };
        let run = positive(get("VERIFY_RUN_ID")?).ok_or("verify_run_id must be a positive integer string")?;
        let attempt = positive(get("VERIFY_RUN_ATTEMPT")?).ok_or("verify_run_attempt must be a positive integer string")?;
        let keys = ["EXPECTED_DIST_SHA256","EXPECTED_SHA256_FILE_SHA256","EXPECTED_BUILD_INFO_SHA256"];
        let hashes = [get(keys[0])?,get(keys[1])?,get(keys[2])?];
        for (key,hash) in keys.iter().zip(hashes) {
            ensure!(hex(hash,64), "{} must be 64 lowercase hex characters", key.to_lowercase());
        }
        ensure!(get("CONFIRM_REPOSITORY")? == REPO, "confirm_repository must equal {REPO}");
        let sha = get("CONFIRM_SHA")?;
        ensure!(hex(sha,40), "confirm_sha must be a full 40-character lowercase SHA");
        let tag = get("CONFIRM_TAG")?;
        let approval = get("APPROVAL_RECORD")?;
        ensure!((4..=256).contains(&approval.encode_utf16().count()), "approval_record must be 4..256 characters");
        ensure!(!approval.contains(['|','`','<','>']), "unsafe approval record markup");
        ensure!(approval.trim() == approval, "approval_record must not have leading/trailing whitespace");
        ensure!(!approval.chars().any(|c| matches!(c as u32,0xfeff|0x200b..=0x200f|0x202a..=0x202e|0x2060..=0x206f)),
            "approval_record contains forbidden control characters");
        ensure!(!approval.chars().zip(approval.chars().skip(1)).any(|(a,b)| a.is_whitespace() && b.is_whitespace()),
            "approval_record must be a single line without tabs or repeated spaces");
        ensure!(get("GITHUB_REPOSITORY")? == REPO, "repository must be {REPO} (renamed export); refusing misnamed release");
        ensure!(get("GITHUB_EVENT_NAME")? == "workflow_dispatch", "release must be triggered by workflow_dispatch");
        ensure!(get("GITHUB_REF")? == "refs/heads/main", "release workflow must run on refs/heads/main only");
        ensure!(hex(get("GITHUB_SHA")?,40), "GITHUB_SHA must be a full 40-character lowercase SHA");
        ensure!(get("GITHUB_SHA")? == sha, "confirm_sha must equal GITHUB_SHA");
        let version = String::from_utf8(regular(root,"app-rust/b/version")?).map_err(|_| "expected stable Rust version")?;
        ensure!(version.split('.').count() == 3 && version.split('.').all(|s| s == "0" || positive(s).is_some()), "expected stable Rust version");
        ensure!(regular(root,"app-rust/b/repository")? == REPO.as_bytes(), "wrong Rust repository");
        ensure!(tag == format!("v{version}"), "confirm_tag must equal v{version}");
        Ok(Self { sha, tag, version, run, attempt, hashes, approval })
    }
}

struct Lock {
    fields: [(&'static str,String);29],
}
impl Lock {
    fn digest(&self) -> String {
        sha256(&serde_json::to_vec(&self.fields[..]).unwrap())
    }
    fn lines(&self) -> String {
        self.fields.iter().map(|(k,v)|format!("{k}={v}\n")).collect()
    }
}

fn preflight(root: &Path, e: &Env, transport: &mut Transport<'_>) -> Result<Lock> {
    let i = Input::read(e,root)?;
    let token = ["GH_TOKEN","GITHUB_TOKEN"].iter().find_map(|&k| e.get(k).filter(|s| !s.is_empty()))
        .ok_or("GitHub token missing (GH_TOKEN/GITHUB_TOKEN)")?;
    ensure!(!e.get("NK_API_BASE").is_some_and(|s| !s.is_empty() && s != "https://api.github.com"),
        "non-default API base is allowed only for offline selftest");
    let mut api = Client { token, transport };
    let c = tracked::load(&mut api,root,&i)?;
    let tag = i.tag;
    let a = run::resolve(&mut api,&i)?;
    let bytes = api.download(a.id)?;
    let (count,manifest) = artifact::verify(&bytes,&a,&i,&c)?;
    eprintln!("artifact verification complete");
    let again = api.json("git/ref/heads/main")?;
    ensure!(again["object"]["sha"] == i.sha, "main changed during preflight");
    let reference = api.json(&format!("git/ref/tags/{tag}"))?;
    if !reference.is_null() {
        ensure!(reference["ref"] == format!("refs/tags/{tag}"), "tag ref payload has unexpected ref name");
    }
    // This only excludes drafts visible to the supplied read-only identity.
    let mut found = false;
    for page in 1..=20 {
        let releases = api.json(&format!("releases?per_page=100&page={page}"))?;
        let list = releases.as_array().ok_or("releases payload is not an array")?;
        found |= list.iter().any(|v|v["tag_name"] == tag);
        if list.len() < 100 { break; }
        ensure!(page < 20, "too many releases to inspect safely");
    }
    ensure!(reference.is_null(), "tag {tag} already exists; refusing preflight");
    ensure!(!found, "a release/draft for {tag} already exists; refusing preflight");
    let fields = [
        ("target_repository", REPO.into()), ("main_sha", i.sha.into()), ("tag", tag.into()),
        ("package_name", "nodekeep".into()), ("version", i.version), ("release_title", format!("NodeKeep {tag}")),
        ("verify_workflow_id", a.workflow.to_string()), ("verify_workflow_path", WORKFLOW.into()),
        ("verify_workflow_blob_sha", c.workflow_id), ("verify_workflow_sha256", sha256(&c.workflow)),
        ("verify_run_id", i.run.to_string()), ("verify_run_attempt", i.attempt.to_string()),
        ("verify_run_url", format!("https://github.com/{REPO}/actions/runs/{}",i.run)),
        ("verify_artifact_id", a.id.to_string()), ("verify_artifact_name", a.name),
        ("verify_artifact_outer_digest", a.digest), ("verify_artifact_size", a.size.to_string()),
        ("expected_dist_sha256",i.hashes[0].into()), ("expected_sha256_file_sha256",i.hashes[1].into()),
        ("expected_build_info_sha256",i.hashes[2].into()), ("notes_path", NOTES.into()),
        ("notes_blob_sha", c.notes_id), ("notes_sha256",sha256(&c.notes)),
        ("license_sha256",sha256(&c.license)), ("third_party_notices_sha256",sha256(&c.notices)),
        ("dist_file_count",count), ("dist_manifest_sha256",manifest),
        ("approval_record",i.approval.into()), ("target_commitish",i.sha.into()),
    ];
    for (k,v) in &fields {
        ensure!(!v.is_empty() && !v.contains(['\r','\n']), "locked field {k} invalid");
        ensure!(!v.contains(token), "credential found in output");
    }
    Ok(Lock { fields })
}

fn append(e: &Env, key: &str, text: &str) -> Result<()> {
    if let Some(path) = e.get(key).filter(|s|!s.is_empty()) {
        fs::OpenOptions::new().create(true).append(true).open(path)
            .and_then(|mut f| f.write_all(text.as_bytes())).map_err(|_|format!("cannot append {key}"))?;
    }
    Ok(())
}
fn execute(args: &[String], e: &Env, transport: &mut Transport<'_>) -> Result<()> {
    execute_at(Path::new("."),args,e,transport)
}

fn execute_at(root: &Path, args: &[String], e: &Env, transport: &mut Transport<'_>) -> Result<()> {
    if args.first().is_some_and(|s| s == "publish") { return Err("publication disabled".into()); }
    ensure!(args == ["preflight"], "usage: nk-release preflight");
    let lock = preflight(root,e,transport)?;
    let digest = lock.digest();
    append(e,"GITHUB_OUTPUT",&lock.lines())?;
    let summary = format!("# Read-only preflight\n\nIndependent review digest {digest}\n\nOnly visible releases and drafts were checked. External approval is unverified. Publication is disabled.\n\n```\n{}```\n",lock.lines());
    append(e,"GITHUB_STEP_SUMMARY",&summary)?;
    println!("preflight passed, independent review digest {digest}");
    Ok(())
}
// Only generated repository routes are safe to identify. A signed location
// is itself a credential, even without its query string.
fn audited_get(url: &str, token: Option<&str>) -> Result<Reply> {
    let route = if token.is_some() {
        url.strip_prefix(API).ok_or("unexpected authenticated origin")?
    } else { "anonymous artifact" };
    let result = get::get(url,token);
    match &result {
        Ok(r) => eprintln!("GET {route} {}",r.status),
        Err(_) => eprintln!("GET {route} failed"),
    }
    result
}

fn main() {
    let e: Env = env::vars_os().filter_map(|(k,v)|Some((k.into_string().ok()?,v.into_string().ok()?))).collect();
    if let Err(error) = execute(&env::args().skip(1).collect::<Vec<_>>(),&e,&mut audited_get) {
        eprintln!("nk-release: {error}");
        std::process::exit(1);
    }
}
