//! The drive holding the root file system: NVMe when there is one, else
//! the first SATA disk.

use crate::drivers::{ahci::Ahci, nvme::Nvme};
use ext2::{Disk, Result};

pub enum Drive {
    Nvme(Nvme),
    Sata(Ahci),
}

pub fn find() -> Option<Drive> {
    Nvme::find().map(Drive::Nvme).or_else(|| Ahci::find().map(Drive::Sata))
}

impl Disk for Drive {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> Result<()> {
        match self {
            Drive::Nvme(d) => d.read(sector, buf),
            Drive::Sata(d) => d.read(sector, buf),
        }
    }

    fn write(&mut self, sector: u64, buf: &[u8]) -> Result<()> {
        match self {
            Drive::Nvme(d) => d.write(sector, buf),
            Drive::Sata(d) => d.write(sector, buf),
        }
    }
}
