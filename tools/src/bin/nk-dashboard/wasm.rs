use super::*;

fn leb(data: &[u8], pos: &mut usize) -> Result<usize> {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let b = *data.get(*pos).ok_or("truncated WASM length")?;
        *pos += 1;
        ensure!(shift != 28 || b <= 15, "invalid WASM length");
        value |= usize::from(b & 127) << shift;
        if b < 128 { return Ok(value); }
    }
    Err("unterminated WASM length".into())
}

// Copy all non-name sections verbatim, including the original LEB encodings.
pub fn strip(data: &[u8]) -> Result<Vec<u8>> {
    ensure!(data.starts_with(b"\0asm\x01\0\0\0"), "invalid WASM header");
    let mut pos = 8;
    let mut names = None;
    while pos < data.len() {
        let start = pos;
        let kind = data[pos];
        pos += 1;
        let len = leb(data, &mut pos)?;
        ensure!(kind <= 13 && len <= data.len() - pos, "invalid WASM section");
        let end = pos + len;
        if kind == 0 {
            let n = leb(&data[..end], &mut pos)?;
            ensure!(n <= end - pos, "bad custom name");
            if std::str::from_utf8(&data[pos..pos+n])? == "name" {
                ensure!(names.replace(start..end).is_none(), "duplicate name section");
            }
        }
        pos = end;
    }
    let range = names.ok_or("missing name section")?;
    Ok([&data[..range.start], &data[range.end..]].concat())
}
