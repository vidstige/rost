//! What differs between processor architectures. Only x86_64 is
//! supported; aarch64 lived beside it until commit c0d7db3, and can come
//! back as another module here. Each one provides:
//!
//! - `init_console` and `init`, which the UEFI entry point calls before
//!   and after leaving boot services;
//! - `AddressSpace`, with `new`, `map_zeroed` and `activate`, and
//!   `PAGE_SIZE`;
//! - `USER_START..USER_END`, the addresses processes live at, and
//!   `ELF_MACHINE` and `RELATIVE_RELOCATION`, for the programs they run;
//! - `enter_user`, `console_write` and `power_off`;
//! - `pci_read` and `pci_write`, for PCI configuration space;
//! - traps that come back through `syscall::dispatch`, and end the
//!   process with `process::exit` when it faults.

#[cfg(target_arch = "x86_64")]
mod x86_64;
#[cfg(target_arch = "x86_64")]
pub use x86_64::*;
