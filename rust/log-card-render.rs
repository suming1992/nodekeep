use std::cell::RefCell;

thread_local! {
    static INPUT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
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
    let color = match String::from_utf16_lossy(level).as_str() {
        "trace" => "text-success",
        "debug" => "text-accent",
        "info" => "text-info",
        "warning" => "text-warning",
        "error" | "fatal" | "panic" => "text-error",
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

#[no_mangle]
pub extern "C" fn release_log_cards() {
    INPUT.with_borrow_mut(|input| *input = Vec::new());
}
