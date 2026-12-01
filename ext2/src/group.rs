//! Block group descriptors: where each group keeps its bitmaps and inodes.

use crate::bytes::u32_at;

pub const DESC_SIZE: usize = 32;

#[derive(Clone, Debug)]
pub struct Group {
    pub inode_table: u32,
}

impl Group {
    pub fn parse(b: &[u8]) -> Self {
        Self { inode_table: u32_at(b, 8) }
    }
}
