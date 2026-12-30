use nodekeep_tools::{checksum, dist, sha256, Expected};
use std::{collections::HashMap, env, fs, path::Path, process::ExitCode};

fn read(path: &str) -> Result<Vec<u8>,String> {
    fs::read(path).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => format!("ENOENT: no such file or directory, open '{path}'"),
        std::io::ErrorKind::PermissionDenied => format!("EACCES: permission denied, open '{path}'"),
        std::io::ErrorKind::IsADirectory => "EISDIR: illegal operation on a directory, read".into(),
        _ => err.to_string(),
    })
}

fn run(mut args: impl Iterator<Item=String>) -> Result<String,String> {
    let name = match args.next().as_deref() {
        Some("verify-dist") => "dist.zip",
        Some("verify-dashboard") => "nodekeep-dist.zip",
        _ => return Err("usage: nk-archive-verify.mjs verify-dist --zip <file> --sha256-file <file> [--expected-dir <dir>] --license <file> --notices <file> [--print-manifest-sha]".into()),
    };
    let mut opts = HashMap::new();
    let mut print_hash = false;
    let required = ["--zip","--sha256-file","--license","--notices"];
    while let Some(key) = args.next() {
        if key == "--print-manifest-sha" {
            print_hash = true;
            continue;
        }
        if !key.starts_with("--") { return Err(format!("unexpected argument: {key}")); }
        if !required.contains(&key.as_str()) && key != "--expected-dir" {
            return Err(format!("unexpected option: {key}"));
        }
        let value = args.next().ok_or_else(|| format!("missing value for {key}"))?;
        if opts.insert(key.clone(),value).is_some() {
            return Err(format!("duplicate option: {key}"));
        }
    }
    for key in required {
        if opts.get(key).is_none_or(String::is_empty) {
            return Err(format!("missing required option {key}"));
        }
    }
    if name == "nodekeep-dist.zip" && (!Path::new(&opts["--zip"]).ends_with(name)
        || !Path::new(&opts["--sha256-file"]).ends_with("nodekeep-dist.zip.sha256")) {
        return Err("expected nodekeep-dist.zip and nodekeep-dist.zip.sha256".into());
    }
    let zip = read(&opts["--zip"])?;
    let sidecar = read(&opts["--sha256-file"])?;
    let declared = checksum(&sidecar,name)?;
    let actual = sha256(&zip);
    if actual != declared {
        return Err(format!("{name} SHA-256 {actual} differs from sha256 file {declared}"));
    }
    let license = read(&opts["--license"])?;
    let notices = read(&opts["--notices"])?;
    let validate = if name == "nodekeep-dist.zip" { nodekeep_tools::dashboard } else { dist };
    let result = validate(&zip,Expected {
        dir: opts.get("--expected-dir").filter(|v| !v.is_empty()).map(Path::new),
        license: Some(&license),
        notices: Some(&notices),
        ..Expected::default()
    })?;
    if print_hash { return Ok(result.manifest); }
    Ok(format!(r#"{{
  "zipSha256": "{actual}",
  "manifestSha256": "{}",
  "fileCount": {},
  "totalBytes": {},
  "licenseSha256": "{}",
  "noticesSha256": "{}"
}}"#,result.manifest,result.files.len(),result.total,sha256(&license),sha256(&notices)))
}

fn main() -> ExitCode {
    match run(env::args().skip(1)) {
        Ok(text) => { println!("{text}"); ExitCode::SUCCESS }
        Err(err) => { eprintln!("nk-archive-verify: {err}"); ExitCode::FAILURE }
    }
}

#[cfg(test)]
#[path = "nk-archive-verify/legacy.rs"]
mod legacy;
