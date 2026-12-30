//! Offline archive validation. Match the Node validator's check order and
//! diagnostics, including UTF-16 ordering and TextDecoder's initial BOM removal.
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::{fs, path::Path};

type Result<T> = std::result::Result<T, String>;
pub type Files = HashMap<String, Vec<u8>>;

macro_rules! reject {
    ($cond:expr, $($arg:tt)*) => {
        if $cond { return Err(format!($($arg)*)); }
    };
}

mod zip;
mod deflate;

pub fn sha256(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn decode<'a>(data: &'a [u8], what: &str) -> Result<&'a str> {
    let text = std::str::from_utf8(data).map_err(|_| format!("{what} is not valid UTF-8"))?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn controls(s: &str,lf: bool) -> bool {
    s.chars().any(|c| !(lf && c == '\n') && (c.is_control()
        || matches!(c as u32, 0xfeff | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f)))
}

pub fn checksum<'a>(data: &'a [u8], name: &str) -> Result<&'a str> {
    let text = decode(data, "sha256 file")?;
    reject!(controls(text,true), "sha256 file contains control characters");
    let hash = text.strip_suffix('\n').unwrap_or(text)
        .strip_suffix(&format!("  {name}")).unwrap_or("");
    reject!(hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_digit() || matches!(b,b'a'..=b'f')),
        "sha256 file must be exactly one line \"<64 lowercase hex>  {name}\"");
    Ok(hash)
}

pub fn notes(data: &[u8]) -> Result<&str> {
    reject!(data.is_empty(), "release notes must not be empty");
    reject!(data.len() > 65536, "release notes exceed size limit");
    let text = decode(data,"release notes").map_err(|_| "release notes must be valid UTF-8")?;
    reject!(controls(text,true), "release notes contain forbidden control characters");
    reject!(text.trim().is_empty(), "release notes must not be blank");
    Ok(text)
}

pub fn build_info(data: &[u8]) -> Result<HashMap<&str,&str>> {
    let text = decode(data,"dist-build-info.txt")?;
    reject!(controls(text,true), "dist-build-info.txt contains control characters");
    let body = text.strip_suffix('\n').ok_or("dist-build-info.txt must end with a newline")?;
    let mut out = HashMap::new();
    for line in body.split('\n') {
        reject!(line.is_empty(), "dist-build-info.txt contains a blank line");
        let Some((key,value)) = line.split_once('=').filter(|(k,_)| !k.is_empty()) else {
            let prefix: Vec<_> = line.encode_utf16().take(60).collect();
            return Err(format!("malformed dist-build-info.txt line: {}",String::from_utf16_lossy(&prefix)));
        };
        reject!(!key.as_bytes()[0].is_ascii_lowercase()
            || !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
            "invalid dist-build-info.txt key: {key}");
        reject!(out.insert(key,value).is_some(),"duplicate dist-build-info.txt key: {key}");
    }
    Ok(out)
}

fn sorted<'a>(names: impl Iterator<Item=&'a str>) -> Vec<&'a str> {
    let mut names: Vec<_> = names.collect();
    names.sort_by(|a,b| a.encode_utf16().cmp(b.encode_utf16()));
    names
}

pub fn outer(data: &[u8], expected: &[&str]) -> Result<Files> {
    let entries = zip::parse(data)?;
    reject!(entries.iter().any(|e| e.dir()), "artifact archive must not contain directory entries");
    reject!(entries.len() != expected.len(), "artifact archive must contain exactly the expected files");
    for (a,b) in sorted(entries.iter().map(|e| e.name)).iter()
        .zip(sorted(expected.iter().copied())) {
        reject!(*a != b, "unexpected or missing artifact archive entry: {a}");
    }
    zip::check_streams(&entries)?;
    zip::extract(&entries)
}

#[derive(Default)]
pub struct Expected<'a> {
    pub dir: Option<&'a Path>,
    pub license: Option<&'a [u8]>,
    pub notices: Option<&'a [u8]>,
    pub count: Option<usize>,
    pub manifest: Option<&'a str>,
}

pub struct Dist {
    pub files: Files,
    pub manifest: String,
    pub total: usize,
}

