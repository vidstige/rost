//! Directory blocks: a chain of variable-length entries.

use crate::bytes::{put_u16, put_u32, u16_at, u32_at};
use crate::inode::Ino;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::iter::successors;

pub const MAX_NAME: usize = 255;
pub const TYPE_FILE: u8 = 1;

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

fn record_len(name_len: usize) -> usize {
    (8 + name_len).next_multiple_of(4)
}

/// Bytes of the record at `i` taken by its entry; the rest is free.
fn used_len(block: &[u8], i: usize) -> usize {
    match u32_at(block, i) {
        0 => 0,
        _ => record_len(block[i + 6] as usize),
    }
}

/// Adds an entry in the first gap large enough, if there is one.
pub fn insert(block: &mut [u8], ino: Ino, name: &str, file_type: u8) -> bool {
    let need = record_len(name.len());
    let rec_len = |block: &[u8], i: usize| u16_at(block, i + 4) as usize;
    let gap = offsets(block)
        .map(|i| (i, used_len(block, i)))
        .find(|&(i, used)| rec_len(block, i) - used >= need);
    let Some((i, used)) = gap else {
        return false;
    };
    let at = i + used;
    let rest = rec_len(block, i) - used;
    if used > 0 {
        put_u16(block, i + 4, used as u16);
    }
    put_u32(block, at, ino);
    put_u16(block, at + 4, rest as u16);
    block[at + 6] = name.len() as u8;
    block[at + 7] = file_type;
    block[at + 8..at + 8 + name.len()].copy_from_slice(name.as_bytes());
    true
}

/// A fresh directory block holding a single entry.
pub fn block_with(size: usize, ino: Ino, name: &str, file_type: u8) -> Vec<u8> {
    let mut block = vec![0; size];
    put_u16(&mut block, 4, size as u16);
    insert(&mut block, ino, name, file_type);
    block
}
