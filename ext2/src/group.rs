//! Block group descriptors: where each group keeps its bitmaps and inodes.

use crate::bytes::{put_u16, u16_at, u32_at};

pub const DESC_SIZE: usize = 32;

#[derive(Clone, Debug)]
pub struct Group {
    pub block_bitmap: u32,
    pub inode_bitmap: u32,
    pub inode_table: u32,
    pub free_blocks: u16,
    pub free_inodes: u16,
}

impl Group {
    pub fn parse(b: &[u8]) -> Self {
        Self {
            block_bitmap: u32_at(b, 0),
            inode_bitmap: u32_at(b, 4),
            inode_table: u32_at(b, 8),
            free_blocks: u16_at(b, 12),
            free_inodes: u16_at(b, 14),
        }
    }

    pub fn encode(&self, b: &mut [u8]) {
        put_u16(b, 12, self.free_blocks);
        put_u16(b, 14, self.free_inodes);
    }
}
