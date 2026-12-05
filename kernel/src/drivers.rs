//! Device drivers: what the kernel needs from hardware beyond the
//! processor, found on PCI or handed over by the firmware.

pub mod ahci;
pub mod dma;
pub mod gop;
pub mod mmio;
pub mod nvme;
pub mod pci;
pub mod usb;
