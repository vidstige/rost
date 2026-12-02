//! Page tables and the MMU. 4 KiB pages and 39-bit virtual addresses, so
//! translation starts at level 1, where each entry spans 1 GiB. The
//! kernel is identity mapped in the low 2 GiB, reachable from EL1 only:
//! devices first, then RAM.

use alloc::boxed::Box;
use core::arch::asm;

const ENTRIES: usize = 512;
const RAM_START: u64 = 0x4000_0000;

const VALID: u64 = 1;
const NORMAL: u64 = 0 << 2;
const DEVICE: u64 = 1 << 2;
const INNER_SHAREABLE: u64 = 3 << 8;
const ACCESSED: u64 = 1 << 10;
const EL1_NO_EXEC: u64 = 1 << 53;
const EL0_NO_EXEC: u64 = 1 << 54;

const KERNEL_DEVICES: u64 = VALID | DEVICE | ACCESSED | EL1_NO_EXEC | EL0_NO_EXEC;
const KERNEL_RAM: u64 = RAM_START | VALID | NORMAL | INNER_SHAREABLE | ACCESSED | EL0_NO_EXEC;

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
