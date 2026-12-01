//! The superblock: geometry of the whole file system.

use crate::bytes::{u16_at, u32_at};
use crate::disk::SECTOR_SIZE;
use crate::group::DESC_SIZE;
use crate::{Error, Result};

pub const SECTOR: u64 = (1024 / SECTOR_SIZE) as u64;
pub const SIZE: usize = 1024;
const MAGIC: u16 = 0xef53;
const INCOMPAT_FILETYPE: u32 = 0x2;

#[derive(Clone, Debug)]
pub struct Superblock {
    pub blocks_count: u32,
    pub first_data_block: u32,
    pub block_size: usize,
    pub blocks_per_group: u32,
    pub inodes_per_group: u32,
    pub inode_size: usize,
}

impl Superblock {
    pub fn parse(b: &[u8]) -> Result<Self> {
        if u16_at(b, 56) != MAGIC {
            return Err(Error::BadMagic);
        }
        if u32_at(b, 96) & !INCOMPAT_FILETYPE != 0 {
            return Err(Error::Unsupported);
        }
        Ok(Self {
            blocks_count: u32_at(b, 4),
            first_data_block: u32_at(b, 20),
            block_size: 1024 << u32_at(b, 24),
            blocks_per_group: u32_at(b, 32),
            inodes_per_group: u32_at(b, 40),
            inode_size: u16_at(b, 88) as usize,
        })
    }

    pub fn sector(&self, block: u32) -> u64 {
        block as u64 * (self.block_size / SECTOR_SIZE) as u64
    }

    pub fn group_count(&self) -> usize {
        let blocks = self.blocks_count - self.first_data_block;
        blocks.div_ceil(self.blocks_per_group) as usize
    }

    /// The first block of the group descriptor table, and its length.
    pub fn group_table(&self) -> (u32, usize) {
        (self.first_data_block + 1, self.group_count() * DESC_SIZE)
    }
}
