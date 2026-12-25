//! Log-only, page-lifetime matchers. Never used for authentication or persisted.
use memchr::memmem::Finder;
use std::{borrow::Cow, ops::Range};

const MASK: &str = "[redacted]";
const LIMIT: usize = 64 * 1024 * 1024;

struct Pattern {
    finder: Finder<'static>,
    next: Option<usize>,
    marker_offset: Option<usize>,
}

#[derive(Default)]
pub struct Redactor {
    patterns: Vec<Pattern>,
}

impl Redactor {
    pub fn remember(&mut self, password: &str) -> bool {
        if password.is_empty() { return false; }
        let before = self.patterns.len();
        let mut add = |s: &str| {
            if !self.patterns.iter().any(|p| p.finder.needle() == s.as_bytes()) {
                self.patterns.push(Pattern { finder: Finder::new(s).into_owned(), next: None, marker_offset: MASK.find(s) });
            }
        };
        add(password);
        // Encode the needle only. Never decode or normalize unrelated log bytes.
        if password.bytes().any(|b| !unreserved(b)) {
            for hex in [b"0123456789ABCDEF", b"0123456789abcdef"] {
                let mut encoded = String::new();
                for b in password.bytes() {
                    if unreserved(b) { encoded.push(b as char); }
                    else {
                        encoded.push('%');
                        encoded.push(hex[(b >> 4) as usize] as char);
                        encoded.push(hex[(b & 15) as usize] as char);
                    }
                }
                add(&encoded);
            }
        }
        if password.contains(['"', '\\']) {
            // Valid backend passwords contain no control characters.
            let escaped = password.replace('\\', "\\\\").replace('"', "\\\"");
            add(&escaped);
        }
        before != self.patterns.len()
    }

    // One cursor per pattern, including overlapping occurrences. Emit sorted,
    // merged intervals without storing a potentially huge list of matches.
    fn intervals(&mut self, text: &str, mut emit: impl FnMut(Range<usize>)) {
        let bytes = text.as_bytes();
        for p in &mut self.patterns { p.next = p.finder.find(bytes); }
        let mut active: Option<Range<usize>> = None;
        while let Some((start,p)) = self.patterns.iter_mut()
            .filter_map(|p| p.next.map(|i| (i,p))).min_by_key(|(i,_)| *i)
        {
            p.next = p.finder.find(&bytes[start+1..]).map(|i| start+1+i);
            // Skip only hits contained in a literal marker, even on first
            // receipt. A longer credential spanning the marker still matches.
            if let Some(first) = p.marker_offset {
                let needle = p.finder.needle();
                if (first..=MASK.len()-needle.len()).any(|i| {
                    start >= i && MASK.as_bytes()[i..].starts_with(needle)
                        && bytes[start-i..].starts_with(MASK.as_bytes())
                }) { continue; }
            }
            let span = start..start+p.finder.needle().len();
            match &mut active {
                Some(a) if span.start <= a.end => a.end = a.end.max(span.end),
                _ => if let Some(last) = active.replace(span) { emit(last); },
            }
        }
        if let Some(last) = active { emit(last); }
    }

    pub fn apply(&mut self, text: &mut Cow<'static,str>, masked: &mut bool) {
        self.apply_with(text, masked, |out,n| out.try_reserve_exact(n).map_err(|_| ()));
    }

    fn apply_with(&mut self, text: &mut Cow<'static,str>, masked: &mut bool,
        reserve: impl FnOnce(&mut String,usize) -> Result<(),()>) {
        let Cow::Owned(body) = text else { return; };
        match self.replace(body,reserve) {
            Ok(hit) if !*masked || body.len() <= LIMIT => *masked |= hit,
            // Even a replacement allocation failure needs no further allocation.
            // Discard the entire message, including any expanded label.
            _ => {
                *text = Cow::Borrowed(MASK);
                *masked = true;
            }
        }
    }

