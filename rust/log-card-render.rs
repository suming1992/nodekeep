use std::cell::{Cell, RefCell};
#[path = "log-core.rs"]
mod log_core;

pub use log_core::{LogCore, REFRESH_MS};
use log_core::{append_tsv, level_rank, summarize, Command, Record, Row};

thread_local! {
    static INPUT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    static CORE: RefCell<LogCore> = RefCell::new(LogCore::default());
    // Preserve the counter across restores and starts on this instance.
    static PUBLICATION: Cell<(u64, bool)> = const { Cell::new((0, false)) };
    static OUTPUT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

#[link(wasm_import_module = "env")]

extern "C" {
    fn open_node(tag: u32, class: *const u8, len: usize, min_width: usize);
    fn close_node();
    fn literal_text(text: *const u8, len: usize);
    fn log_text(text: *const u16, len: usize);
}

const DIV: u32 = 0;
const SPAN: u32 = 1;
const MARK: u32 = 2;
const MUTED: &str = "text-base-content/40 text-xs tabular-nums";
fn node(tag: u32, class: &str, min_width: usize, children: impl FnOnce()) {
    unsafe { open_node(tag, class.as_ptr(), class.len(), min_width) };
    children();
    unsafe { close_node() };
}

struct Input<'a>(&'a [u16]);

