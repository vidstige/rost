//! Pages for processes: their memory and page tables. Kept apart from the
//! kernel heap, so a process running out of memory cannot starve the
//! kernel.

use crate::arch::PAGE_SIZE;
use crate::global::Global;
use core::alloc::Layout;
use core::ops::Range;
use freelist::Heap;

static FRAMES: Global<Heap> = Global::new(Heap::new());

/// Hands the pool unused memory, which must stay mapped.
pub fn init(memory: Range<usize>) {
    unsafe { FRAMES.get().add(memory.start, memory.len()) }
}

/// A zeroed page, while any are left.
pub fn alloc_zeroed() -> Option<usize> {
    let page = Layout::from_size_align(PAGE_SIZE, PAGE_SIZE).unwrap();
    let at = FRAMES.get().alloc(page)?;
    unsafe { core::ptr::write_bytes(at as *mut u8, 0, PAGE_SIZE) };
    Some(at)
}
