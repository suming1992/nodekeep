use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const REFRESH_MS: u32 = 500;
pub const DEFAULT_MAX_ROWS: f64 = 1000.0;
pub const LEVELS: [&str; 8] = ["trace", "debug", "info", "warning", "error", "fatal", "panic", "silent"];
const MAX_SEQUENCE: u64 = (1 << 53) - 1;

pub fn level_rank(level: &[u16]) -> usize {
    LEVELS
        .iter()
        .position(|name| level.iter().copied().eq(name.bytes().map(u16::from)))
        .unwrap_or(LEVELS.len())
}

fn threshold(level: &[u16]) -> Option<i32> {
    let lower: Vec<_> = level
        .iter()
        .map(|&unit| if unit <= 127 { u16::from((unit as u8).to_ascii_lowercase()) } else { unit })
        .collect();
    match level_rank(&lower) {
        7 => None,
        rank @ 0..=6 => Some(6 - rank as i32),
        _ if lower == [119, 97, 114, 110] => Some(3), // warn
        _ => Some(4),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub level: Vec<u16>,
    pub payload: Vec<u16>,
    pub time: Vec<u16>,
    pub wire_level: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub seq: u64,
    pub record: Record,
}

#[derive(Default)]
pub struct LogCore {
    pub(crate) generation: u64,
    pub(crate) active: bool,
    pub(crate) level: Vec<u16>,
    pub(crate) paused: bool,
    pub(crate) max_seq: u64,
    pub(crate) pending: VecDeque<Row>,
    pub(crate) history: VecDeque<Row>,
}

pub enum Command {
    Start { level: Vec<u16>, paused: bool },
    Batch { rows: Vec<Record>, reset: bool },
    Flush { max_rows: Option<f64> },
    Pause { paused: bool, max_rows: Option<f64> },
    Clear,
    Stop,
}

#[derive(Debug, Default)]
pub struct Change {
    pub dropped: bool,
    pub published: Option<usize>,
    pub schedule: bool,
    pub cancel: bool,
    pub admitted: Vec<usize>,
}

impl LogCore {
    pub fn rows(&self) -> &VecDeque<Row> {
        &self.history
    }

    pub fn max_sequence(&self) -> u64 {
        self.max_seq
    }

    pub fn apply(&mut self, generation: u64, command: Command) -> Change {
        let mut change = Change::default();
        if let Command::Start { level, paused } = command {
            if generation > self.generation {
                *self = Self { generation, active: true, level, paused, ..Self::default() };
                change.dropped = true;
                change.cancel = true;
            }
            return change;
        }
        if !self.active || generation != self.generation {
            return change;
        }

        match command {
            Command::Batch { rows, reset } => {
                if reset {
                    self.drop_rows(&mut change);
                }
                change.schedule = reset;
                if let Some(threshold) = threshold(&self.level) {
                    for (index, record) in rows.into_iter().enumerate() {
                        let wire_level = record.wire_level.unwrap_or_else(|| {
                            match level_rank(&record.level) {
                                rank @ 0..=6 => 6 - rank as i32,
                                7 => i32::MAX,
                                _ => 4,
                            }
                        });
                        if wire_level > threshold {
                            continue;
                        }
                        change.schedule = true;
                        self.max_seq = (self.max_seq + 1).min(MAX_SEQUENCE);
                        if !self.paused {
                            self.pending.push_back(Row { seq: self.max_seq, record });
                            change.admitted.push(index);
                        }
                    }
                }
            }
            Command::Flush { max_rows } => self.flush(max_rows, &mut change),
            Command::Pause { paused, max_rows } => {
                if self.paused != paused {
                    self.paused = paused;
                    if !paused {
                        change.cancel = true;
                        self.flush(max_rows, &mut change);
                    }
                }
            }
            Command::Clear => self.drop_rows(&mut change),
            Command::Stop => {
                self.drop_rows(&mut change);
                self.active = false;
            }
            Command::Start { .. } => unreachable!(),
        }
        change
    }

    fn drop_rows(&mut self, change: &mut Change) {
        self.history.clear();
        self.pending.clear();
        change.dropped = true;
        change.cancel = true;
    }

    fn flush(&mut self, max_rows: Option<f64>, change: &mut Change) {
        if self.paused {
            return;
        }
        // Match Array.prototype.slice(0, limit), even for persisted negative/fractional limits.
        let end = max_rows.unwrap_or(DEFAULT_MAX_ROWS) as isize;
        let total = self.history.len() + self.pending.len();
        let retained = if end < 0 {
            total.saturating_sub(end.unsigned_abs())
        } else {
            total.min(end as usize)
        };
        self.history.truncate(retained.saturating_sub(self.pending.len()));
        for row in self.pending.drain(self.pending.len().saturating_sub(retained)..) {
            self.history.push_front(row);
        }
        self.pending.clear();
        change.published = Some(retained);
    }
}

pub type TypeSummary<'a> = (BTreeSet<&'a [u16]>, Vec<(&'a [u16], usize)>);

pub fn summarize<'a>(records: impl IntoIterator<Item = (&'a [u16], &'a [u16])>) -> TypeSummary<'a> {
    let mut types = BTreeSet::new();
    let mut counts = BTreeMap::new();
    let mut order = Vec::new();
    for (level, payload) in records {
        let category = payload.split(|&unit| unit == u16::from(b' ')).next().unwrap();
        if !category.is_empty() {
            types.insert(category);
        }
        if !level.is_empty() {
            *counts.entry(level).or_insert_with(|| {
                order.push(level);
                0
            }) += 1;
        }
    }
    order.sort_by_key(|level| level_rank(level));
    (types, order.into_iter().map(|level| (level, counts[level])).collect())
}

pub fn append_tsv(output: &mut Vec<u16>, continued: bool, seq: &[u16], time: &[u16], level: &[u16], payload: &[u16]) {
    if continued {
        output.push(u16::from(b'\n'));
    }
    for (index, (text, width)) in [(seq, 5usize), (time, 0), (level, 7), (payload, 0)].into_iter().enumerate() {
        if index != 0 {
            output.push(u16::from(b'\t'));
        }
        output.extend_from_slice(text);
        output.extend(std::iter::repeat_n(u16::from(b' '), width.saturating_sub(text.len())));
    }
}
