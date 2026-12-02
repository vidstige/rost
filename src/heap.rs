//! The kernel heap: a free list over the region reserved in kernel.ld.

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr::null_mut;
use freelist::Heap;

unsafe extern "C" {
    static __heap_start: u8;
    static __heap_end: u8;
}

struct KernelHeap(UnsafeCell<Heap>);

// One core and no interrupts, so allocations never overlap in time.
unsafe impl Sync for KernelHeap {}

impl KernelHeap {
    #[allow(clippy::mut_from_ref)]
    fn get(&self) -> &mut Heap {
        unsafe { &mut *self.0.get() }
    }
}

unsafe impl GlobalAlloc for KernelHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        self.get().alloc(layout).map_or(null_mut(), |at| at as *mut u8)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { self.get().free(ptr as usize, layout) }
    }
}

#[global_allocator]
static HEAP: KernelHeap = KernelHeap(UnsafeCell::new(Heap::new()));

pub fn init() {
    let start = &raw const __heap_start as usize;
    let end = &raw const __heap_end as usize;
    unsafe { HEAP.get().add(start, end - start) }
}
