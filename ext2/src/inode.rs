//! Inodes: a file's type, size and where its blocks are.

use crate::bytes::{u16_at, u32_at};

pub type Ino = u32;

pub const ROOT: Ino = 2;
const TYPE_MASK: u16 = 0xf000;
const TYPE_DIR: u16 = 0x4000;
/// Direct pointers, then single, double and triple indirect ones.
pub const POINTERS: usize = 15;
pub const DIRECT: usize = 12;

#[derive(Clone, Debug)]
pub struct Inode {
    pub mode: u16,
    pub size: u64,
    pub block: [u32; POINTERS],
}

impl Inode {
    pub fn parse(b: &[u8]) -> Self {
        let size = u32_at(b, 4) as u64 | (u32_at(b, 108) as u64) << 32;
        let block = core::array::from_fn(|i| u32_at(b, 40 + 4 * i));
        Self { mode: u16_at(b, 0), size, block }
    }

    pub fn is_dir(&self) -> bool {
        self.mode & TYPE_MASK == TYPE_DIR
    }
}
