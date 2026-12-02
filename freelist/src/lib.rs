//! First-fit free-list allocator over memory handed to it. Free blocks are
//! kept in address order and merged with their neighbours when freed.
//! Not thread-safe; callers serialize access.
#![cfg_attr(not(test), no_std)]

use core::alloc::Layout;
use core::ptr;

/// Blocks start aligned to and are sized in multiples of this, so every
/// free block, and every piece left over when splitting one, has room
/// for its header.
const UNIT: usize = 16;

pub type Addr = usize;

/// Sits at the start of each free block. `next` is 0 at the list end.
#[derive(Clone, Copy)]
struct Free {
    size: usize,
    next: Addr,
}

fn header(at: Addr) -> Free {
    unsafe { ptr::read(at as *const Free) }
}

fn set_header(at: Addr, size: usize, next: Addr) {
    unsafe { ptr::write(at as *mut Free, Free { size, next }) }
}

fn block_size(layout: Layout) -> usize {
    layout.size().max(1).next_multiple_of(UNIT)
}

/// The free list; empty until memory is added.
pub struct Heap {
    head: Addr,
}

impl Heap {
    pub const fn new() -> Self {
        Self { head: 0 }
    }

    /// Hands the region `start..start + size` to the heap.
    ///
    /// # Safety
    /// The region must be unused memory, not at address 0, that outlives
    /// the heap.
    pub unsafe fn add(&mut self, start: Addr, size: usize) {
        let aligned = start.next_multiple_of(UNIT);
        let size = (start + size).saturating_sub(aligned) / UNIT * UNIT;
        self.release(aligned, size);
    }

    fn set_next(&mut self, prev: Addr, next: Addr) {
        match prev {
            0 => self.head = next,
            _ => set_header(prev, header(prev).size, next),
        }
    }

    /// Puts a block in address order, merging it with adjacent ones.
    fn release(&mut self, at: Addr, size: usize) {
        if size == 0 {
            return;
        }
        let (mut prev, mut next) = (0, self.head);
        while next != 0 && next < at {
            (prev, next) = (next, header(next).next);
        }
        let (size, next) = if next == at + size {
            (size + header(next).size, header(next).next)
        } else {
            (size, next)
        };
        set_header(at, size, next);
        if prev != 0 && prev + header(prev).size == at {
            set_header(prev, header(prev).size + size, next);
        } else {
            self.set_next(prev, at);
        }
    }

    pub fn alloc(&mut self, layout: Layout) -> Option<Addr> {
        let size = block_size(layout);
        let align = layout.align().max(UNIT);
        let (mut prev, mut at) = (0, self.head);
        while at != 0 {
            let Free { size: len, next } = header(at);
            let start = at.next_multiple_of(align);
            if start + size <= at + len {
                self.set_next(prev, next);
                self.release(at, start - at);
                self.release(start + size, at + len - start - size);
                return Some(start);
            }
            (prev, at) = (at, next);
        }
        None
    }

    /// # Safety
    /// `at` must come from `alloc` on this heap with the same layout.
    pub unsafe fn free(&mut self, at: Addr, layout: Layout) {
        self.release(at, block_size(layout));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: usize = 64 * 1024;

    /// A heap over a leaked buffer; the buffer address is returned too.
    fn heap() -> (Heap, Addr) {
        let memory = Box::leak(vec![0u128; SIZE / 16].into_boxed_slice());
        let start = memory.as_mut_ptr() as Addr;
        let mut heap = Heap::new();
        unsafe { heap.add(start, SIZE) };
        (heap, start)
    }

    fn blocks(heap: &Heap) -> Vec<(Addr, usize)> {
        let next = |&(at, _): &(Addr, usize)| {
            let next = header(at).next;
            (next != 0).then(|| (next, header(next).size))
        };
        let first = (heap.head != 0).then(|| (heap.head, header(heap.head).size));
        core::iter::successors(first, next).collect()
    }

    fn layout(size: usize, align: usize) -> Layout {
        Layout::from_size_align(size, align).unwrap()
    }

    #[test]
    fn allocations_are_aligned_and_disjoint() {
        let (mut heap, _) = heap();
        let layouts = [layout(1, 1), layout(100, 8), layout(64, 4096), layout(24, 16)];
        let mut taken: Vec<_> = layouts
            .iter()
            .map(|&l| (heap.alloc(l).unwrap(), l))
            .collect();
        assert!(taken.iter().all(|(at, l)| at % l.align() == 0));
        taken.sort_by_key(|&(at, _)| at);
        assert!(taken.windows(2).all(|w| w[0].0 + w[0].1.size() <= w[1].0));
    }

    #[test]
    fn freeing_everything_in_any_order_restores_one_block() {
        let (mut heap, start) = heap();
        let sizes = [40, 4096, 8, 300, 1000, 16, 2000];
        let taken: Vec<_> = sizes
            .iter()
            .map(|&n| (heap.alloc(layout(n, 8)).unwrap(), layout(n, 8)))
            .collect();
        for &i in &[3, 0, 6, 1, 5, 2, 4] {
            let (at, l) = taken[i];
            unsafe { heap.free(at, l) };
        }
        assert_eq!(blocks(&heap), [(start, SIZE)]);
    }

    #[test]
    fn freed_memory_is_reused() {
        let (mut heap, _) = heap();
        let l = layout(SIZE / 2, 8);
        let a = heap.alloc(l).unwrap();
        unsafe { heap.free(a, l) };
        assert_eq!(heap.alloc(l), Some(a));
    }

    #[test]
    fn exhausted_heap_returns_none() {
        let (mut heap, _) = heap();
        assert!(heap.alloc(layout(SIZE, 8)).is_some());
        assert_eq!(heap.alloc(layout(1, 1)), None);
    }

    #[test]
    fn alignment_gap_stays_free() {
        let (mut heap, start) = heap();
        let at = heap.alloc(layout(16, 4096)).unwrap();
        let free: usize = blocks(&heap).iter().map(|&(_, n)| n).sum();
        assert_eq!(free, SIZE - 16);
        assert!(at == start || blocks(&heap)[0] == (start, at - start));
    }
}
