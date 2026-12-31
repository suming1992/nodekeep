// Private worker instance. Only use fresh pages beyond the module's initial memory.
#[cfg(target_feature="atomics")]
compile_error!("offline allocator requires a single-threaded wasm instance");
use std::{alloc::{GlobalAlloc, Layout}, arch::wasm32, ptr::null_mut};
const PAGE:usize = 65536;
struct Heap;
static mut FREE:[usize;31] = [0;31];
static mut NEXT:usize = 0;
static mut END:usize = 0;

fn class(layout:Layout)->usize {
    let size=layout.size().max(layout.align()).max(8);
    (usize::BITS - (size-1).leading_zeros()) as usize
}

// SAFETY: no threads, no host calls or allocation while manipulating these lists.
// Blocks are exclusive, power-of-two sized and aligned to their full size.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout:Layout)->*mut u8 {
        let k=class(layout);
        if k>30 { return null_mut() }
        let size=1usize<<k;
        // SAFETY: k is checked. Only dealloc inserts blocks; each head is an
        // aligned, non-live block large enough for its initialized link word.
        unsafe {
            let head=FREE[k];
            if head!=0 {
                FREE[k]=*(head as *const usize);
                return head as *mut u8;
            }
            if let Some(p)=NEXT.checked_next_multiple_of(size)
                && let Some(end)=p.checked_add(size) && end<=END {
                NEXT=end;
                return p as *mut u8;
            }
        }
        // Page growth is contiguous, but the previous size need not be aligned
        // to a class larger than a page. Reserve padding before returning it.
        let pages=if size<=PAGE { 1 } else { 2*(size/PAGE)-1 };
        let old=wasm32::memory_grow(0,pages);
        let Some(end)=old.checked_add(pages).and_then(|n|n.checked_mul(PAGE)) else {
            return null_mut();
        };
        let p=(old*PAGE).next_multiple_of(size);
        // SAFETY: success reserved [old*PAGE,end). Padding is at most size-PAGE
        // for large blocks and zero otherwise. No prior live block overlaps it.
        unsafe { NEXT=p+size; END=end; }
        p as *mut u8
    }
    unsafe fn dealloc(&self, p:*mut u8, layout:Layout) {
        let k=class(layout);
        // SAFETY: GlobalAlloc requires the matching live pointer and layout.
        // The block is at least 8-byte aligned, >=8 bytes, k<=30, now exclusively ours.
        unsafe { p.cast::<usize>().write(FREE[k]); FREE[k]=p as usize; }
    }
}
#[global_allocator]
static HEAP:Heap=Heap;
