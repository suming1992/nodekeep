//! Log-only, page-lifetime matchers. Never used for authentication or persisted.
#[path = "escape.rs"]
mod escape;
use memchr::{memchr, memchr3, memmem::Finder};
use std::{borrow::Cow, ops::Range};

const MASK: &str = "[redacted]";
const LIMIT: usize = 64 * 1024 * 1024;

// A necessary condition only: each ASCII byte must occur literally or
// be producible by a single escape. Keep false positives for the exact
// matcher. Never combine decoded output into new escape spellings.
struct Alphabet {
    possible: [bool; 128],
}

impl Alphabet {
    fn new(src: &[u8]) -> Self {
        let mut literal = [false; 256];
        for &b in src { literal[b as usize] = true; }
        let mut possible = [false; 128];
        possible.copy_from_slice(&literal[..128]);
        possible[b' ' as usize] |= literal[b'+' as usize];

        // %HH, xHH, uHHHH and UHHHHHHHH need both low hex digits.
        // Quoted punctuation already occurs literally. A Latin-1 byte
        // above 127 cannot produce ASCII when re-encoded as UTF-8.
        if literal[b'%' as usize] || literal[b'\\' as usize] {
            let mut digits = [false; 16];
            for (i, &ch) in b"0123456789abcdef".iter().enumerate() {
                digits[i] = literal[ch as usize] || literal[ch.to_ascii_uppercase() as usize];
            }
            for (b, flag) in possible.iter_mut().enumerate() {
                *flag |= digits[b >> 4] && digits[b & 15];
            }
        }

        // Named references need not contain either hex digit. Include
        // every output byte, including two-code-point HTML names.
        if literal[b'&' as usize] && literal[b';' as usize] {
            for i in memchr::memchr_iter(b'&', src) {
                if let Some((_, value)) = escape::token(&src[i..], &mut [0; 4]) {
                    for &b in value {
                        if b.is_ascii() { possible[b as usize] = true; }
                    }
                }
            }
        }
        Self { possible }
    }

    fn admits(&self, key: &[u8]) -> bool {
        key.iter().all(|&b| !b.is_ascii() || self.possible[b as usize])
    }
}

// Necessary ASCII adjacency across any two consecutive literal bytes or
// decoded tokens. Never use the graph to accept a match. The non-ASCII
// alternatives of a Latin-1 byte escape cannot add an ASCII pair.
struct Pairs([u64; 256]);

impl Pairs {
    fn mark(&mut self, a: u8, b: u8) {
        if a.is_ascii() && b.is_ascii() {
            self.0[2 * a as usize + (b >> 6) as usize] |= 1 << (b & 63);
        }
    }

    fn new(src: &[u8]) -> Self {
        let mut pairs = Self([0; 256]);
        for (i, &b) in src.iter().enumerate() {
            if i > 0 { pairs.mark(src[i-1], b); }
            if !matches!(b, b'%' | b'+' | b'&' | b'\\') { continue; }
            let mut buf = [0; 4];
            let Some((width, value)) = escape::token(&src[i..], &mut buf) else { continue; };
            if i > 0 { pairs.mark(src[i-1], value[0]); }
            for p in value.windows(2) { pairs.mark(p[0], p[1]); }
            let rest = &src[i+width..];
            if let Some(&next) = rest.first() {
                let last = value[value.len()-1];
                pairs.mark(last, next);
                if let Some((_, decoded)) = escape::token(rest, &mut [0; 4]) {
                    pairs.mark(last, decoded[0]);
                }
            }
        }
        pairs
    }

    fn admits(&self, key: &[u8]) -> bool {
        key.windows(2).all(|p| !p[0].is_ascii() || !p[1].is_ascii()
            || self.0[2 * p[0] as usize + (p[1] >> 6) as usize] & (1 << (p[1] & 63)) != 0)
    }
}

