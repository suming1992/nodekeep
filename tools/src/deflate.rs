//! Validate RFC 1951 trees independently before miniz performs bounded
//! inflation. In particular, an incomplete singleton must use one bit.
//! Visit every block, including non-byte-aligned headers after the first.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}
impl Bits<'_> {
    fn read(&mut self, n: usize) -> Option<usize> {
        let mut value = 0;
        for shift in 0..n {
            value |= usize::from(self.data.get(self.pos / 8)? >> (self.pos % 8) & 1) << shift;
            self.pos += 1;
        }
        Some(value)
    }
}

// Canonical codes at each width form one contiguous range, ordered by symbol.
struct Tree {
    counts: [usize; 16],
    symbols: Vec<usize>,
}
impl Tree {
    fn new(lengths: &[usize], allow_single: bool) -> Option<Self> {
        let mut counts = [0; 16];
        for &len in lengths {
            *counts.get_mut(len)? += 1;
        }
        let mut free = 1usize;
        for &n in &counts[1..] {
            free = (free * 2).checked_sub(n)?;
        }
        if free != 0 && !(allow_single && counts[1] == 1 && counts[0] + 1 == lengths.len()) {
            return None;
        }
        let mut symbols: Vec<_> = (0..lengths.len()).filter(|&i| lengths[i] != 0).collect();
        symbols.sort_by_key(|&i| lengths[i]);
        Some(Self { counts, symbols })
    }

    fn next(&self, bits: &mut Bits<'_>) -> Option<usize> {
        let (mut code, mut base) = (0, 0);
        for &count in &self.counts[1..] {
            code = code * 2 + bits.read(1)?;
            if code < count {
                return self.symbols.get(base + code).copied();
            }
            base += count;
            code -= count;
        }
        None
    }
}

fn dynamic(bits: &mut Bits<'_>) -> Option<(Tree, Option<Tree>)> {
    let literals = bits.read(5)? + 257;
    let distances = bits.read(5)? + 1;
    if literals > 286 || distances > 30 {
        return None;
    }
    let mut codes = [0; 19];
    let order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    for &index in &order[..bits.read(4)? + 4] {
        codes[index] = bits.read(3)?;
    }
    let tree = Tree::new(&codes, false)?;
    let mut lengths = Vec::new();
    while lengths.len() < literals + distances {
        let (value, count) = match tree.next(bits)? {
            16 => (*lengths.last()?, bits.read(2)? + 3),
            17 => (0, bits.read(3)? + 3),
            18 => (0, bits.read(7)? + 11),
            n => (n, 1),
        };
        lengths.resize(lengths.len() + count, value);
    }
    if lengths.len() != literals + distances || lengths[256] == 0 {
        return None;
    }
    let (lit, dist) = lengths.split_at(literals);
    let distance = if dist.iter().all(|&n| n == 0) {
        None
    } else {
        Some(Tree::new(dist, true)?)
    };
    Some((Tree::new(lit, true)?, distance))
}

pub(super) fn check(data: &[u8]) -> Option<()> {
    let mut bits = Bits { data, pos: 0 };
    let mut fixed = [8; 288];
    fixed[144..256].fill(9);
    fixed[256..280].fill(7);
    let standard = (Tree::new(&fixed, false)?, Some(Tree::new(&[5; 32], false)?));
    loop {
        let last = bits.read(1)? == 1;
        let custom;
        let trees = match bits.read(2)? {
            0 => {
                bits.pos = bits.pos.next_multiple_of(8);
                let len = bits.read(16)?;
                if len ^ bits.read(16)? != 65535 { return None; }
                bits.pos += len * 8;
                None
            }
            1 => Some(&standard),
            2 => {
                custom = dynamic(&mut bits)?;
                Some(&custom)
            }
            _ => return None,
        };
        if let Some((lit, dist)) = trees {
            loop {
                match lit.next(&mut bits)? {
                    0..=255 => (),
                    256 => break,
                    n @ 257..=285 => {
                        if n != 285 { bits.read(((n - 257) / 4).saturating_sub(1))?; }
                        let d = dist.as_ref()?.next(&mut bits)?;
                        if d >= 30 { return None; }
                        bits.read((d / 2).saturating_sub(1))?;
                    }
                    _ => return None,
                }
            }
        }
        if last { return (bits.pos.div_ceil(8) <= data.len()).then_some(()); }
    }
}
