//! Inodes: a file's type, size and where its blocks are.

use crate::bytes::{put_u16, put_u32, u16_at, u32_at};

pub type Ino = u32;

pub const ROOT: Ino = 2;
const TYPE_MASK: u16 = 0xf000;
const TYPE_DIR: u16 = 0x4000;
const TYPE_FILE: u16 = 0x8000;
/// Direct pointers, then single, double and triple indirect ones.
pub const POINTERS: usize = 15;
pub const DIRECT: usize = 12;

#[derive(Clone, Debug)]
pub struct Inode {
    pub mode: u16,
    pub size: u64,
    pub links: u16,
    /// Space used, in 512-byte units, including indirect blocks.
    pub sectors: u32,
    pub block: [u32; POINTERS],
}

impl Inode {
    pub fn parse(b: &[u8]) -> Self {
        let size = u32_at(b, 4) as u64 | (u32_at(b, 108) as u64) << 32;
        let block = core::array::from_fn(|i| u32_at(b, 40 + 4 * i));
        Self {
            mode: u16_at(b, 0),
            size,
            links: u16_at(b, 26),
            sectors: u32_at(b, 28),
            block,
        }
    }

    /// An empty regular file with permissions rw-r--r--.
    pub fn file() -> Self {
        Self {
            mode: TYPE_FILE | 0o644,
            size: 0,
            links: 1,
            sectors: 0,
            block: [0; POINTERS],
        }
    }

    /// Writes the fields above, leaving the rest of the record as is.
    pub fn encode(&self, b: &mut [u8]) {
        put_u16(b, 0, self.mode);
        put_u32(b, 4, self.size as u32);
        put_u32(b, 108, (self.size >> 32) as u32);
        put_u16(b, 26, self.links);
        put_u32(b, 28, self.sectors);
        for (i, &p) in self.block.iter().enumerate() {
            put_u32(b, 40 + 4 * i, p);
        }
    }

    pub fn is_dir(&self) -> bool {
        self.mode & TYPE_MASK == TYPE_DIR
    }
}
