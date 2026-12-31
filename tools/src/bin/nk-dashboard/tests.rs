use super::*;

fn config() -> Config {
    Config { repository: "suming1992/nodekeep".into(), version: "4.0.1".into(),
        legal: vec![("LICENSE".into(), b"L".to_vec()), (NOTICE.into(), b"abc".to_vec()),
            ("THIRD_PARTY_NOTICES.txt".into(), b"\xef\xbb\xbfabc".to_vec()),
            ("licenses/MiSans-License.pdf".into(), vec![1]), ("licenses/sing-box-LICENSE.txt".into(), vec![2])] }
}

fn source() -> Checkout {
    Checkout { head: "a".repeat(40), short: "aaaaaaa".into(), reference: "refs/heads/main".into() }
}

#[test]
fn reject_dirty_untracked_and_ignored_inputs() -> Result<()> {
    let tmp = Temp::new()?;
    let dir = &tmp.0;
    process::fixture(dir)?;
    process::checkout(dir)?;
    for name in ["extra", "app-rust/b/web/a.hidden", "app-rust/b/licenses/a.hidden", "tracked"] {
        fs::write(dir.join(name), "changed")?;
        let error = process::checkout(dir).unwrap_err().to_string();
        assert!(error.contains(if name.ends_with("hidden") { "ignored files" } else { "clean checkout" }));
        fs::remove_file(dir.join(name))?;
    }
    Ok(())
}

#[test]
fn reject_changed_commit_before_writing_info() -> Result<()> {
    let repo = Temp::new()?;
    process::fixture(&repo.0)?;
    let mut before = process::checkout(&repo.0)?;
    // Keep the branch and abbreviated SHA identical to isolate the full commit check.
    let last = before.head.pop().unwrap();
    before.head.push(if last == '0' { '1' } else { '0' });
    let out = Temp::new()?;
    let err = finish(&config(), &before, &out.0, &repo.0).unwrap_err();
    assert_eq!(err.to_string(), "checkout changed during packaging");
    assert!(!out.0.join(INFO).exists());
    Ok(())
}

#[test]
fn version_and_destination() -> Result<()> {
    for bad in ["01.0.0", "4.0.1\n", "1.2", "1.2.3-beta.01", "1.2.3-beta", "1.2.3-rc.0"] {
        assert!(!valid_version(bad));
    }
    for ok in ["0.0.0-local", "4.0.0-beta.14", "4.0.1"] { assert!(valid_version(ok)); }
    let tmp = Temp::new()?;
    assert!(package(&config(), &source(), &tmp.0.join("out"), "4.0.2").is_err());
    assert!(!tmp.0.join("out").exists());
    assert!(package(&config(), &source(), &tmp.0, "4.0.1").is_err());
    Ok(())
}

#[test]
fn templates_and_wasm() {
    for marker in ["/*@GLUE@*/","@RULES@","'@OPTIONAL@'", "'@CHECKSUMS@'", "@RELEASE@", "@REPOSITORY@", "@VERSION@"] {
        assert!(assets::replace("", marker, 1, "").is_err());
        assert!(assets::replace(&marker.repeat(2), marker, 1, "").is_err());
    }
    let header = b"\0asm\x01\0\0\0";
    let section = b"\0\x05\x04name";
    let join = |s: &[u8]| [&header[..], s].concat();
    assert_eq!(wasm::strip(&join(section)).unwrap(), header);
    assert!(wasm::strip(b"").is_err());
    for bad in [&b""[..], b"\0\x80", b"\0\x80\x80\x80\x80\x10", b"\x0e\0", b"\0\x03\x05ab",
        b"\0\x05abc", b"\0\x02\x01\xff", &section.repeat(2)] {
        assert!(wasm::strip(&join(bad)).is_err());
    }
}

fn seal(dir: &Path) -> Result<()> {
    let zip = dir.join(ZIP);
    if zip.exists() { fs::remove_file(&zip)?; }
    archive::write_zip(dir)?;
    fs::write(dir.join(SHA), format!("{}  {ZIP}\n", sha256(&fs::read(zip)?)))?;
    Ok(())
}

#[test]
fn recheck_all_local_fields_and_artifacts() -> Result<()> {
    let cfg = config();
    let source = source();
    let tmp = Temp::new()?;
    let dir = &tmp.0;
    let out = dir.join("dist");
    fs::create_dir_all(out.join("licenses"))?;
    for (name, data) in &cfg.legal { fs::write(out.join(name), data)?; }
    for name in ["sw.js", "nodekeep-beta-sw.js"] { fs::write(out.join(name), "worker")?; }
    seal(dir)?;
    assert!(archive::write_zip(dir).is_err());
    let text = metadata::local(&cfg, &source, dir)?;
    let info = dir.join(INFO);
    let verify = || metadata::verify(&cfg, &source, dir);
    fs::write(&info, &text)?;
    verify()?;
    let promoted = metadata::promote(&text);
    assert_eq!(promoted.lines().count(), 18);
    assert!(promoted.contains("\ndistributable=true\n"));
    assert_eq!(promoted.lines().zip(text.lines()).filter(|(a,b)| a != b).count(), 3);
    fs::write(&info, promoted)?;
    assert!(verify().is_err());
    for line in text.lines() {
        fs::write(&info, text.replace(line, &format!("{line}wrong")))?;
        assert!(verify().is_err(), "{line}");
    }
    fs::write(&info, &text)?;
    let digest = sha256(&fs::read(dir.join(ZIP))?);
    for bad in [format!("{digest}  dist.zip\n"), format!("{}  {ZIP}\n", "0".repeat(64)),
        format!("{digest}  {ZIP}\n\n")] {
        fs::write(dir.join(SHA), bad)?;
        assert!(verify().is_err());
    }
    for name in cfg.legal.iter().map(|(name,_)| name.as_str()).chain(["sw.js"]) {
        let path = out.join(name);
        let original = fs::read(&path)?;
        fs::write(&path, "wrong")?;
        seal(dir)?;
        assert!(metadata::local(&cfg, &source, dir).is_err(), "{name}");
        fs::write(path, original)?;
    }
    std::os::unix::fs::symlink("LICENSE", out.join("link"))?;
    fs::remove_file(dir.join(ZIP))?;
    assert!(archive::write_zip(dir).is_err());
    Ok(())
}

#[test]
fn worker_embedding() {
    let bytes=(0..=255u8).collect::<Vec<_>>();
    let s=embedded::encode(&bytes);
    assert_eq!(embedded::decode(&s),Some(bytes));
    for bad in ["\\","\\x","\\x01","\\u0040","\r","\n","'","@","\0","Ā"] {
        assert!(embedded::decode(bad).is_none());
    }
    let js=b"exports.setup = setup;exports.install = install;exports.activate = activate;exports.message = message;exports.route = route;";
    let template=include_bytes!("../../../../app-rust/b/web/sw.js");
    let binary=b"\0asm\x01\0\0\0\0\x05\x04name\x0a\x01\0";
    let built=assets::embed(template,js,binary).unwrap();
    assert_ne!(built,template);
    for bad in [&b""[..], &binary[..binary.len()-1], &binary[1..]] {
        assert!(assets::embed(template,js,bad).is_err());
    }
    assert!(assets::embed(template,&js[1..],binary).is_err());
    for marker in ["/*@GLUE@*/","@RULES@"] {
        let text=std::str::from_utf8(template).unwrap();
        for bad in [text.replace(marker,""),text.replace(marker,&marker.repeat(2))] {
            assert!(assets::embed(bad.as_bytes(),js,binary).is_err());
        }
    }
}
