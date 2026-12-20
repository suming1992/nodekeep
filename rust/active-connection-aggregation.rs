use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    groups: Vec<u32>,
    bytes: Vec<[f64; 2]>,
    totals: Vec<[f64; 3]>,
}

thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default());
}

#[no_mangle]
pub extern "C" fn prepare_history_inputs(rows: usize) -> *mut u32 {
    BUFFERS.with_borrow_mut(|buffers| {
        buffers.groups.resize(rows, 0);
        buffers.bytes.resize(rows, [0.0; 2]);
        buffers.groups.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn history_byte_pairs() -> *mut f64 {
    BUFFERS.with_borrow_mut(|buffers| buffers.bytes.as_mut_ptr().cast())
}

#[no_mangle]
pub extern "C" fn aggregate_history(group_count: usize) -> *const f64 {
    BUFFERS.with_borrow_mut(|buffers| {
        let Buffers { groups, bytes, totals } = buffers;
        totals.resize(group_count, [0.0; 3]);
        totals.fill([0.0; 3]);

        for (&group, &[download, upload]) in groups.iter().zip(bytes.iter()) {
            let total = &mut totals[group as usize];
            // The first row assigns the values in TS. Adding to zero would lose -0.
            if total[2] == 0.0 {
                *total = [download, upload, 1.0];
            } else {
                total[0] += download;
                total[1] += upload;
                total[2] += 1.0;
            }
        }

        totals.as_ptr().cast()
    })
}