struct Pattern {
    finder: Finder<'static>,
    failure: Vec<usize>,
    // Source positions of the last needle.len() bytes on the main path.
    starts: Vec<usize>,
    present: [bool;256],
    marker_offset: Option<usize>,
}

// Only ambiguous spellings need extra paths. For the same source position
// and prefix length the earliest start subsumes every later match.
#[derive(Clone,Copy,Ord,PartialOrd,Eq,PartialEq)]
struct Path {
    at: usize,
    matched: usize,
    start: usize,
}

#[derive(Default)]
pub struct Redactor {
    patterns: Vec<Pattern>,
}

// Lazily allocate one bit per source byte, never a range per occurrence.
// Coalesce adjacent and overlapping runs before setting bits. This bounds
// space even for alternating single-byte hits at the frame limit.
#[derive(Default)]
struct Coverage {
    bits: Vec<u64>,
    pending: Range<usize>,
}

impl Coverage {
    fn add(&mut self, span: Range<usize>, size: usize) -> Result<(),()> {
        if self.pending.is_empty() { self.pending = span; }
        else if span.start <= self.pending.end && self.pending.start <= span.end {
            self.pending.start = self.pending.start.min(span.start);
            self.pending.end = self.pending.end.max(span.end);
        } else {
            if self.bits.is_empty() {
                let n = size.div_ceil(64);
                self.bits.try_reserve_exact(n).map_err(|_| ())?;
                self.bits.resize(n,0);
            }
            self.flush();
            self.pending = span;
        }
        Ok(())
    }

    fn flush(&mut self) {
        let Range{start,end} = self.pending;
        let (a,b) = (start/64,(end-1)/64);
        let left = u64::MAX << (start%64);
        let right = u64::MAX >> (63-(end-1)%64);
        if a==b { self.bits[a] |= left & right; }
        else {
            self.bits[a] |= left;
            self.bits[a+1..b].fill(u64::MAX);
            self.bits[b] |= right;
        }
    }

    fn intervals(&self, mut emit: impl FnMut(Range<usize>)) {
        if self.bits.is_empty() {
            if !self.pending.is_empty() { emit(self.pending.clone()); }
            return;
        }
        let mut start = None;
        for (i,&word) in self.bits.iter().enumerate() {
            let mut pos = 0;
            while pos < 64 {
                let rest = word >> pos;
                if let Some(a) = start {
                    pos += rest.trailing_ones() as usize;
                    if pos < 64 { emit(a..i*64+pos); start=None; }
                } else {
                    pos += rest.trailing_zeros() as usize;
                    if pos < 64 { start=Some(i*64+pos); }
                }
            }
        }
        if let Some(a) = start { emit(a..self.bits.len()*64); }
    }
}

impl Pattern {
    fn hit(&self, src: &[u8], span: Range<usize>, out: &mut Coverage) -> Result<(),()> {
        let needle = self.finder.needle();
        if let Some(first) = self.marker_offset
            && span.len()==needle.len()
            && (first..=MASK.len()-needle.len()).any(|i|
                span.start>=i && MASK.as_bytes()[i..].starts_with(needle)
                && src[span.start-i..].starts_with(MASK.as_bytes())) {
            return Ok(());
        }
        out.add(span,src.len())
    }

