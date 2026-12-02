//! What differs between processor architectures. Each one provides:
//!
//! - an entry point that hands memory to `heap::init` and `frames::init`,
//!   sets itself up, finds the display and calls `kmain`;
//! - `AddressSpace`, with `new`, `map_zeroed` and `activate`, and
//!   `PAGE_SIZE`;
//! - `USER_START..USER_END`, the addresses processes live at, and
//!   `ELF_MACHINE`, the programs they run;
//! - `enter_user`, `console_write` and `power_off`;
//! - `pci_read` and `pci_write`, for PCI configuration space;
//! - traps that come back through `syscall::dispatch`, and end the
//!   process with `process::exit` when it faults.

#[cfg(target_arch = "aarch64")]
mod aarch64;
#[cfg(target_arch = "aarch64")]
pub use aarch64::*;

#[cfg(target_arch = "x86_64")]
mod x86_64;
#[cfg(target_arch = "x86_64")]
pub use x86_64::*;
