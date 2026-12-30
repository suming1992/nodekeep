use super::{controls, decode, Files, Result};
use std::collections::HashSet;

const ENTRY_LIMIT: usize = 64 * 1024 * 1024;
const TOTAL_LIMIT: usize = 128 * 1024 * 1024;

const fn crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut n = 0;
    while n < 256 {
        let mut value = n as u32;
        let mut k = 0;
        while k < 8 {
            value = (value >> 1) ^ if value & 1 == 1 { 0xedb88320 } else { 0 };
            k += 1;
        }
        table[n] = value;
        n += 1;
    }
    table
}

pub fn crc32(data: &[u8]) -> u32 {
    const TABLE: [u32; 256] = crc_table();
    !data.iter().fold(u32::MAX, |v,b| TABLE[(v as u8 ^ b) as usize] ^ (v >> 8))
}

// All word reads follow a fixed-size header check. ZIP32 offsets are
// widened before addition on the supported 64-bit hosts.
fn word(data: &[u8], pos: usize) -> usize {
    u16::from_le_bytes(data[pos..pos+2].try_into().unwrap()) as usize
}

fn long(data: &[u8], pos: usize) -> usize {
    u32::from_le_bytes(data[pos..pos+4].try_into().unwrap()) as usize
}

fn check_name(name: &str) -> Result<()> {
    reject!(name.is_empty(), "empty archive entry name");
    reject!(name.len() > 1024, "archive entry name too long");
    reject!(controls(name,false), "control character in archive entry name");
    reject!(name.contains('\\'), "backslash in archive entry name");
    reject!(name.starts_with('/'), "absolute archive entry name");
    reject!(name.as_bytes()[0].is_ascii_alphabetic() && name.as_bytes().get(1) == Some(&b':'),
        "drive-letter archive entry name");
    let path = name.strip_suffix('/').unwrap_or(name);
    reject!(path.split('/').any(|s| matches!(s,""|"."|"..")), "invalid archive path segment: {name}");
    Ok(())
}

pub struct Entry<'a> {
    pub name: &'a str,
    payload: &'a [u8],
    size: usize,
    crc: u32,
    method: usize,
}

impl Entry<'_> {
    pub fn dir(&self) -> bool { self.name.ends_with('/') }
    pub fn stored(&self) -> bool { self.method == 0 }
}

pub fn parse(buf: &[u8]) -> Result<Vec<Entry<'_>>> {
    reject!(buf.len() < 22, "archive too small for zip EOCD");
    let end = (buf.len().saturating_sub(65557)..=buf.len()-22).rev()
        .find(|&i| long(buf,i) == 0x06054b50 && i + 22 + word(buf,i+20) == buf.len())
        .ok_or("zip EOCD not found")?;
    let count = word(buf,end+10);
    let length = long(buf,end+12);
    let start = long(buf,end+16);
    reject!(long(buf,end+4) != 0 || word(buf,end+8) != count, "multi-disk zip is not allowed");
    reject!(!(1..=4096).contains(&count), "zip entry count out of allowed range");
    reject!(length == 0xffffffff || start == 0xffffffff, "zip64 is not allowed");
    reject!(start + length > end, "central directory is out of bounds");

    let mut p = start;
    let mut entries = Vec::new();
    let mut names = HashSet::new();
    let mut folded = HashSet::new();
    let mut ranges = Vec::new();
    for _ in 0..count {
        reject!(p + 46 > end, "truncated central directory");
        reject!(long(buf,p) != 0x02014b50, "bad central directory entry signature");
        let method = word(buf,p+10);
        let crc = long(buf,p+16) as u32;
        let compressed = long(buf,p+20);
        let size = long(buf,p+24);
        let name_end = p + 46 + word(buf,p+28);
        let next = name_end + word(buf,p+30) + word(buf,p+32);
        let local = long(buf,p+42);
        reject!(next > end, "central directory entry is truncated");
        reject!(word(buf,p+34) != 0, "multi-disk zip entry is not allowed");
        reject!(word(buf,p+8) & 0x2041 != 0, "encrypted zip entry is not allowed");
        reject!(!matches!(method,0|8), "unsupported zip compression method {method}");
        reject!([compressed,size,local].contains(&0xffffffff), "zip64 is not allowed");
        let name = decode(&buf[p+46..name_end],"archive entry name")?;
        check_name(name)?;
        reject!(!names.insert(name), "duplicate archive entry: {name}");
        reject!(!folded.insert(name.to_lowercase()), "case-insensitive duplicate archive entry: {name}");
        let dir = name.ends_with('/');
        if matches!(buf[p+5],3|19) {
            let kind = word(buf,p+40) & 0o170000;
            reject!(kind == 0o120000, "symbolic link entry is not allowed: {name}");
            reject!(!matches!(kind,0|0o100000|0o040000), "special file entry is not allowed: {name}");
            reject!(kind == 0o040000 && !dir, "directory mode without trailing slash: {name}");
            reject!(kind == 0o100000 && dir, "regular-file mode with trailing slash: {name}");
        }
        reject!(dir && (size != 0 || compressed != 0 || crc != 0), "directory entry carries data: {name}");
        reject!(size > ENTRY_LIMIT, "archive entry too large: {name}");
        reject!(local + 30 > start, "local header out of bounds: {name}");
        reject!(long(buf,local) != 0x04034b50, "bad local header signature: {name}");
        reject!(word(buf,local+8) != method, "local/central method mismatch: {name}");
        reject!(word(buf,local+6) & 0x2041 != 0, "encrypted local entry: {name}");
        let local_end = local + 30 + word(buf,local+26);
        reject!(local_end > start, "local header name out of bounds: {name}");
        reject!(decode(&buf[local+30..local_end],"local entry name")? != name,
            "local/central name mismatch: {name}");
        let offset = local_end + word(buf,local+28);
        let limit = offset + compressed;
        reject!(limit > start, "entry data out of bounds: {name}");
        ranges.push((local,limit));
        entries.push(Entry { name, payload: &buf[offset..limit], size, crc, method });
        p = next;
    }
    reject!(p != start + length, "central directory size mismatch");
    ranges.sort_unstable();
    reject!(ranges.windows(2).any(|w| w[1].0 < w[0].1), "overlapping zip local entries");
    Ok(entries)
}

pub fn extract(entries: &[Entry<'_>]) -> Result<Files> {
    let mut files = Files::new();
    let mut total = 0;
    for e in entries.iter().filter(|e| !e.dir()) {
        let name = e.name;
        total += e.size;
        reject!(total > TOTAL_LIMIT, "archive total uncompressed size too large");
        let data = if e.method == 0 {
            reject!(e.payload.len() != e.size, "stored entry size mismatch: {name}");
            e.payload.to_vec()
        } else {
            miniz_oxide::inflate::decompress_to_vec_with_limit(e.payload,e.size.max(1))
                .map_err(|_| format!("invalid deflate data: {name}"))?
        };
        reject!(data.len() != e.size, "uncompressed size mismatch: {name}");
        reject!(crc32(&data) != e.crc, "CRC mismatch: {name}");
        files.insert(name.to_owned(),data);
    }
    Ok(files)
}

pub(super) fn check_streams(entries: &[Entry<'_>]) -> Result<()> {
    for entry in entries.iter().filter(|e| !e.dir() && !e.stored()) {
        reject!(super::deflate::check(entry.payload).is_none(), "invalid deflate data: {}", entry.name);
    }
    Ok(())
}
