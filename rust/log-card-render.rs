use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

thread_local! {
    static INPUT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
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
const LEVELS: [&str; 8] = ["trace", "debug", "info", "warning", "error", "fatal", "panic", "silent"];

fn level_rank(level: &[u16]) -> usize {
    LEVELS
        .iter()
        .position(|name| level.iter().copied().eq(name.bytes().map(u16::from)))
        .unwrap_or(LEVELS.len())
}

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

#[no_mangle]
pub extern "C" fn summarize_log_types() -> usize {
    run_operation(|input, output| {
        let mut types = BTreeSet::new();
        let mut counts = BTreeMap::new();
        let mut levels = Vec::new();
        for _ in 0..input.number() {
            let level = input.text();
            let payload = input.text();
            let category = payload
                .split(|&unit| unit == u16::from(b' '))
                .next()
                .unwrap();
            if !category.is_empty() {
                types.insert(category);
            }
            if !level.is_empty() {
                let count = counts.entry(level).or_insert_with(|| {
                    levels.push((level_rank(level), level));
                    0
                });
                *count += 1;
            }
        }
        // Stable for unknown levels, matching the order in which they appeared.
        levels.sort_by_key(|&(rank, _)| rank);
        write_number(output, types.len());
        for category in types {
            write_text(output, category);
        }
        write_number(output, levels.len());
        for (_, level) in levels {
            write_text(output, level);
            write_number(output, counts[level]);
        }
    })
}

fn write_padded(output: &mut Vec<u16>, text: &[u16], width: usize) {
    output.extend_from_slice(text);
    output.extend(std::iter::repeat_n(
        u16::from(b' '),
        width.saturating_sub(text.len()),
    ));
}

#[no_mangle]
pub extern "C" fn format_logs_for_export() -> usize {
    run_operation(|input, output| {
        let tab = u16::from(b'\t');
        let continued = input.take(1)[0] != 0;
        for index in 0..input.number() {
            if continued || index != 0 {
                output.push(u16::from(b'\n'));
            }
            write_padded(output, input.text(), 5);
            output.push(tab);
            output.extend_from_slice(input.text());
            output.push(tab);
            write_padded(output, input.text(), 7);
            output.push(tab);
            output.extend_from_slice(input.text());
        }
    })
}

#[no_mangle]
pub extern "C" fn fail_log_operation() {
    core::arch::wasm32::unreachable();
}

#[no_mangle]
pub extern "C" fn release_log_cards() {
    INPUT.with_borrow_mut(|input| *input = Vec::new());
    OUTPUT.with_borrow_mut(|output| *output = Vec::new());
}
