//! Memory-mapped device registers, at an address the kernel maps one to
//! one.

use core::ptr::{read_volatile, write_volatile};

#[derive(Clone, Copy)]
pub struct Mmio(pub usize);

impl Mmio {
    pub fn read32(self, at: usize) -> u32 {
        unsafe { read_volatile((self.0 + at) as *const u32) }
    }

    pub fn read64(self, at: usize) -> u64 {
        unsafe { read_volatile((self.0 + at) as *const u64) }
    }

    pub fn write32(self, at: usize, value: u32) {
        unsafe { write_volatile((self.0 + at) as *mut u32, value) }
    }

    pub fn write64(self, at: usize, value: u64) {
        unsafe { write_volatile((self.0 + at) as *mut u64, value) }
    }
}
