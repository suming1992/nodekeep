use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    values: Vec<f64>,
    positions: Vec<u32>,
}

thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default());
}

#[no_mangle]
pub extern "C" fn prepare_values(rows: usize) -> *mut f64 {
    BUFFERS.with_borrow_mut(|buffers| {
        buffers.values.resize(rows, 0.0);
        buffers.values.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn sort_positions(descending: u32) -> *const u32 {
    BUFFERS.with_borrow_mut(|buffers| {
        let Buffers { values, positions } = buffers;
        positions.clear();
        positions.extend(0..values.len() as u32);
        positions.sort_unstable_by(|&left, &right| {
            let order = values[left as usize]
                .partial_cmp(&values[right as usize])
                .expect("finite sort values");
            let order = if descending == 0 { order } else { order.reverse() };
            order.then_with(|| left.cmp(&right))
        });
        positions.as_ptr()
    })
}
