use super::*;
use sha1::{Digest, Sha1};

pub(super) struct Content {
    pub notes_id: String,
    pub notes: Vec<u8>,
    pub license: Vec<u8>,
    pub notices: Vec<u8>,
    pub workflow_id: String,
    pub workflow: Vec<u8>,
}

fn base64(text: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let (mut value, mut bits, mut pad) = (0u16, 0, 0);
    for b in text.bytes() {
        let n = match b {
            b'\r' | b'\n' => continue,
            b'=' => { pad += 1; continue; }
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("blob payload is not base64".into()),
        };
        ensure!(pad == 0, "blob payload is not base64");
        value = (value << 6) | u16::from(n);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((value >> bits) as u8);
        }
    }
    ensure!(matches!((bits,pad),(0,0)|(2,1)|(4,2)), "blob payload is not base64");
    Ok(out)
}

fn blob(api: &mut Client, id: &str) -> Result<Vec<u8>> {
    let v = api.json(&format!("git/blobs/{id}"))?;
    ensure!(v["encoding"] == "base64", "blob payload is not base64");
    let data = base64(v["content"].as_str().ok_or("blob payload is not base64")?)?;
    let mut h = Sha1::new();
    h.update(format!("blob {}\0",data.len()));
    h.update(&data);
    ensure!(format!("{:x}",h.finalize()) == id, "blob content does not match git blob sha");
    Ok(data)
}

pub(super) fn load(api: &mut Client, root: &Path, i: &Input) -> Result<Content> {
    let head = api.json("git/ref/heads/main")?;
    let sha = head["object"]["sha"].as_str().filter(|s|hex(s,40)).ok_or("main ref payload missing full SHA")?;
    ensure!(sha == i.sha, "main SHA is {sha}, but locked/approved main SHA is {}",i.sha);
    let response = api.json(&format!("git/trees/{sha}?recursive=1"))?;
    ensure!(response.get("truncated").is_none_or(|v|v == false), "git tree response truncated");
    let tree = response["tree"].as_array().ok_or("git tree payload missing tree array")?;
    let entry = |path: &str, label: &str| -> Result<&str> {
        let mut matches = tree.iter().filter(|v|v["path"] == path);
        let first = matches.next();
        ensure!(first.is_some() && matches.next().is_none(), "tracked path missing or duplicated in git tree: {label} ({path})");
        let e = first.unwrap();
        ensure!(e["type"] == "blob", "{label} must be a tracked blob");
        ensure!(e["mode"] == "100644", "{label} must be a regular tracked file (mode 100644)");
        e["sha"].as_str().filter(|s| hex(s,40)).ok_or_else(||format!("{label} tree entry missing blob sha"))
    };
    for path in ["app-rust/b/version","app-rust/b/repository"] {
        ensure!(regular(root,path)? == blob(api,entry(path,path)?)?, "untracked {path}");
    }
    let notes_id = entry(NOTES,"fixed release notes")?;
    let license_id = entry("LICENSE","LICENSE")?;
    let notices_id = entry(NOTICE,"third-party notices")?;
    let workflow_id = entry(WORKFLOW,"verify workflow")?;
    // The legacy Promise.all initiates these four reads in this order.
    let notes = blob(api,notes_id);
    let license = blob(api,license_id);
    let notices = blob(api,notices_id);
    let workflow = blob(api,workflow_id);
    let (notes,license,notices,workflow) = (notes?,license?,notices?,workflow?);
    for (path,data) in [(NOTES,&notes),(WORKFLOW,&workflow)] {
        ensure!(regular(root,path)? == *data, "local {path} differs from tracked blob at locked main SHA");
    }
    let text = nodekeep_tools::notes(&notes)?;
    let version = &i.version;
    let readme = blob(api,entry("README.md","README")?)?;
    ensure!(String::from_utf8_lossy(&readme).contains(&format!("Latest release (**v{version}**): <https://github.com/{REPO}/releases/tag/v{version}>")),
        "README release link version mismatch");
    ensure!(text.contains(&format!("**NodeKeep v{version}**")), "release notes version mismatch");
    let third = std::str::from_utf8(&notices).map_err(|_|"THIRD_PARTY_NOTICES.md is not valid UTF-8")?;
    ensure!(third.contains(&format!("[NodeKeep v{version}](https://github.com/{REPO})")), "notices version mismatch");
    let legal = std::str::from_utf8(&license).map_err(|_|"LICENSE is not valid UTF-8")?;
    for (needle,reason) in [("Copyright 2024 Zephyruso","upstream copyright notice"),
        ("Permission is hereby granted, free of charge","full MIT text"),
        ("THE SOFTWARE IS PROVIDED","MIT warranty disclaimer")] {
        ensure!(legal.contains(needle), "LICENSE must retain {reason}");
    }
    Ok(Content { notes_id: notes_id.into(), notes, license, notices, workflow_id: workflow_id.into(), workflow })
}
