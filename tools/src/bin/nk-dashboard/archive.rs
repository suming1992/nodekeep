use super::*;
use nodekeep_tools::crc32;
use std::io::Write;

// ZIP_STORED, classic ZIP32 only. Share the fixed fields between both headers.
pub fn write_zip(dir: &Path) -> Result<()> {
    let mut zip = Vec::new();
    let mut central = Vec::new();
    let paths = paths(&dir.join("dist"))?;
    let count = u16::try_from(paths.len())?;
    ensure!(count < u16::MAX, "ZIP64 count");
    for path in paths {
        let name = format!("dist/{}", path.to_str().ok_or("invalid path")?);
        let bytes = fs::read(dir.join(&name))?;
        let size = u32::try_from(bytes.len())?;
        let offset = u32::try_from(zip.len())?;
        ensure!(size < u32::MAX && offset < u32::MAX, "ZIP64 size");
        let flags: u16 = if name.is_ascii() { 0 } else { 0x800 };
        let mut fields = Vec::new();
        for word in [20, flags, 0, 0, 33] {
            fields.extend(word.to_le_bytes());
        }
        for value in [crc32(&bytes), size, size] {
            fields.extend(value.to_le_bytes());
        }
        fields.extend(u16::try_from(name.len())?.to_le_bytes());
        fields.extend([0; 2]);

        zip.extend(b"PK\x03\x04");
        zip.extend(&fields);
        zip.extend(name.as_bytes());
        zip.extend(bytes);
        central.extend(b"PK\x01\x02\x14\x03");
        central.extend(fields);
        central.extend([0; 6]);
        central.extend((0o100644u32 << 16).to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    ensure!(zip.len() + central.len() < u32::MAX as usize, "ZIP64 offset");
    let start = zip.len() as u32;
    let len = central.len() as u32;
    zip.extend(central);
    zip.extend(b"PK\x05\x06");
    zip.extend([0; 4]);
    zip.extend(count.to_le_bytes());
    zip.extend(count.to_le_bytes());
    zip.extend(len.to_le_bytes());
    zip.extend(start.to_le_bytes());
    zip.extend([0; 2]);
    fs::File::create_new(dir.join(ZIP))?.write_all(&zip)?;
    Ok(())
}
