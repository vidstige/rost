//! PL011 serial console, as found on QEMU virt.

use core::ptr::{read_volatile, write_volatile};

const BASE: usize = 0x0900_0000;
const DR: *mut u32 = BASE as *mut u32;
const FR: *const u32 = (BASE + 0x18) as *const u32;
const FR_TXFF: u32 = 1 << 5;

fn put(byte: u8) {
    unsafe {
        while read_volatile(FR) & FR_TXFF != 0 {}
        write_volatile(DR, byte as u32);
    }
}

pub fn write_bytes(bytes: &[u8]) {
    for &byte in bytes {
        put(byte);
    }
}
