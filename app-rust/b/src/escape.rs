//! Decode one candidate token. The matcher also follows its literal spelling.
//! Never decode a replacement a second time.
#[path = "html_names.rs"]
mod html_names;

fn number(bytes: &[u8], radix: u32) -> Option<u32> {
    if bytes.is_empty() { return None; }
    bytes.iter().try_fold(0u32, |n,&b| n.checked_mul(radix)?.checked_add((b as char).to_digit(radix)?))
}

fn entity(src: &[u8]) -> Option<(usize, &str)> {
    let end = src.iter().position(|b| !b.is_ascii_alphanumeric())?;
    if *src.get(end)? != b';' { return None; }
    let name = std::str::from_utf8(&src[..end]).ok()?;
    let index = html_names::NAMES.binary_search_by_key(&name, |&(key,_)| key).ok()?;
    Some((end+2, html_names::NAMES[index].1))
}

// Byte escapes can span a UTF-8 scalar. The other escapes denote code points.
pub(super) fn token<'a>(s: &'a [u8], buf: &'a mut [u8;4]) -> Option<(usize,&'a [u8])> {
    let (width,code) = match *s.first()? {
        b'+' => return Some((1,b" ")),
        b'%' => { buf[0] = number(s.get(1..3)?,16)? as u8; return Some((3,&buf[..1])); }
        b'&' if s.get(1)==Some(&b'#') => {
            let (at,base) = if matches!(s.get(2),Some(b'x'|b'X')) { (3,16) } else { (2,10) };
            let end = at + s[at..].iter().position(|b| !b.is_ascii_hexdigit())?;
            if s[end]!=b';' { return None; }
            (end+1,number(&s[at..end],base)?)
        }
        b'&' => { let (n,v) = entity(&s[1..])?; return Some((n,v.as_bytes())); }
        b'\\' => match *s.get(1)? {
            b'/' | b'\\' | b'"' | b'\'' => return Some((2,&s[1..2])),
            b'x' => { buf[0]=number(s.get(2..4)?,16)? as u8; return Some((4,&buf[..1])); }
            b'U' => (10,number(s.get(2..10)?,16)?),
            b'u' => {
                let hi = number(s.get(2..6)?,16)?;
                if (0xd800..=0xdbff).contains(&hi) {
                    if s.get(6..8)? != b"\\u" { return None; }
                    let lo=number(s.get(8..12)?,16)?;
                    if !(0xdc00..=0xdfff).contains(&lo) { return None; }
                    (12,0x10000 + ((hi-0xd800)<<10) + lo-0xdc00)
                } else { (6,hi) }
            }
            _ => return None,
        },
        _ => return None,
    };
    Some((width,char::from_u32(code)?.encode_utf8(buf).as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_references_are_sorted_and_round_trip() {
        for &(name, value) in html_names::NAMES {
            let source = format!("&{name};");
            let mut buf = [0; 4];
            assert!(token(source.as_bytes(), &mut buf) == Some((source.len(), value.as_bytes())));
        }
    }

    #[test]
    fn malformed_escapes_do_not_consume_literal_bytes() {
        for source in [r"\uD800", r"\uDF00", r"\uD800\u0041", r"\U00110000",
                       r"\xG0", "%Q0", "&#;", "&#x;", "&#999999999999;", "&amp"] {
            assert!(token(source.as_bytes(), &mut [0;4]).is_none());
        }
    }
}
