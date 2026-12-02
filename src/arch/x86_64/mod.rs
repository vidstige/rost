//! x86_64 PCs, booted by UEFI firmware.

mod gdt;
mod paging;
mod pci;
mod port;
mod serial;
mod trap;

pub use paging::{AddressSpace, PAGE_SIZE, VirtAddr};
pub use pci::{pci_read, pci_write};
pub use serial::{init as init_console, write_bytes as console_write};
pub use trap::enter_user;

use alloc::vec;
use core::arch::asm;

/// The 512 GiB after the kernel's identity map.
pub const USER_START: VirtAddr = 0x80_0000_0000;
pub const USER_END: VirtAddr = 0x100_0000_0000;
pub const ELF_MACHINE: usize = 62;
pub const RELATIVE_RELOCATION: usize = 8;

const TRAP_STACK_SIZE: usize = 64 << 10;

/// Stops the processor for good, leaving the screen as it is.
pub fn halt() -> ! {
    loop {
        unsafe { asm!("cli", "hlt") }
    }
}

/// Sets up segments, traps and paging, once boot services are left.
pub fn init() {
    let stack = vec![0u8; TRAP_STACK_SIZE].leak();
    let top = stack.as_ptr() as u64 + TRAP_STACK_SIZE as u64;
    gdt::init(top);
    trap::init(top);
    paging::init();
}