    fn replace(&mut self, text: &mut String,
               reserve: impl FnOnce(&mut String,usize) -> Result<(),()>) -> Result<bool,()> {
        if self.patterns.is_empty() { return Ok(false); }
        let (mut kept,mut count) = (text.len(),0usize);
        self.intervals(text,|r| { kept -= r.len(); count += 1; });
        if count == 0 { return Ok(false); }
        let size = count.checked_mul(MASK.len()).and_then(|n| n.checked_add(kept));
        let mut out = String::new();
        let Some(n) = size.filter(|&n| n <= LIMIT && reserve(&mut out,n).is_ok()) else {
            return Err(());
        };
        let mut last = 0;
        self.intervals(text,|r| {
            out.push_str(&text[last..r.start]);
            out.push_str(MASK);
            last = r.end;
        });
        out.push_str(&text[last..]);
        debug_assert_eq!(out.len(),n);
        *text = out;
        Ok(true)
    }
}

fn unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-._~".contains(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nonce() -> String {
        format!("{:x}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())
    }

    impl Redactor {
        fn run(&mut self, text: &mut String) -> Result<bool,()> {
            self.replace(text,|out,n|out.try_reserve_exact(n).map_err(|_|()))
        }
    }

    #[test]
    fn raw_overlap_adjacency_and_case() {
        let mut r = Redactor::default();
        let n = nonce();
        let (a,b,c)=(format!("A{n}"),format!("B{n}"),format!("C{n}"));
        let mut text=format!("{a}{b}{c}{a}{b}，{a}{b}。{}",a.to_lowercase());
        assert!(!r.run(&mut text).unwrap());
        assert!(r.remember(&format!("{a}{b}")));
        assert!(r.remember(&format!("{b}{c}")));
        assert!(r.run(&mut text).unwrap());
        assert!(text==format!("{MASK}，{MASK}。{}",a.to_lowercase()));
        assert!(!r.remember(""));
    }

    #[test]
    fn variants_and_repeated_masking() {
        let mut r=Redactor::default();
        let n=nonce();
        let s=format!("{n}/中\\\"");
        let encoded=format!("{n}%2F%E4%B8%AD%5C%22");
        let json=serde_json::to_string(&s).unwrap();
        let mut t=format!("{s}，{encoded}，{}，{}",&json[1..json.len()-1],encoded.to_lowercase());
        r.remember(&s);
        assert!(r.run(&mut t).unwrap());
        assert!(t==[MASK;4].join("，"));
        r.remember(&MASK[..1]);
        let short=&MASK[1..2];
        r.remember(short);
        t.push_str(short);
        assert!(r.run(&mut t).unwrap());
        assert!(t==format!("{}{MASK}",[MASK;4].join("，")));
        assert!(!r.run(&mut t).unwrap());
    }

    #[test]
    fn exact_limit_and_no_match() {
        let mut r=Redactor::default();
        let n=nonce();
        r.remember(&n);
        let mut text="~".repeat(LIMIT+1);
        let ptr=text.as_ptr();
        assert!(!r.replace(&mut text,|_,_| panic!()).unwrap());
        assert!(ptr==text.as_ptr());
        text.truncate(LIMIT-MASK.len());
        text.push_str(&n);
        assert!(r.run(&mut text).unwrap());
        assert!(text.len()==LIMIT && text.ends_with(MASK));
    }

    #[test]
    fn allocation_and_size_fail_closed() {
        let mut r=Redactor::default();
        let t=nonce();
        r.remember(&t);
        let mut large="~".repeat(LIMIT-MASK.len()+1);
        large.push_str(&t);
        for mut body in [Cow::<str>::Owned(large), Cow::Owned(t)] {
            let mut masked = false;
            let mut called = false;
            let expected = body.len() < LIMIT;
            r.apply_with(&mut body,&mut masked,|_,_| { called = true; Err(()) });
            assert!(called == expected && masked && matches!(body,Cow::Borrowed(MASK)));
        }
        let mut body = Cow::Owned("~".repeat(LIMIT+1));
        let mut masked = true;
        r.apply(&mut body,&mut masked);
        assert!(matches!(body,Cow::Borrowed(MASK)));
    }
}
