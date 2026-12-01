//! Bump allocator over the heap region reserved in kernel.ld. Never frees.

use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

unsafe extern "C" {
    static __heap_start: u8;
    static __heap_end: u8;
}

struct Bump {
    next: AtomicUsize,
}

// One core and no interrupts, so a separate load and store is enough.
// Read-modify-write atomics would need exclusive monitors, which are not
// guaranteed on device memory, and all memory is device memory while the
// MMU is off.
unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let start = &raw const __heap_start as usize;
        let end = &raw const __heap_end as usize;
        let next = self.next.load(Relaxed).max(start);
        let addr = next.next_multiple_of(layout.align());
        if addr + layout.size() > end {
            return core::ptr::null_mut();
        }
        self.next.store(addr + layout.size(), Relaxed);
        addr as *mut u8
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
}

#[global_allocator]
static HEAP: Bump = Bump { next: AtomicUsize::new(0) };
