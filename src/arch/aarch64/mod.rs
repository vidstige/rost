//! aarch64 on QEMU's virt machine, booted with -kernel.

mod boot;
mod exception;
mod mmu;
mod psci;
mod uart;

pub use exception::enter_user;
pub use mmu::{AddressSpace, PAGE_SIZE, VirtAddr};
pub use psci::system_off as power_off;
pub use uart::write_bytes as console_write;

use crate::{display, frames, heap};
use alloc::boxed::Box;

/// Where programs are linked, by --image-base in
/// std/aarch64-unknown-rost.json.
pub const USER_START: VirtAddr = 0x2_0000_0000;
pub const USER_END: VirtAddr = 0x4_0000_0000;
pub const ELF_MACHINE: usize = 183;

unsafe extern "C" {
    static __heap_start: u8;
    static __heap_end: u8;
    static __frames_start: u8;
    static __frames_end: u8;
}

#[unsafe(no_mangle)]
extern "C" fn start() -> ! {
    heap::init(&raw const __heap_start as usize..&raw const __heap_end as usize);
    frames::init(&raw const __frames_start as usize..&raw const __frames_end as usize);
    exception::init();
    mmu::enable(Box::leak(Box::new(AddressSpace::new())));
    crate::kmain(display::find())
}
