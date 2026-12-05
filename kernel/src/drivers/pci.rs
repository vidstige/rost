//! PCI devices, found by scanning every bus, device and function.

use crate::arch::{pci_read, pci_write};

/// Bus, device and function, laid out as in a configuration address:
/// bits 16 to 23, 11 to 15 and 8 to 10.
pub type Location = u32;

const VENDOR: u8 = 0x00;
const COMMAND: u8 = 0x04;
const CLASS: u8 = 0x08;
const BARS: u8 = 0x10;

const NO_DEVICE: u32 = 0xffff;
const MEMORY_SPACE: u32 = 1 << 1;
const BUS_MASTER: u32 = 1 << 2;
const BAR_TYPE: u32 = 0b110;
const BAR_64_BIT: u32 = 0b100;
const BAR_FLAGS: u32 = 0xf;

pub struct Device(Location);

/// The devices of `class`: class, subclass and programming interface, a
/// byte each.
pub fn all(class: u32) -> impl Iterator<Item = Device> {
    (0..1 << 16)
        .map(|i| i << 8)
        .filter(|&at| pci_read(at, VENDOR) & 0xffff != NO_DEVICE)
        .filter(move |&at| pci_read(at, CLASS) >> 8 == class)
        .map(Device)
}

pub fn find(class: u32) -> Option<Device> {
    all(class).next()
}

impl Device {
    /// The memory address in base address register `n`, which takes the
    /// next register too when it is 64-bit.
    pub fn bar(&self, n: u8) -> usize {
        let low = pci_read(self.0, BARS + 4 * n);
        let high = match low & BAR_TYPE {
            BAR_64_BIT => pci_read(self.0, BARS + 4 * n + 4),
            _ => 0,
        };
        (high as usize) << 32 | (low & !BAR_FLAGS) as usize
    }

    /// The vendor in the low half, the device in the high.
    pub fn id(&self) -> u32 {
        pci_read(self.0, VENDOR)
    }

    /// Lets the device answer memory accesses and do DMA.
    pub fn enable(&self) {
        let command = pci_read(self.0, COMMAND);
        pci_write(self.0, COMMAND, command | MEMORY_SPACE | BUS_MASTER);
    }
}
