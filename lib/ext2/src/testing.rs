//! Test fixtures: an in-memory disk holding fixture.img.

use crate::{Disk, Fs, Result, SECTOR_SIZE};

impl Disk for Vec<u8> {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> Result<()> {
        let at = sector as usize * SECTOR_SIZE;
        buf.copy_from_slice(&self[at..at + buf.len()]);
        Ok(())
    }

    fn write(&mut self, sector: u64, buf: &[u8]) -> Result<()> {
        let at = sector as usize * SECTOR_SIZE;
        self[at..at + buf.len()].copy_from_slice(buf);
        Ok(())
    }
}

pub fn fixture() -> Fs<Vec<u8>> {
    Fs::mount(include_bytes!("../fixture.img").to_vec()).unwrap()
}

/// Contents of fixture.sh's big.bin, when `len` is 300 KiB.
pub fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}
