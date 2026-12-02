//! Page tables: four levels of 512 entries over 4 KiB pages. Every
//! address space shares one identity map of the first 512 GiB in 1 GiB
//! pages, for the kernel only; processes live in the 512 GiB after it.

use crate::frames;
use crate::global::Global;
use alloc::boxed::Box;
use core::arch::asm;

pub type VirtAddr = usize;

pub const PAGE_SIZE: usize = 4096;
const ENTRIES: usize = 512;
/// Address bits each level translates from, levels 4 to 1.
const LEVEL_SHIFTS: [u32; 4] = [39, 30, 21, 12];

const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const HUGE: u64 = 1 << 7;
const ADDRESS: u64 = 0x000f_ffff_ffff_f000;
const USER_TABLE: u64 = PRESENT | WRITABLE | USER;

#[repr(C, align(4096))]
struct Table([u64; ENTRIES]);

/// The level 3 table of the kernel's identity map.
static KERNEL: Global<u64> = Global::new(0);

/// The table an entry points to, created if missing.
fn next_table(entry: &mut u64) -> Option<&mut Table> {
    if *entry & PRESENT == 0 {
        *entry = frames::alloc_zeroed()? as u64 | USER_TABLE;
    }
    Some(unsafe { &mut *((*entry & ADDRESS) as *mut Table) })
}

fn index(va: VirtAddr, level: usize) -> usize {
    va >> LEVEL_SHIFTS[level] & (ENTRIES - 1)
}

pub fn init() {
    let identity = core::array::from_fn(|i| (i as u64) << 30 | PRESENT | WRITABLE | HUGE);
    *KERNEL.get() = Box::leak(Box::new(Table(identity))) as *mut Table as u64;
}

pub struct AddressSpace {
    root: Box<Table>,
}

impl AddressSpace {
    /// Maps just the kernel.
    pub fn new() -> Self {
        let mut root = Box::new(Table([0; ENTRIES]));
        root.0[0] = *KERNEL.get() | PRESENT | WRITABLE;
        Self { root }
    }

    /// Backs the user page at `va` with zeroed memory, unless it already
    /// is backed. Fails when out of pages.
    pub fn map_zeroed(&mut self, va: VirtAddr) -> Option<()> {
        let l3 = next_table(&mut self.root.0[index(va, 0)])?;
        let l2 = next_table(&mut l3.0[index(va, 1)])?;
        let l1 = next_table(&mut l2.0[index(va, 2)])?;
        let entry = &mut l1.0[index(va, 3)];
        if *entry & PRESENT == 0 {
            *entry = frames::alloc_zeroed()? as u64 | USER_TABLE;
        }
        Some(())
    }

    pub fn activate(&self) {
        let root = &raw const *self.root as u64;
        unsafe { asm!("mov cr3, {}", in(reg) root, options(nostack)) };
    }
}