    fn scan(&mut self, src: &[u8], encoded: bool, region: Range<usize>, out: &mut Coverage) -> Result<(),()> {
        let key = self.finder.needle();
        let mut matched = 0;
        if !encoded {
            // Skip the common no-hit case with memmem. After the first hit,
            // KMP keeps overlaps linear even on a long periodic credential.
            let Some(first) = self.finder.find(src) else { return Ok(()); };
            for (i,&b) in src.iter().enumerate().skip(first) {
                while matched>0 && key[matched]!=b { matched=self.failure[matched-1]; }
                if key[matched]==b { matched+=1; }
                if matched==key.len() {
                    self.hit(src,i+1-matched..i+1,out)?;
                    matched=self.failure[matched-1];
                }
            }
            return Ok(());
        }

        let mut cursor = 0;
        let mut next = 0;
        let mut last_byte = 0;
        let uniform = self.failure[key.len()-1] == key.len()-1;
        let (mut paths,mut work) = (Vec::<Path>::new(),Vec::new());
        for i in region {
            let raw = src[i];
            let mut buf = [0;4];
            let token = escape::token(&src[i..],&mut buf);
            let mut scalar = [0;4];
            // Some emitters quote UTF-8 bytes, others Latin-1 code points.
            let mut latin = token.filter(|(_,v)| raw==b'\\' && v.len()==1 && v[0]>=128)
                .map(|(n,v)| (n,(v[0] as char).encode_utf8(&mut scalar).as_bytes()));
            let mut decode = token.filter(|(_,v)| self.present[v[0] as usize]);
            if decode.is_none() { decode = latin.take().filter(|(_,v)| self.present[v[0] as usize]); }
            // A run of literal backslashes is at least as long as its
            // unescaped version. A final slash can still start another token.
            if uniform && raw==b'\\' && src.get(i+1)==Some(&raw) { decode=None; }
            let mut advance = |work:&mut Vec<Path>,start:usize, len:usize, width:usize, bytes:&[u8]| -> Result<(),()> {
                if !key[len..].starts_with(bytes) { return Ok(()); }
                let at=i+width;
                let matched=len+bytes.len();
                if matched==key.len() { self.hit(src,start..at,out)?; }
                else {
                    work.try_reserve(1).map_err(|_| ())?;
                    work.push(Path{at,matched,start});
                }
                Ok(())
            };
            for path in paths.drain(..) {
                if path.at!=i {
                    work.try_reserve(1).map_err(|_| ())?;
                    work.push(path);
                    continue;
                }
                advance(&mut work,path.start,path.matched,1,&src[i..i+1])?;
                for (width,value) in [decode,latin].into_iter().flatten() {
                    advance(&mut work,path.start,path.matched,width,value)?;
                }
            }
            if i < next {
                // A secret may start inside another valid escape spelling.
                // The same final byte already belongs to the KMP suffixes.
                if i+1 != next || raw != last_byte {
                    advance(&mut work,i,0,1,&src[i..i+1])?;
                }
                for (width,value) in [decode,latin].into_iter().flatten() { advance(&mut work,i,0,width,value)?; }
            } else {
                // Follow decoded bytes with a single KMP cursor. Only fork if
                // the introducer itself could be literal in this credential.
                // In a uniform run, an encoded percent or ampersand
                // already covers the literal introducer at that position.
                if (!uniform && decode.is_some() && self.present[raw as usize]) || latin.is_some() {
                    let mut prefix=matched;
                    loop {
                        let start=if prefix==0 {i} else {self.starts[(cursor+key.len()-prefix)%key.len()]};
                        if decode.is_some() { advance(&mut work,start,prefix,1,&src[i..i+1])?; }
                        if let Some((width,value))=latin { advance(&mut work,start,prefix,width,value)?; }
                        if prefix==0 {break;}
                        prefix=self.failure[prefix-1];
                    }
                }
                let (width,value)=decode.unwrap_or((1,&src[i..i+1]));
                next=i+width;
                last_byte=value[value.len()-1];
                for &b in value {
                    self.starts[cursor]=i;
                    cursor=(cursor+1)%key.len();
                    while matched>0 && key[matched]!=b { matched=self.failure[matched-1]; }
                    if key[matched]==b { matched+=1; }
                    if matched==key.len() {
                        self.hit(src,self.starts[cursor]..next,out)?;
                        matched=self.failure[matched-1];
                    }
                }
            }
            if work.len()>1 {
                work.sort_unstable();
                work.dedup_by_key(|p| (p.at,p.matched));
            }
            std::mem::swap(&mut paths,&mut work);
        }
        Ok(())
    }
}

