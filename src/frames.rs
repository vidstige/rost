//! Pages for processes: their memory and page tables. Kept apart from the
//! kernel heap, so a process running out of memory cannot starve the
//! kernel.

use crate::global::Global;
use crate::mmu::PAGE_SIZE;
use core::alloc::Layout;
use freelist::Heap;

unsafe extern "C" {
    static __frames_start: u8;
    static __frames_end: u8;
}

static FRAMES: Global<Heap> = Global::new(Heap::new());

pub fn init() {
    let start = &raw const __frames_start as usize;
    let end = &raw const __frames_end as usize;
    unsafe { FRAMES.get().add(start, end - start) }
}

/// A zeroed page, while any are left.
pub fn alloc_zeroed() -> Option<usize> {
    let page = Layout::from_size_align(PAGE_SIZE, PAGE_SIZE).unwrap();
    let at = FRAMES.get().alloc(page)?;
    unsafe { core::ptr::write_bytes(at as *mut u8, 0, PAGE_SIZE) };
    Some(at)
}
