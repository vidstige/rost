//! QEMU's firmware configuration device: named files of data shared with
//! the host, some of them writable. Memory mapped on the virt machine,
//! with big-endian registers.

use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{Ordering::SeqCst, fence};

const BASE: usize = 0x0902_0000;
const DATA: usize = BASE;
const SELECTOR: usize = BASE + 8;
const DMA: usize = BASE + 16;

const FILE_DIR: u16 = 0x19;
const FILE_ENTRY_SIZE: usize = 64;

const DMA_ERROR: u32 = 1;
const DMA_SELECT: u32 = 8;
const DMA_WRITE: u32 = 0x10;

pub type Key = u16;

/// A DMA request, all fields big-endian.
#[repr(C)]
struct DmaAccess {
    control: u32,
    length: u32,
    address: u64,
}

fn select(key: Key) {
    unsafe { write_volatile(SELECTOR as *mut u16, key.to_be()) }
}

fn read(buf: &mut [u8]) {
    for byte in buf {
        *byte = unsafe { read_volatile(DATA as *const u8) };
    }
}

/// The key of the file called `name`.
pub fn find(name: &str) -> Option<Key> {
    select(FILE_DIR);
    let mut count = [0; 4];
    read(&mut count);
    for _ in 0..u32::from_be_bytes(count) {
        let mut entry = [0; FILE_ENTRY_SIZE];
        read(&mut entry);
        if entry[8..].split(|&b| b == 0).next() == Some(name.as_bytes()) {
            return Some(Key::from_be_bytes([entry[4], entry[5]]));
        }
    }
    None
}

/// Writes the file with `key`; files can only be written by DMA.
pub fn write(key: Key, data: &[u8]) -> Option<()> {
    let access = DmaAccess {
        control: ((key as u32) << 16 | DMA_SELECT | DMA_WRITE).to_be(),
        length: (data.len() as u32).to_be(),
        address: (data.as_ptr() as u64).to_be(),
    };
    fence(SeqCst);
    unsafe { write_volatile(DMA as *mut u64, (&raw const access as u64).to_be()) };
    // The device clears the control bits as it finishes, all but error.
    let control = loop {
        let control = u32::from_be(unsafe { read_volatile(&raw const access.control) });
        if control & !DMA_ERROR == 0 {
            break control;
        }
    };
    (control & DMA_ERROR == 0).then_some(())
}