fn walk(root: &Path, rel: &Path, files: &mut Files) -> Result<()> {
    let dir = root.join(rel);
    let items = fs::read_dir(&dir).map_err(|e| {
        let path = std::path::absolute(&dir).unwrap_or(dir);
        let name = path.display().to_string();
        let name = name.trim_end_matches('/');
        match e.kind() {
            std::io::ErrorKind::NotFound => format!("ENOENT: no such file or directory, scandir '{name}'"),
            std::io::ErrorKind::NotADirectory => format!("ENOTDIR: not a directory, scandir '{name}'"),
            std::io::ErrorKind::PermissionDenied => format!("EACCES: permission denied, scandir '{name}'"),
            _ => e.to_string(),
        }
    })?;
    let mut paths = items.map(|r| r.map(|e| rel.join(e.file_name())))
        .collect::<std::io::Result<Vec<_>>>().map_err(|e| e.to_string())?;
    paths.sort();
    for path in paths {
        let full = root.join(&path);
        let st = fs::symlink_metadata(&full).map_err(|e| e.to_string())?;
        let name = path.to_str().ok_or("invalid UTF-8 path")?;
        reject!(st.is_symlink(),"expected dist contains a symlink: {name}");
        if st.is_dir() {
            walk(root,&path,files)?;
        } else {
            reject!(!st.is_file(),"expected dist contains a non-regular entry: {name}");
            files.insert(name.to_owned(),fs::read(full).map_err(|e| e.to_string())?);
        }
    }
    Ok(())
}

pub fn dist(data: &[u8], expected: Expected<'_>) -> Result<Dist> {
    validate_dist(data, expected, false)
}

/// Only the official dashboard format requires every entry to be ZIP_STORED.
pub fn dashboard(data: &[u8], expected: Expected<'_>) -> Result<Dist> {
    validate_dist(data, expected, true)
}

fn validate_dist(data: &[u8], expected: Expected<'_>, stored_only: bool) -> Result<Dist> {
    let entries = zip::parse(data)?;
    reject!(stored_only && entries.iter().any(|e| !e.stored()),
        "dashboard archive must contain only stored entries");
    for name in ["dist/LICENSE","dist/THIRD_PARTY_NOTICES.md"] {
        reject!(!entries.iter().any(|e| e.name == name),"archive is missing {name}");
    }
    let raw = zip::extract(&entries)?;
    let mut dirs = Vec::new();
    for e in &entries {
        let name = e.name;
        if e.dir() {
            reject!(!name.starts_with("dist/"),"directory entry outside dist/ boundary: {name}");
            dirs.push(name);
        } else {
            reject!(!name.starts_with("dist/"),"file entry outside dist/ boundary: {name}");
        }
    }
    for e in entries.iter().filter(|e| !e.dir()) {
        for (i,_) in e.name.match_indices('/').skip(1) {
            reject!(raw.contains_key(&e.name[..i]),"file path conflicts with directory: {}",e.name);
        }
    }
    let mut parents = HashSet::new();
    for e in &entries {
        for (i,_) in e.name.trim_end_matches('/').match_indices('/') {
            parents.insert(&e.name[..=i]);
        }
    }
    for d in dirs.into_iter().filter(|d| *d != "dist/") {
        let path = &d[..d.len()-1];
        reject!(raw.contains_key(path),"directory entry conflicts with file: {path}");
        reject!(!parents.contains(d),"extra directory entry with no children: {d}");
    }
    let files: Files = raw.into_iter().map(|(k,v)| (k[5..].to_owned(),v)).collect();
    reject!(expected.license.is_some_and(|b| b != files["LICENSE"]),
        "dist/LICENSE is not byte-identical to repository LICENSE");
    reject!(expected.notices.is_some_and(|b| b != files["THIRD_PARTY_NOTICES.md"]),
        "dist/THIRD_PARTY_NOTICES.md is not byte-identical to public/THIRD_PARTY_NOTICES.md");
    let names = sorted(files.keys().map(String::as_str));
    if let Some(root) = expected.dir {
        let mut disk = Files::new();
        walk(root,Path::new(""),&mut disk)?;
        reject!(disk.len() != files.len(),"archive file count differs from built dist/");
        for (a,b) in sorted(disk.keys().map(String::as_str)).into_iter().zip(&names) {
            reject!(a != *b,"unexpected or missing archive entry under dist/: {a}");
            reject!(disk[a] != files[a],"archive entry differs from built dist/: {a}");
        }
    }
    let mut hash = Sha256::new();
    let mut total = 0;
    for name in names {
        let buf = &files[name];
        total += buf.len();
        hash.update(format!("{name}\t{}\t{}\n",buf.len(),sha256(buf)));
    }
    let manifest = format!("{:x}",hash.finalize());
    if let Some(n) = expected.count {
        reject!(n != files.len(),"dist file count {} differs from expected {n}",files.len());
    }
    reject!(expected.manifest.is_some_and(|v| v != manifest),"dist manifest SHA-256 differs from expected value");
    Ok(Dist { files, manifest, total })
}

pub use zip::crc32;

/// Keep central-directory order for the pinned dashboard font bundle.
pub fn ordered_files(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let entries = zip::parse(data)?;
    let mut files = zip::extract(&entries)?;
    Ok(entries.iter().filter(|e| !e.dir())
        .map(|e| (e.name.to_owned(), files.remove(e.name).unwrap())).collect())
}
