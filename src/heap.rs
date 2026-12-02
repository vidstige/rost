//! The kernel heap: a free list over memory the architecture sets aside.

use crate::global::Global;
use core::alloc::{GlobalAlloc, Layout};
use core::ops::Range;
use core::ptr::null_mut;
use freelist::Heap;

struct KernelHeap(Global<Heap>);

unsafe impl GlobalAlloc for KernelHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let at = self.0.get().alloc(layout);
        at.map_or(null_mut(), |at| at as *mut u8)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { self.0.get().free(ptr as usize, layout) }
    }
}

#[global_allocator]
static HEAP: KernelHeap = KernelHeap(Global::new(Heap::new()));

/// Hands the heap unused memory, which must stay mapped.
pub fn init(memory: Range<usize>) {
    unsafe { HEAP.0.get().add(memory.start, memory.len()) }
}
