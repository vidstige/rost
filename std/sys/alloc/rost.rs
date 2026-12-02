//! dlmalloc over fresh zeroed pages from the kernel. Pages are never
//! handed back.

use crate::alloc::Layout;
use crate::ptr;
use crate::sys::pal::syscall::{self, MAP};

const PAGE_SIZE: usize = 4096;

struct Pages;

unsafe impl dlmalloc::Allocator for Pages {
    fn alloc(&self, size: usize) -> (*mut u8, usize, u32) {
        match syscall::call(MAP, [size, 0, 0]) {
            Ok(addr) => (addr as *mut u8, size, 0),
            Err(_) => (ptr::null_mut(), 0, 0),
        }
    }

    fn remap(&self, _ptr: *mut u8, _old: usize, _new: usize, _can_move: bool) -> *mut u8 {
        ptr::null_mut()
    }

    fn free_part(&self, _ptr: *mut u8, _old: usize, _new: usize) -> bool {
        false
    }

    fn free(&self, _ptr: *mut u8, _size: usize) -> bool {
        false
    }

    fn can_release_part(&self, _flags: u32) -> bool {
        false
    }

    fn allocates_zeros(&self) -> bool {
        true
    }

    fn page_size(&self) -> usize {
        PAGE_SIZE
    }
}

// Processes are single threaded, so access is never concurrent.
static mut DLMALLOC: dlmalloc::Dlmalloc<Pages> = dlmalloc::Dlmalloc::new_with_allocator(Pages);

fn dlmalloc() -> &'static mut dlmalloc::Dlmalloc<Pages> {
    unsafe { &mut *(&raw mut DLMALLOC) }
}

#[inline]
pub unsafe fn alloc(layout: Layout) -> *mut u8 {
    unsafe { dlmalloc().malloc(layout.size(), layout.align()) }
}

#[inline]
pub unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
    unsafe { dlmalloc().calloc(layout.size(), layout.align()) }
}

#[inline]
pub unsafe fn dealloc(ptr: *mut u8, layout: Layout) {
    unsafe { dlmalloc().free(ptr, layout.size(), layout.align()) }
}

#[inline]
pub unsafe fn realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
    unsafe { dlmalloc().realloc(ptr, layout.size(), layout.align(), new_size) }
}
