// One JS single-quoted string, one Latin-1 code point per WASM byte.
// Escape NUL, line breaks, delimiters and template markers before hashing.
pub fn encode(bytes:&[u8])->String {
    let mut out=String::with_capacity(bytes.len());
    for &b in bytes {
        match b {
            0=>out.push_str("\\x00"),
            b'\n'=>out.push_str("\\n"),
            b'\r'=>out.push_str("\\r"),
            b'\''=>out.push_str("\\'"),
            b'\\'=>out.push_str("\\\\"),
            b'@'=>out.push_str("\\x40"),
            _=>out.push(char::from(b)),
        }
    }
    out
}

pub fn decode(text:&str)->Option<Vec<u8>> {
    let mut bytes=Vec::new();
    let mut chars=text.chars();
    while let Some(c)=chars.next() {
        bytes.push(match c {
            '\\'=>match chars.next()? {
                'n'=>10, 'r'=>13, '\''=>39, '\\'=>92,
                'x'=>match (chars.next()?,chars.next()?) {
                    ('0','0')=>0, ('4','0')=>64, _=>return None,
                },
                _=>return None,
            },
            '\0'|'\r'|'\n'|'\''|'@'=>return None,
            _=>u8::try_from(c).ok()?,
        });
    }
    Some(bytes)
}
