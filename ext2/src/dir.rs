//! Directory blocks: a chain of variable-length entries.

use crate::bytes::{u16_at, u32_at};
use crate::inode::Ino;
use alloc::string::String;
use core::iter::successors;

#[derive(Clone, Debug, PartialEq)]
pub struct DirEntry {
    pub inode: Ino,
    pub name: String,
}

/// Stops at the block end, or at a zero record length on a corrupt disk.
fn offsets(block: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let next = |&i: &usize| {
        let j = i + u16_at(block, i + 4) as usize;
        (i < j && j < block.len()).then_some(j)
    };
    successors(Some(0), next)
}

fn entry(block: &[u8], i: usize) -> DirEntry {
    let name = &block[i + 8..i + 8 + block[i + 6] as usize];
    DirEntry {
        inode: u32_at(block, i),
        name: String::from_utf8_lossy(name).into(),
    }
}

/// Entries in use; unused ones have inode 0.
pub fn entries(block: &[u8]) -> impl Iterator<Item = DirEntry> + '_ {
    offsets(block)
        .map(|i| entry(block, i))
        .filter(|e| e.inode != 0)
}
