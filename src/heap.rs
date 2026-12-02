//! The kernel heap: a free list over the region reserved in kernel.ld.

use crate::global::Global;
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::null_mut;
use freelist::Heap;

unsafe extern "C" {
    static __heap_start: u8;
    static __heap_end: u8;
}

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

pub fn init() {
    let start = &raw const __heap_start as usize;
    let end = &raw const __heap_end as usize;
    unsafe { HEAP.0.get().add(start, end - start) }
}
