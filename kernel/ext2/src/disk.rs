//! The block device a file system lives on.

use crate::Result;

pub const SECTOR_SIZE: usize = 512;

/// Buffers are whole sectors; `sector` is where the first one starts.
pub trait Disk {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> Result<()>;
    fn write(&mut self, sector: u64, buf: &[u8]) -> Result<()>;
}
