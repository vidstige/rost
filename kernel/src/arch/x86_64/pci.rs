//! PCI configuration space, through the legacy I/O ports.

use super::port::{Port, in32, out32};
use crate::drivers::pci::Location;

const ADDRESS: Port = 0xcf8;
const DATA: Port = 0xcfc;
const ENABLE: u32 = 1 << 31;

fn select(at: Location, offset: u8) {
    out32(ADDRESS, ENABLE | at | (offset & 0xfc) as u32);
}

pub fn pci_read(at: Location, offset: u8) -> u32 {
    select(at, offset);
    in32(DATA)
}

pub fn pci_write(at: Location, offset: u8, value: u32) {
    select(at, offset);
    out32(DATA, value);
}