impl<'a> Input<'a> {
    fn take(&mut self, count: usize) -> &'a [u16] {
        let (value, rest) = self.0.split_at(count);
        self.0 = rest;
        value
    }

    fn number(&mut self) -> usize {
        let words = self.take(2);
        usize::from(words[0]) | (usize::from(words[1]) << 16)
    }

    fn text(&mut self) -> &'a [u16] {
        let len = self.number();
        self.take(len)
    }

    fn field(&mut self) {
        for _ in 0..self.number() {
            let matched = self.take(1)[0] != 0;
            let text = self.text();
            let write = || unsafe { log_text(text.as_ptr(), text.len()) };
            if matched {
                node(MARK, "rounded-xs bg-yellow-300 text-black", 0, write);
            } else {
                write();
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn prepare_log_card(words: usize) -> *mut u16 {
    INPUT.with_borrow_mut(|input| {
        input.resize(words, 0);
        input.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn render_log_card(seq: f64) {
    assert!(seq >= 0.0 && seq <= 9_007_199_254_740_991.0 && seq.fract() == 0.0);
    let seq = format!("{:02}", seq as u64);
    // The synchronous host callbacks only read memory and build a detached VNode tree.
    let (ptr, len) = INPUT.with_borrow(|input| (input.as_ptr(), input.len()));
    let mut input = Input(unsafe { std::slice::from_raw_parts(ptr, len) });
    let level = input.text();
    let color = match level_rank(level) {
        0 => "text-success",
        1 => "text-accent",
        2 => "text-info",
        3 => "text-warning",
        4..=6 => "text-error",
        _ => "",
    };
    let level_class = if color.is_empty() {
        "text-[11px] tracking-wide uppercase".to_owned()
    } else {
        format!("text-[11px] tracking-wide uppercase {color}")
    };

    node(
        DIV,
        "hover:bg-base-200/40 flex flex-col gap-1 px-3 py-2.5 text-sm transition-colors",
        0,
        || {
            node(DIV, "flex items-center gap-2", 0, || {
                node(SPAN, MUTED, (seq.len() + 1) * 62, || unsafe {
                    literal_text(seq.as_ptr(), seq.len())
                });
                node(SPAN, &level_class, 0, || input.field());
                node(DIV, "flex-1", 0, || {});
                node(SPAN, MUTED, 0, || input.field());
            });
            node(DIV, "w-full leading-snug break-words", 0, || input.field());
        },
    );
    assert!(input.0.is_empty());
}

fn run_operation(operation: impl FnOnce(&mut Input<'_>, &mut Vec<u16>)) -> usize {
    INPUT.with_borrow(|input| {
        OUTPUT.with_borrow_mut(|output| {
            let mut input = Input(input);
            output.clear();
            operation(&mut input, output);
            assert!(input.0.is_empty());
            output.len()
        })
    })
}

fn write_number(output: &mut Vec<u16>, value: usize) {
    output.extend([value as u16, (value >> 16) as u16]);
}

fn write_text(output: &mut Vec<u16>, text: &[u16]) {
    write_number(output, text.len());
    output.extend_from_slice(text);
}

#[no_mangle]
pub extern "C" fn log_operation_output() -> *const u16 {
    OUTPUT.with_borrow(|output| output.as_ptr())
}

#[no_mangle]
pub extern "C" fn filter_log_indices() -> usize {
    run_operation(|input, output| {
        let selected = input.text();
        for index in 0..input.number() {
            let level = input.text();
            let payload = input.text();
            if selected.is_empty()
                || selected == level
                || payload.windows(selected.len()).any(|part| part == selected)
            {
                write_number(output, index);
            }
        }
    })
}

#[inline(never)]
fn write_summary<'a>(
    output: &mut Vec<u16>,
    records: &mut dyn Iterator<Item = (&'a [u16], &'a [u16])>,
) {
    let (types, counts) = summarize(records);
    write_number(output, types.len());
    for category in types {
        write_text(output, category);
    }
    write_number(output, counts.len());
    for (level, count) in counts {
        write_text(output, level);
        write_number(output, count);
    }
}

#[no_mangle]
pub extern "C" fn summarize_log_types() -> usize {
    run_operation(|input, output| {
        write_summary(output, &mut (0..input.number()).map(|_| (input.text(), input.text())));
    })
}

#[no_mangle]
pub extern "C" fn summarize_log_history(generation: f64, revision: u64) -> usize {
    CORE.with_borrow(|core| {
        if !core.active
            || generation != core.generation as f64
            || PUBLICATION.get() != (revision, true)
        {
            return 0;
        }
        OUTPUT.with_borrow_mut(|output| {
            output.clear();
            write_summary(output, &mut core.rows().iter().map(|row| {
                (row.record.level.as_slice(), row.record.payload.as_slice())
            }));
            output.len()
        })
    })
}

#[no_mangle]
pub extern "C" fn format_logs_for_export() -> usize {
    run_operation(|input, output| {
        let continued = input.take(1)[0] != 0;
        for index in 0..input.number() {
            append_tsv(output, continued || index != 0, input.text(), input.text(), input.text(), input.text());
        }
    })
}

#[no_mangle]
pub extern "C" fn fail_log_operation() {
    core::arch::wasm32::unreachable();
}

#[no_mangle]
pub extern "C" fn release_log_cards() {
    CORE.with_borrow_mut(|core| *core = LogCore::default());
    PUBLICATION.update(|(revision, _)| (revision, false));
    INPUT.with_borrow_mut(|input| *input = Vec::new());
    OUTPUT.with_borrow_mut(|output| *output = Vec::new());
}

impl Input<'_> {
    fn flag(&mut self) -> bool {
        self.take(1)[0] != 0
    }

    fn sequence(&mut self) -> u64 {
        self.number() as u64 | ((self.number() as u64) << 32)
    }

    fn record(&mut self, has_wire_level: bool) -> Record {
        let level = self.text().to_vec();
        let time = self.text().to_vec();
        let payload = self.text().to_vec();
        let wire_level = (has_wire_level && self.flag()).then(|| self.number() as i32);
        Record { level, payload, time, wire_level }
    }

    fn rows(&mut self) -> std::collections::VecDeque<Row> {
        (0..self.number())
            .map(|_| Row { seq: self.sequence(), record: self.record(false) })
            .collect()
    }
}

#[no_mangle]
pub extern "C" fn restore_log_core(generation: f64) {
    run_operation(|input, _| {
        let core = LogCore {
            generation: generation as u64,
            active: input.flag(),
            paused: input.flag(),
            level: input.text().to_vec(),
            max_seq: input.sequence(),
            pending: input.rows(),
            history: input.rows(),
        };
        CORE.with_borrow_mut(|state| *state = core);
        PUBLICATION.update(|(revision, _)| (revision, false));
    });
}

#[no_mangle]
pub extern "C" fn apply_log_core(kind: u32, generation: f64, limit: f64, has_limit: u32) -> usize {
    let max_rows = (has_limit != 0).then_some(limit);
    run_operation(|input, output| {
        let command = match kind {
            0 => Command::Start { paused: input.flag(), level: input.text().to_vec() },
            1 => Command::Batch {
                reset: input.flag(),
                rows: (0..input.number()).map(|_| input.record(true)).collect(),
            },
            2 => Command::Flush { max_rows },
            3 => Command::Pause { paused: input.flag(), max_rows },
            4 => Command::Clear,
            5 => Command::Stop,
            _ => unreachable!(),
        };
        CORE.with_borrow_mut(|core| {
            let change = core.apply(generation as u64, command);
            output.extend([
                u16::from(change.dropped),
                u16::from(change.schedule),
                u16::from(change.cancel),
                u16::from(change.published.is_some()),
            ]);
            let seq = core.max_sequence();
            write_number(output, seq as usize);
            write_number(output, (seq >> 32) as usize);
            write_number(output, change.published.unwrap_or(0));
            let revision = if change.dropped || change.published.is_some() {
                let revision = PUBLICATION.get().0.checked_add(1).expect("log publication exhausted");
                PUBLICATION.set((revision, core.active));
                revision
            } else {
                0
            };
            write_number(output, revision as usize);
            write_number(output, (revision >> 32) as usize);
            let count = change.admitted.len();
            // The batch carries the committed sequence for every pending row.
            for (index, row) in change.admitted.into_iter().zip(
                core.pending.iter().skip(core.pending.len() - count)
            ) {
                write_number(output, index);
                write_number(output, row.seq as usize);
                write_number(output, (row.seq >> 32) as usize);
            }
        });
    })
}
