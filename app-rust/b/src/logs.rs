use std::collections::VecDeque;

use crate::wire::Log;

pub const LIMIT: usize = 1000;

pub struct Row {
    pub seq: u64,
    pub level: &'static str,
    pub time: String,
    pub body: String,
}

#[derive(Default)]
pub struct Logs {
    pub received: u64,
    pub sequence: u64,
    pub pending: VecDeque<Row>,
    pub retained: VecDeque<Row>,
}

impl Logs {
    pub fn accept(
        &mut self,
        batch: Log,
        threshold: i32,
        time: &str,
        label: impl Fn(String) -> String,
    ) -> bool {
        self.received += batch.messages.len() as u64;
        let mut changed = false;
        for message in batch.messages {
            if message.level > threshold {
                continue;
            }
            changed = true;
            self.sequence += 1;
            let level = match message.level {
                0 => "panic",
                1 => "fatal",
                2 => "error",
                3 => "warning",
                5 => "debug",
                6 => "trace",
                _ => "info",
            };
            self.pending.push_front(Row {
                seq: self.sequence,
                level,
                time: time.into(),
                body: label(message.message),
            });
            self.pending.truncate(LIMIT);
        }
        changed
    }

    pub fn publish(&mut self, evict: impl FnMut(u64)) {
        let keep = LIMIT.saturating_sub(self.pending.len());
        if self.retained.len() > keep {
            self.retained.drain(keep..).map(|row| row.seq).for_each(evict);
        }
        while let Some(row) = self.pending.pop_back() {
            self.retained.push_front(row);
        }
    }
}