impl Redactor {
    pub fn remember(&mut self, password:&str) -> bool {
        let key=password.as_bytes();
        if key.is_empty() || self.patterns.iter().any(|p| p.finder.needle()==key) { return false; }
        let mut present=[false;256];
        for &b in key { present[b as usize]=true; }
        let mut failure=vec![0;key.len()];
        for i in 1..key.len() {
            let mut n=failure[i-1];
            while n>0 && key[n]!=key[i] { n=failure[n-1]; }
            failure[i]=n+usize::from(key[n]==key[i]);
        }
        self.patterns.push(Pattern{
            finder:Finder::new(key).into_owned(),present,failure,
            starts:vec![0;key.len()],marker_offset:MASK.find(password),
        });
        true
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
        let src = text.as_bytes();
        let mut first = memchr3(b'%', b'\\', b'&', src);
        let form = self.patterns.iter().any(|p| p.present[b' ' as usize]);
        if form && let Some(i) = memchr(b'+', src) {
            first = Some(first.map_or(i, |old| old.min(i)));
        }
        // Share the filter across passwords. Avoid the setup on small logs.
        let large = src.len() >= 4096 && first.is_some();
        let alphabet = large.then(|| Alphabet::new(src));
        let mut covered = Coverage::default();
        let mut last = None;
        let mut pairs = None;
        for pattern in &mut self.patterns {
            let key = pattern.finder.needle();
            if alphabet.as_ref().is_some_and(|a| !a.admits(key)) { continue; }
            if large && pattern.failure[key.len()-1] != key.len()-1
                && !pairs.get_or_insert_with(|| Pairs::new(src)).admits(key) {
                continue;
            }
            let mut region = 0..src.len();
            if large && let Some(begin) = first {
                let end = *last.get_or_insert_with(|| {
                    let mut i = memchr::memrchr3(b'%', b'\\', b'&', src).unwrap_or(0);
                    if form { i = i.max(memchr::memrchr(b'+', src).unwrap_or(0)); }
                    // Numeric references may have arbitrarily many leading
                    // zeroes. Only a surrogate pair can overlap a later
                    // introducer and extend farther than a short escape.
                    let width = escape::token(&src[i..], &mut [0;4]).map_or(0, |(n,_)| n);
                    i.saturating_add(width.max(12))
                });
                let window = begin.saturating_sub(key.len())..end.saturating_add(key.len()).min(src.len());
                if window.len() < src.len()/2 {
                    // A hit involving any token can only extend by at most
                    // key.len() literal bytes on either side. Keep absolute
                    // offsets, including for literal marker suppression.
                    pattern.scan(src, false, 0..src.len(), &mut covered)?;
                    region = window;
                }
            }
            pattern.scan(src, first.is_some(), region, &mut covered)?;
        }
        if !covered.bits.is_empty() { covered.flush(); }
        let (mut kept,mut count) = (text.len(),0usize);
        covered.intervals(|r| { kept -= r.len(); count += 1; });
        if count == 0 { return Ok(false); }
        let size = count.checked_mul(MASK.len()).and_then(|n| n.checked_add(kept));
        let mut out = String::new();
        let Some(n) = size.filter(|&n| n <= LIMIT && reserve(&mut out,n).is_ok()) else {
            return Err(());
        };
        let mut last = 0;
        covered.intervals(|r| {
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

    #[test]
    fn scalar_spellings_with_raw_ambiguous_prefixes() {
        let n=nonce();
        let mut r=Redactor::default();
        r.remember(&format!("{n} /\\+&é中😀"));
        let mut t=[
            format!(r"{n}+%2f%5C+&amp;&#xE9;\u4e2D\ud83D\uDE00"),
            format!(r"{n} \/\\%2b&#38;\xE9\U00004E2d\U0001f600"),
            format!(r"{n}%20/\x5C+&\xc3\xA9中&#128512;"),
            format!(r"{n}+%2F\\+&amp;&eacute;%e4%B8%aD😀"),
        ].join("。");
        assert!(r.run(&mut t).unwrap() && t==[MASK;4].join("。"));
        let mut r=Redactor::default();
        r.remember(&format!("+ {n}"));
        r.remember(&format!("%41{n}"));
        r.remember(&format!("41{n}"));
        r.remember(&format!("\\u{n}"));
        let mut t=format!("++{n}。%41{n}。\\u{n}");
        assert!(r.run(&mut t).unwrap() && t==[MASK;3].join("。"));
    }

    #[test]
    fn preserve_nonmatching_bytes_and_literal_token_interiors() {
        let mut r=Redactor::default();
        let n=nonce();
        let mut text=format!(r"前%2F%zz\ud800&#x110000;{n}%2520後");
        let original=text.clone();
        r.remember(&format!("{n} "));
        assert!(!r.run(&mut text).unwrap() && text==original);
        r.remember(&format!("2F{n} "));
        let mut text=format!("%2F{n}%20🙂");
        assert!(r.run(&mut text).unwrap() && text==format!("%{MASK}🙂"));
    }

    #[test]
    fn merged_ranges_cross_words_and_patterns() {
        for n in 0..129 {
            let mut c=Coverage::default();
            for span in [n+63..n+133,n..n+17,n+18..n+63,n+192..n+193] {
                c.add(span,322).unwrap();
            }
            c.flush();
            let mut ranges=Vec::new();
            c.intervals(|r| ranges.push(r));
            assert_eq!(ranges,[n..n+17,n+18..n+133,n+192..n+193]);
        }
    }

    #[test]
    fn large_shared_filter_preserves_literal_and_encoded_hits() {
        let n = nonce();
        let prefix = "中".repeat(2000);
        let mut r = Redactor::default();
        for suffix in ["Z", " ", "é", "&", "😀", "Q"] {
            r.remember(&format!("{n}{suffix}"));
        }
        for encoded in ["%5a", "+", r"\xE9", "&amp;", r"\uD83D\uDE00", "&#81;", r"\U00000051"] {
            let mut text = format!("{prefix}{n}Z。{n}{encoded}。{n}Q{prefix}");
            assert!(r.run(&mut text).unwrap());
            assert!(text == format!("{prefix}{MASK}。{MASK}。{MASK}{prefix}"));
        }
    }

    #[test]
    fn sparse_window_keeps_long_numeric_tokens_and_crossing_matches() {
        let mut r = Redactor::default();
        let n = nonce();
        r.remember(&format!("{n}Z{n}"));
        let pad = "~".repeat(20000);
        let mut text = format!("{pad}{n}&#{}90;{n}Z{n}{pad}", "0".repeat(6000));
        assert!(r.run(&mut text).unwrap());
        assert!(text == format!("{pad}{MASK}{pad}"));
    }

    #[test]
    fn dense_input_keeps_ambiguous_matches_and_unrelated_bytes() {
        let n = nonce();
        let mut r = Redactor::default();
        r.remember(&format!("{n}+ "));
        r.remember(&format!("{n}%41"));
        let pad = r"%25\u0041&amp;".repeat(512);
        let mut text = format!("{pad}{n}++{n}%41{pad}");
        assert!(r.run(&mut text).unwrap());
        assert!(text == format!("{pad}{MASK}{pad}"));
    }

    #[test]
    fn pair_filter_includes_literal_and_adjacent_escape_paths() {
        for (source, key) in [
            ("a%42c", "aBc"), ("%41&#66;\\u0043", "ABC"),
            ("&fjlig;+%2b", "fj +"), ("x%41", "x%4"), ("x%41%42", "1B"),
            ("&#x41;&amp;Z", "A&Z"), ("\\xE9%41", "éA"),
        ] {
            let pairs = Pairs::new(source.as_bytes());
            assert!(pairs.admits(key.as_bytes()));
        }
        assert!(!Pairs::new(b"abcdef").admits(b"ace"));
    }
}
