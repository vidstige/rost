//! GUID partition tables: a partition, found by its type, served as a
//! disk of its own. Only the primary table is read.

use alloc::vec;
use ext2::{Disk, Error, Result, SECTOR_SIZE};

pub type Guid = [u8; 16];

/// Linux file system data, 0fc63daf-8483-4772-8e79-3d69d8477de4, in the
/// mixed-endian byte order GPT stores.
pub const LINUX: Guid = [
    0xaf, 0x3d, 0xc6, 0x0f, 0x83, 0x84, 0x72, 0x47,
    0x8e, 0x79, 0x3d, 0x69, 0xd8, 0x47, 0x7d, 0xe4,
];
const HEADER_SECTOR: u64 = 1;
const SIGNATURE: &[u8] = b"EFI PART";

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}

fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

pub struct Partition<D> {
    disk: D,
    start: u64,
    sectors: u64,
}

impl<D: Disk> Partition<D> {
    /// The first partition of type `kind`.
    pub fn find(mut disk: D, kind: &Guid) -> Result<Self> {
        let mut header = [0; SECTOR_SIZE];
        disk.read(HEADER_SECTOR, &mut header)?;
        if !header.starts_with(SIGNATURE) {
            return Err(Error::BadMagic);
        }
        let (count, size) = (u32_at(&header, 80) as usize, u32_at(&header, 84) as usize);
        let mut entries = vec![0; (count * size).next_multiple_of(SECTOR_SIZE)];
        disk.read(u64_at(&header, 72), &mut entries)?;
        let mut all = entries.chunks(size).take(count);
        let entry = all.find(|e| e[..16] == kind[..]).ok_or(Error::NotFound)?;
        let (start, last) = (u64_at(entry, 32), u64_at(entry, 40));
        Ok(Self { disk, start, sectors: last + 1 - start })
    }

    /// Where `len` bytes from `sector` lie on the disk, if inside the
    /// partition.
    fn locate(&self, sector: u64, len: usize) -> Result<u64> {
        let end = sector + len.div_ceil(SECTOR_SIZE) as u64;
        if end > self.sectors {
            return Err(Error::Io);
        }
        Ok(self.start + sector)
    }
}

impl<D: Disk> Disk for Partition<D> {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> Result<()> {
        let sector = self.locate(sector, buf.len())?;
        self.disk.read(sector, buf)
    }

    fn write(&mut self, sector: u64, buf: &[u8]) -> Result<()> {
        let sector = self.locate(sector, buf.len())?;
        self.disk.write(sector, buf)
    }
}
