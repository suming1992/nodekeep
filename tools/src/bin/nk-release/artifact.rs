use super::*;
use nodekeep_tools::{build_info, checksum, dist, outer, Expected};

const KEYS: [&str;18] = [
    "repository","dist_zip_name","distribution_channel","package_name","checkout_head",
    "short_sha","event_sha","pr_head","ref","event_name","version","dist_file_count",
    "license_sha256","third_party_notices_sha256","dist_manifest_sha256","dist_zip_sha256",
    "distributable","distribution_note",
];

// Server-controlled names, malformed lines and keys are never echoed by the CLI.
fn diagnostic(mut error: String) -> String {
    if let Some(pos) = error.find(": ") { error.truncate(pos); }
    error
}

pub(super) fn verify(bytes: &[u8], a: &run::Artifact, i: &Input, c: &tracked::Content)
    -> Result<(String,String)> {
    ensure!(a.digest == format!("sha256:{}",sha256(bytes)),
        "downloaded artifact archive SHA-256 differs from locked artifact digest");
    ensure!(bytes.len() as u64 == a.size, "downloaded artifact archive size differs from locked size");
    let files = outer(bytes,&FILES).map_err(|e| if FILES.iter().any(|name|e.ends_with(&format!(": {name}"))) { e } else { diagnostic(e) })?;
    let [zip,side,info] = FILES.map(|key|&files[key]);
    for n in [1,2] {
        ensure!(sha256(&files[FILES[n]])==i.hashes[n],
            "{} SHA-256 differs from independent expected digest",FILES[n]);
    }
    let declared = checksum(side,FILES[0])?;
    let digest = sha256(zip);
    ensure!(declared==digest, "nodekeep-dist.zip.sha256 does not match nodekeep-dist.zip content");
    ensure!(digest==i.hashes[0], "nodekeep-dist.zip SHA-256 differs from independent expected digest");
    let m = build_info(info).map_err(diagnostic)?;
    ensure!(m.len()==KEYS.len() && KEYS.iter().all(|key|m.contains_key(key)),
        "dist-build-info.txt keys do not match the required set exactly");
    ensure!(m["package_name"]=="nodekeep", "build-info package_name must be nodekeep");
    ensure!(m["version"]==i.version, "build-info version must equal Rust version");
    ensure!(m["checkout_head"]==i.sha, "build-info checkout_head must equal locked main SHA");
    ensure!(m["event_sha"]==i.sha, "build-info event_sha must equal locked main SHA");
    let short = m["short_sha"];
    ensure!((7..=12).contains(&short.len()) && i.sha.starts_with(short), "build-info short_sha must be a prefix of locked main SHA");
    ensure!(m["pr_head"].is_empty(), "build-info pr_head must be empty");
    ensure!(m["ref"]=="refs/heads/main", "build-info ref must be refs/heads/main");
    ensure!(m["event_name"]=="workflow_dispatch", "expected manual build");
    ensure!(m["repository"]==REPO, "wrong build repository");
    ensure!(m["dist_zip_name"]==FILES[0], "wrong archive name");
    ensure!(m["distribution_channel"]=="stable", "not stable");
    ensure!(m["distribution_note"]=="Stable main build. Publication requires independent review and approval.",
        "wrong distribution note");
    ensure!(m["distributable"]=="true", "build-info distributable must be true");
    let count = m["dist_file_count"];
    let n = count.parse::<usize>().ok().filter(|_|count.bytes().all(|b|b.is_ascii_digit()))
        .ok_or("build-info dist_file_count must be an integer")?;
    for key in ["license_sha256","third_party_notices_sha256","dist_manifest_sha256","dist_zip_sha256"] {
        ensure!(hex(m[key],64), "build-info {key} invalid");
    }
    ensure!(m["dist_zip_sha256"]==digest, "build-info dist_zip_sha256 must equal actual nodekeep-dist.zip SHA-256");
    ensure!(m["license_sha256"]==sha256(&c.license), "build-info license_sha256 must equal tracked LICENSE SHA-256");
    ensure!(m["third_party_notices_sha256"]==sha256(&c.notices), "build-info third_party_notices_sha256 must equal tracked notices SHA-256");
    let bundle = dist(zip,Expected { license:Some(&c.license), notices:Some(&c.notices),
        count:Some(n), manifest:Some(m["dist_manifest_sha256"]), dir:None })
        .map_err(diagnostic)?;
    let release = bundle.files.get("index.html").and_then(|html| {
        std::str::from_utf8(html).ok()?.split("data-release=\"").skip(1)
            .filter_map(|s|s.split_once('"')).map(|(id,_)|id).find(|id|hex(id,20))
    }).ok_or("missing Rust release identifier")?;
    for name in ["boot.js","dashboard.js","dashboard_bg.wasm"] {
        ensure!(bundle.files.contains_key(&format!("assets/{release}/{name}")), "missing {name}");
    }
    let worker = bundle.files.get("sw.js").filter(|w|!w.is_empty()).ok_or("worker mismatch")?;
    ensure!(bundle.files.get("nodekeep-beta-sw.js")==Some(worker), "worker mismatch");
    Ok((count.into(),bundle.manifest))
}
