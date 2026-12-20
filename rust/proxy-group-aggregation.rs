use std::cell::RefCell;

#[derive(Default)]
struct Buffers {
    ids: Vec<u32>,
    // Each pair stores download then upload, matching the JS Float64Array.
    speeds: Vec<[f64; 2]>,
    totals: Vec<[f64; 2]>,
    seen: Vec<usize>,
}

thread_local! {
    static BUFFERS: RefCell<Buffers> = RefCell::new(Buffers::default());
}

#[no_mangle]
pub extern "C" fn prepare_inputs(samples: usize, words: usize) -> *mut u32 {
    BUFFERS.with_borrow_mut(|buffers| {
        buffers.speeds.resize(samples, [0.0; 2]);
        buffers.ids.resize(words, 0);
        buffers.ids.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn speed_pair_pointer() -> *mut f64 {
    BUFFERS.with_borrow_mut(|buffers| buffers.speeds.as_mut_ptr().cast())
}

#[no_mangle]
pub extern "C" fn aggregate(groups: usize) -> *const f64 {
    BUFFERS.with_borrow_mut(|buffers| {
        let Buffers { ids, speeds, totals, seen } = buffers;
        totals.resize(groups, [0.0; 2]);
        totals.fill([0.0; 2]);
        seen.resize(groups, 0);
        seen.fill(0);

        let mut cursor = 0;
        for (sample, speed) in speeds.iter().enumerate() {
            let length = ids[cursor] as usize;
            cursor += 1;
            let stamp = sample + 1;
            for &id in &ids[cursor..cursor + length] {
                let group = id as usize;
                if seen[group] != stamp {
                    seen[group] = stamp;
                    totals[group][0] += speed[0];
                    totals[group][1] += speed[1];
                }
            }
            cursor += length;
        }

        totals.as_ptr().cast()
    })
}
