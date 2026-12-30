mod common;
use common::{archive,item};
use nodekeep_tools::{build_info,checksum,crc32,dist,notes,outer,Expected};

#[test]
fn strict_text_and_crc() {
    assert_eq!(crc32(b"123456789"),0xcbf43926);
    assert!(notes(b"ok\n").is_ok());
    assert!(notes(b"\xff").is_err());
    assert!(notes(b"\r").is_err());
    assert!(build_info(b"a=b\n").is_ok());
    assert!(build_info(b"a=b\na=c\n").is_err());
    assert!(checksum(format!("{}  dist.zip\n","a".repeat(64)).as_bytes(),"dist.zip").is_ok());
    assert!(checksum(format!("{}  dist.zip\n","A".repeat(64)).as_bytes(),"dist.zip").is_err());
}

#[test]
fn reject_invalid_structure_before_decompression() {
    let mut bad = item("dist/LICENSE",b"x");
    bad.bytes.clear();
    for name in ["../bad","/outside","dist\\file","dist/license","dist/LICENSE"] {
        let zip = archive(&[bad.clone(),item(name,b"")]);
        let error = dist(&zip,Expected::default()).err().unwrap();
        assert!(!error.contains("deflate") && !error.contains("missing"),"{error}");
    }
    let mut link = item("file",b"target");
    link.mode = 0o120777;
    assert!(outer(&archive(&[link]),&["file"]).unwrap_err().contains("symbolic link"));
}

#[test]
fn bounded_inflate_and_crc() {
    let mut file = item("file",b"abcdef");
    let read = |e| outer(&archive(&[e]),&["file"]);
    assert!(read(item("file",b"")).is_ok());
    file.bytes.extend([1,2]);
    assert!(read(file.clone()).is_ok());
    file.size = 5;
    assert_eq!(read(file.clone()).unwrap_err(),"invalid deflate data: file");
    file.size = 7;
    assert_eq!(read(file.clone()).unwrap_err(),"uncompressed size mismatch: file");
    file.size = 6;
    file.crc ^= 1;
    assert_eq!(read(file.clone()).unwrap_err(),"CRC mismatch: file");
    file.bytes.truncate(1);
    assert_eq!(read(file).unwrap_err(),"invalid deflate data: file");
}

#[test]
fn manifest_and_outer_membership() {
    let zip = archive(&[item("dist/LICENSE",b"L"),item("dist/THIRD_PARTY_NOTICES.md",b"N")]);
    let info = dist(&zip,Expected::default()).unwrap();
    assert_eq!(info.files.len(),2);
    assert_eq!(info.total,2);
    assert!(outer(&zip,&["dist/LICENSE"]).is_err());
    for i in 0..zip.len() {
        assert!(dist(&zip[..i],Expected::default()).is_err());
    }
}

#[test]
fn rejects_oversized_and_trailing_archives() {
    let mut e = item("file",b"x");
    e.size = 64 * 1024 * 1024 + 1;
    assert_eq!(outer(&archive(&[e]),&["file"]).unwrap_err(),"archive entry too large: file");
    let mut zip = archive(&[item("file",b"x")]);
    zip.push(0);
    assert_eq!(outer(&zip,&["file"]).unwrap_err(),"zip EOCD not found");
}

#[test]
fn notices_and_manifest_are_enforced() {
    let zip = archive(&[item("dist/LICENSE",b"L"),item("dist/THIRD_PARTY_NOTICES.md",b"N")]);
    for expected in [
        Expected { license: Some(b"wrong"), ..Default::default() },
        Expected { notices: Some(b"wrong"), ..Default::default() },
        Expected { count: Some(3), ..Default::default() },
        Expected { manifest: Some("wrong"), ..Default::default() },
    ] {
        assert!(dist(&zip,expected).is_err());
    }
}

#[test]
fn dashboard_requires_stored_entries_before_inflate() {
    use nodekeep_tools::{dashboard, ordered_files};
    let mut members = vec![item("dist/LICENSE", b"L"), item("dist/THIRD_PARTY_NOTICES.md", b"N")];
    for (entry, byte) in members.iter_mut().zip(b"LN") {
        entry.method = 0;
        entry.bytes = vec![*byte];
    }
    assert!(dashboard(&archive(&members), Expected::default()).is_ok());
    members.push(item("dist/x", b"compressed"));
    let zip = archive(&members);
    assert!(dist(&zip, Expected::default()).is_ok());
    assert_eq!(ordered_files(&zip).unwrap().len(), 3);
    assert_eq!(outer(&zip, &["dist/LICENSE", "dist/THIRD_PARTY_NOTICES.md", "dist/x"]).unwrap().len(), 3);
    for bytes in [zip, {
        members[2].bytes.clear();
        archive(&members)
    }, {
        members[2] = item("dist/", b"");
        members[2].method = 8;
        archive(&members)
    }] {
        assert_eq!(dashboard(&bytes, Expected::default()).err().unwrap(),
            "dashboard archive must contain only stored entries");
    }
}
