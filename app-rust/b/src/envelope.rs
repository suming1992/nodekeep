pub const LIMIT: usize = 64 * 1024 * 1024;
const HEADER: usize = 5;

#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    Oversize,
    Allocation,
    Invalid,
}

#[derive(Default)]
pub struct Reader {
    bytes: Vec<u8>,
}

impl Reader {
    pub fn partial(&self) -> bool { !self.bytes.is_empty() }

    // Copy only bytes that actually arrived. In particular, receiving a header
    // alone must never allocate its declared payload.
    pub fn feed(
        &mut self,
        len: usize,
        mut copy: impl FnMut(usize, &mut [u8]),
        mut deliver: impl FnMut(bool, &[u8]) -> Result<bool, Failure>,
    ) -> Result<(), Failure> {
        let mut offset = 0;
        while offset < len {
            let old = self.bytes.len();
            let target = if old < HEADER { HEADER } else { self.size()? };
            let end = old + (target - old).min(len - offset);
            if end > self.bytes.capacity() {
                let capacity = end.next_power_of_two().min(LIMIT + HEADER);
                self.bytes.try_reserve_exact(capacity - old).map_err(|_| Failure::Allocation)?;
            }
            self.bytes.resize(end, 0);
            copy(offset, &mut self.bytes[old..]);
            offset += end - old;
            if end >= HEADER && end == self.size()? {
                let more = deliver(self.bytes[0] == 0x80, &self.bytes[HEADER..])?;
                self.bytes.clear();
                if self.bytes.capacity() > 1024 * 1024 { self.bytes = Vec::new(); }
                if !more { break; }
            }
        }
        Ok(())
    }

    fn size(&self) -> Result<usize, Failure> {
        let length = u32::from_be_bytes(self.bytes[1..5].try_into().unwrap()) as usize;
        if length > LIMIT { return Err(Failure::Oversize); }
        if !matches!(self.bytes[0], 0 | 0x80) { return Err(Failure::Invalid); }
        Ok(HEADER + length)
    }
}

// The browser may run an overdue interval before queued socket messages.
// Only the first tick crossing the deadline can yield, and only if at
// least two normal 250 ms intervals elapsed. Never move the deadline.
#[derive(Default)]
pub struct Startup {
    opened_at: f64,
    previous: f64,
}

impl Startup {
    pub fn new(now: f64) -> Self { Self { opened_at: now, previous: now } }

    pub fn expired(&mut self, now: f64) -> bool {
        let last = std::mem::replace(&mut self.previous, now);
        now - self.opened_at > 10_000.0
            && (last - self.opened_at > 10_000.0 || now - last <= 500.0)
    }
}

#[cfg(test)]
mod startup_tests {
    use super::Startup;

    #[test]
    fn regular_missing_data_keeps_original_deadline() {
        let mut attempt = Startup::new(123.);
        for i in 1..=40 { assert!(!attempt.expired(123. + 250. * i as f64)); }
        assert!(attempt.expired(10124.));
    }

    #[test]
    fn delayed_tick_yields_only_once_per_attempt() {
        let mut attempt = Startup::new(0.);
        assert!(!attempt.expired(31000.));
        assert!(attempt.expired(31001.));
        let mut next = Startup::new(32000.);
        assert!(!next.expired(41500.));
        assert!(!next.expired(42101.));
        assert!(next.expired(65000.));
    }
}

#[derive(Default)]
pub struct Retry {
    pub streak: u8,
    due: Option<f64>,
    manual: bool,
    ordinary: u8,
    oversized: bool,
    attempts: std::collections::VecDeque<f64>,
}

impl Retry {
    pub fn restart(&mut self) {
        *self = Self { manual: true, ..Self::default() };
    }

    pub fn pending(&self) -> bool { self.manual || self.due.is_some() || self.streak >= 5 }
    pub fn received(&mut self) {
        self.ordinary = 0;
        self.streak = 0;
    }

    pub fn failed(&mut self, now: f64, oversized: bool) {
        self.oversized = oversized;
        if oversized {
            self.streak += 1;
            self.due = (self.streak < 5).then(|| now + 1000. * (1 << (self.streak - 1)) as f64);
        } else {
            self.due = Some(now + [1000., 2000., 4000., 8000., 15000.][self.ordinary as usize]);
            self.ordinary = (self.ordinary + 1).min(4);
        }
    }

