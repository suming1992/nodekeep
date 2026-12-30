use super::*;

const MAIN: &str = "refs/heads/main";

fn check_names(zip: &Path, sha: &Path) -> Result<()> {
    ensure!(zip.file_name() == Some(ZIP.as_ref()) && sha.file_name() == Some(SHA.as_ref()),
        "wrong dashboard archive or checksum name");
    Ok(())
}

pub fn local(cfg: &Config, source: &Checkout, dir: &Path) -> Result<String> {
    let zip = dir.join(ZIP);
    let sha = dir.join(SHA);
    check_names(&zip, &sha)?;
    for path in [&zip, &sha] {
        ensure!(fs::symlink_metadata(path)?.is_file(), "non-regular artifact");
    }
    let bytes = fs::read(zip)?;
    let digest = sha256(&bytes);
    ensure!(fs::read(sha)? == format!("{digest}  {ZIP}\n").as_bytes(), "checksum mismatch");
    let out = dir.join("dist");
    ensure!(fs::symlink_metadata(&out)?.is_dir(), "invalid dist directory");
    let archive = dashboard(&bytes, Expected { dir: Some(&out), ..Default::default() })?;
    for (name, expected) in &cfg.legal {
        ensure!(archive.files.get(name) == Some(expected), "wrong legal file: {name}");
    }
    ensure!(archive.files.contains_key("sw.js") && archive.files.get("sw.js") ==
        archive.files.get("nodekeep-beta-sw.js"), "service worker aliases differ");
    let Checkout { head, short, reference } = source;
    let text = format!("package_name=nodekeep
checkout_head={head}
short_sha={short}
event_sha={head}
pr_head=
ref={reference}
event_name=local
repository={}
version={}
dist_file_count={}
license_sha256={}
third_party_notices_sha256={}
dist_manifest_sha256={}
dist_zip_name={ZIP}
dist_zip_sha256={digest}
distributable=false
distribution_channel=stable
distribution_note=Internal verification only
", cfg.repository, cfg.version, archive.files.len(), sha256(&archive.files["LICENSE"]),
        sha256(&archive.files[NOTICE]), archive.manifest);
    ensure!(build_info(text.as_bytes())?.len() == 18, "invalid build metadata");
    Ok(text)
}

pub fn verify(cfg: &Config, source: &Checkout, dir: &Path) -> Result<()> {
    let path = dir.join(INFO);
    ensure!(fs::symlink_metadata(&path)?.is_file(), "non-regular build info");
    let text = fs::read(path)?;
    build_info(&text)?;
    ensure!(text == local(cfg, source, dir)?.as_bytes(), "local build metadata mismatch");
    println!("Verified local dashboard, checksums, legal files and build metadata");
    Ok(())
}

fn context(cfg: &Config, source: &Checkout, os: &str, get: impl Fn(&str) -> Option<String>) -> Result<()> {
    let head = &source.head;
    ensure!(head.len() == 40 && head.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "invalid checkout SHA");
    ensure!(source.reference == MAIN && cfg.repository == "suming1992/nodekeep"
        && valid_version(&cfg.version) && !cfg.version.contains('-'), "not a stable main build");
    let workflow = format!("{}/.github/workflows/dashboard-local.yml@{MAIN}", cfg.repository);
    for (key, value) in [
        ("GITHUB_ACTIONS", "true"), ("NK_RUNNER_ENVIRONMENT", "github-hosted"),
        ("GITHUB_REPOSITORY", cfg.repository.as_str()), ("GITHUB_WORKFLOW_REF", &workflow),
        ("GITHUB_WORKFLOW_SHA", head), ("GITHUB_EVENT_NAME", "workflow_dispatch"),
        ("GITHUB_REF", MAIN), ("GITHUB_SHA", head),
    ] {
        ensure!(get(key).as_deref() == Some(value), "incorrect workflow context: {key}");
    }
    ensure!(os == "linux", "requires hosted Linux runner");
    Ok(())
}

pub(super) fn promote(text: &str) -> String {
    text.replace("\nevent_name=local\n", "\nevent_name=workflow_dispatch\n")
        .replace("\ndistributable=false\n", "\ndistributable=true\n")
        .replace("\ndistribution_note=Internal verification only\n",
            "\ndistribution_note=Stable main build. Publication requires independent review and approval.\n")
}

pub fn official(cfg: &Config, source: &Checkout, dir: &Path) -> Result<()> {
    context(cfg, source, env::consts::OS, |key| env::var(key).ok())?;
    verify(cfg, source, dir)?;
    let info = dir.join(INFO);
    let expected = local(cfg, source, dir)?;
    ensure!(fs::read(&info)? == expected.as_bytes(), "build metadata changed");
    let tmp = dir.join("dist-build-info.tmp");
    std::io::Write::write_all(&mut fs::File::create_new(&tmp)?, promote(&expected).as_bytes())?;
    fs::rename(tmp, info)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_context() {
        let mut cfg = Config { version: "4.0.1".into(), repository: "suming1992/nodekeep".into(), legal: vec![] };
        let mut source = Checkout { head: "a".repeat(40), short: "aaaaaaa".into(), reference: MAIN.into() };
        let good = source.head.clone();
        let head = source.head.clone();
        let vars = [
            ("GITHUB_ACTIONS", "true"), ("NK_RUNNER_ENVIRONMENT", "github-hosted"),
            ("GITHUB_REPOSITORY", "suming1992/nodekeep"),
            ("GITHUB_WORKFLOW_REF", "suming1992/nodekeep/.github/workflows/dashboard-local.yml@refs/heads/main"),
            ("GITHUB_WORKFLOW_SHA", &head), ("GITHUB_EVENT_NAME", "workflow_dispatch"),
            ("GITHUB_REF", MAIN), ("GITHUB_SHA", &head),
        ];
        let get = |k: &str| vars.iter().find(|(key,_)| k == *key).map(|(_,v)| v.to_string());
        context(&cfg, &source, "linux", get).unwrap();
        assert_eq!(context(&cfg, &source, "macos", get).unwrap_err().to_string(),
            "requires hosted Linux runner");
        for (wrong,_) in vars {
            assert!(context(&cfg, &source, "linux", |k| if k == wrong { Some("other".into()) } else { get(k) }).is_err(), "{wrong}");
        }
        source.reference = "refs/heads/test".into();
        assert!(context(&cfg, &source, "linux", get).is_err());
        source.reference = MAIN.into();
        for bad in ["A".repeat(40), "a".repeat(39)] {
            source.head = bad;
            assert!(context(&cfg, &source, "linux", get).is_err());
        }
        source.head = good;
        cfg.version = "0.0.0-local".into();
        assert!(context(&cfg, &source, "linux", get).is_err());
        cfg.version = "4.0.1-beta.1".into();
        assert!(context(&cfg, &source, "linux", get).is_err());
        cfg.version = "4.0.1".into();
        cfg.repository = "fork/nodekeep".into();
        assert!(context(&cfg, &source, "linux", get).is_err());
    }

    #[test]
    fn old_names() {
        for (zip,sha) in [("dist.zip", SHA), (ZIP, "dist.zip.sha256"), ("dist.zip", "dist.zip.sha256")] {
            assert!(check_names(Path::new(zip), Path::new(sha)).is_err());
        }
    }
}
