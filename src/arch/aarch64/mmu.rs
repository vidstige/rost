//! Page tables and the MMU. 4 KiB pages and 39-bit virtual addresses, so
//! translation starts at level 1, where each entry spans 1 GiB. Every
//! address space identity maps the kernel in its low 2 GiB, reachable
//! from EL1 only: devices first, then RAM.

use crate::frames;
use alloc::boxed::Box;
use core::arch::asm;

pub type VirtAddr = usize;

pub const PAGE_SIZE: usize = 4096;
const ENTRIES: usize = 512;
/// Address bits each level translates from, levels 1 to 3.
const LEVEL_SHIFTS: [u32; 3] = [30, 21, 12];
const RAM_START: u64 = 0x4000_0000;

const VALID: u64 = 1;
/// Marks a table, rather than a block, at levels 1 and 2, and a page at
/// level 3.
const TABLE_OR_PAGE: u64 = 1 << 1;
const NORMAL: u64 = 0 << 2;
const DEVICE: u64 = 1 << 2;
const EL0_ACCESS: u64 = 1 << 6;
const INNER_SHAREABLE: u64 = 3 << 8;
const ACCESSED: u64 = 1 << 10;
const EL1_NO_EXEC: u64 = 1 << 53;
const EL0_NO_EXEC: u64 = 1 << 54;
const ADDRESS: u64 = 0x0000_ffff_ffff_f000;

const KERNEL_DEVICES: u64 = VALID | DEVICE | ACCESSED | EL1_NO_EXEC | EL0_NO_EXEC;
const KERNEL_RAM: u64 = RAM_START | VALID | NORMAL | INNER_SHAREABLE | ACCESSED | EL0_NO_EXEC;
const USER_PAGE: u64 =
    VALID | TABLE_OR_PAGE | NORMAL | INNER_SHAREABLE | ACCESSED | EL0_ACCESS | EL1_NO_EXEC;

/// Attribute 0 is write-back cacheable normal memory, 1 is device memory.
const MAIR: u64 = 0xff;
/// 39-bit addresses in TTBR0, cached and inner shareable walks, 4 KiB
/// granule, no TTBR1 walks, 40-bit physical addresses.
const TCR: u64 = 25 | 1 << 8 | 1 << 10 | 3 << 12 | 1 << 23 | 2 << 32;
const SCTLR_MMU: u64 = 1;
const SCTLR_DATA_CACHE: u64 = 1 << 2;
const SCTLR_INSTRUCTION_CACHE: u64 = 1 << 12;

/// A page table.
#[repr(C, align(4096))]
struct Page([u64; ENTRIES]);

/// The table an entry points to, created if missing.
fn next_table(entry: &mut u64) -> Option<&mut Page> {
    if *entry & VALID == 0 {
        *entry = frames::alloc_zeroed()? as u64 | VALID | TABLE_OR_PAGE;
    }
    Some(unsafe { &mut *((*entry & ADDRESS) as *mut Page) })
}

fn index(va: VirtAddr, level: usize) -> usize {
    va >> LEVEL_SHIFTS[level] & (ENTRIES - 1)
}

pub struct AddressSpace {
    root: Box<Page>,
}

impl AddressSpace {
    /// Maps just the kernel.
    pub fn new() -> Self {
        let mut root = Box::new(Page([0; ENTRIES]));
        root.0[0] = KERNEL_DEVICES;
        root.0[1] = KERNEL_RAM;
        Self { root }
    }

    /// Backs the user page at `va` with zeroed memory, unless it already
    /// is backed. Fails when out of pages.
    pub fn map_zeroed(&mut self, va: VirtAddr) -> Option<()> {
        let l2 = next_table(&mut self.root.0[index(va, 0)])?;
        let l3 = next_table(&mut l2.0[index(va, 1)])?;
        let entry = &mut l3.0[index(va, 2)];
        if *entry & VALID == 0 {
            *entry = frames::alloc_zeroed()? as u64 | USER_PAGE;
        }
        // Make the entry visible to the table walker.
        unsafe { asm!("dsb ishst", "isb") };
        Some(())
    }

    pub fn activate(&self) {
        let root = &raw const *self.root as u64;
        unsafe {
            asm!(
                "msr ttbr0_el1, {}",
                "tlbi vmalle1",
                "dsb ish",
                "isb",
                in(reg) root,
            );
        }
    }
}

/// Turns on translation and caches, starting in `space`.
pub fn enable(space: &AddressSpace) {
    unsafe {
        asm!("msr mair_el1, {}", "msr tcr_el1, {}", "isb", in(reg) MAIR, in(reg) TCR);
    }
    space.activate();
    let on = SCTLR_MMU | SCTLR_DATA_CACHE | SCTLR_INSTRUCTION_CACHE;
    unsafe {
        asm!(
            "mrs {0}, sctlr_el1",
            "orr {0}, {0}, {1}",
            "msr sctlr_el1, {0}",
            "isb",
            out(reg) _,
            in(reg) on,
        );
    }
}