    pub fn take(&mut self, now: f64) -> bool {
        if std::mem::take(&mut self.manual) { return true; }
        if !self.due.is_some_and(|deadline| now >= deadline) { return false; }
        if !self.oversized { self.due = None; return true; }
        while self.attempts.front().is_some_and(|at| now - at >= 120_000.) {
            self.attempts.pop_front();
        }
        if self.attempts.len() >= 4 || self.attempts.back().is_some_and(|at| now - at < 1000.) {
            return false;
        }
        self.attempts.push_back(now);
        self.due = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragmented_boundaries() {
        for len in [LIMIT - 1, LIMIT, LIMIT + 1, u32::MAX as usize] {
            let mut r = Reader::default();
            let mut head = [0; 5];
            head[1..].copy_from_slice(&(len as u32).to_be_bytes());
            let mut count = 0;
            for (i, byte) in head.into_iter().enumerate() {
                let result = r.feed(1, |_, dst| dst[0] = byte, |_, _| unreachable!());
                assert_eq!(result, if i == 4 && len > LIMIT { Err(Failure::Oversize) } else { Ok(()) });
                assert!(r.bytes.capacity() <= 8);
            }
            if len > LIMIT { continue; }
            let mut left = len;
            while left > 0 {
                let n = left.min(8191);
                r.feed(n, |_, dst| dst.fill(3), |metadata, data| {
                    assert!(!metadata);
                    assert_eq!(data.len(), len);
                    assert_eq!(data.last(), Some(&3));
                    count += 1;
                    Ok(true)
                }).unwrap();
                assert!(r.bytes.capacity() <= LIMIT + HEADER);
                left -= n;
            }
            assert_eq!(count, 1);
            assert!(!r.partial());
        }
    }

    #[test]
    fn invalid_and_partial() {
        let mut r = Reader::default();
        assert_eq!(r.feed(5, |_, b| b[0] = 1, |_, _| unreachable!()), Err(Failure::Invalid));
        let mut r = Reader::default();
        r.feed(7, |_, b| if b.len() == 5 { b[4] = 3 }, |_, _| unreachable!()).unwrap();
        assert!(r.partial());
        assert!(r.bytes.try_reserve_exact(usize::MAX).is_err());
    }

    #[test]
    fn rolling_window_survives_recovery() {
        let mut retry = Retry::default();
        let mut now = 0.;
        for delay in [1000., 2000., 4000., 8000.] {
            retry.failed(now, true);
            now += delay;
            assert!(!retry.take(now - 1.));
            assert!(retry.take(now));
        }
        retry.failed(now, true);
        assert!(!retry.take(500_000.));
        retry.received();
        retry.failed(now, true);
        assert!(!retry.take(120_999.));
        assert!(retry.take(121_000.));
        retry.restart();
        assert!(retry.take(121_000.));
        assert!(retry.attempts.is_empty());
        assert!(!retry.pending());
    }

    #[test]
    fn ordinary_disconnects_ignore_the_full_oversize_window() {
        let mut retry = Retry::default();
        let mut now = 0.;
        for _ in 0..4 {
            retry.failed(now, true);
            now += 1000.;
            assert!(retry.take(now));
            if retry.streak == 1 && now < 4000. { retry.received(); }
        }
        for delay in [1000., 2000., 4000., 8000., 15000., 15000.] {
            retry.failed(now, false);
            now += delay;
            assert!(!retry.take(now - 1.));
            assert!(retry.take(now));
            assert_eq!(retry.streak, 1);
            assert_eq!(retry.attempts.len(), 4);
        }
        retry.failed(now, true);
        assert_eq!(retry.streak, 2);
        assert!(!retry.take(now + 2000.));
        assert!(retry.take(121_000.));
    }

    #[test]
    fn alternating_good_data_does_not_reset_window() {
        let mut retry = Retry::default();
        for i in 0..4 {
            retry.failed(i as f64 * 1000., true);
            assert!(retry.take((i+1) as f64 * 1000.));
            retry.received();
        }
        retry.failed(4000., true);
        assert_eq!(retry.streak, 1);
        assert!(!retry.take(120_999.));
        assert!(retry.take(121_000.));
    }
}

// Only the pending probe may start streams, and only once.
pub fn take_probe<T: PartialEq>(pending: &mut Option<T>, completed: &T) -> bool {
    if pending.as_ref() != Some(completed) { return false; }
    *pending = None;
    true
}

#[test]
fn late_probe_cannot_consume_replacement_or_subscribe_twice() {
    let mut pending = Some(3);
    assert!(!take_probe(&mut pending, &1));
    assert!(!take_probe(&mut pending, &2));
    assert!(take_probe(&mut pending, &3));
    assert!(!take_probe(&mut pending, &3));
}
