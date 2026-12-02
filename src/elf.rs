//! Just enough ELF to load a static aarch64 executable.

use alloc::vec::Vec;

const MAGIC: &[u8] = b"\x7fELF";
const CLASS_64: usize = 2;
const MACHINE_AARCH64: usize = 183;
const PT_LOAD: usize = 1;

/// A part of the file to place in memory, zero-filled up to `mem_size`.
pub struct Segment {
    pub vaddr: usize,
    pub offset: usize,
    pub file_size: usize,
    pub mem_size: usize,
}

pub struct Elf {
    pub entry: usize,
    pub segments: Vec<Segment>,
}

/// The little-endian field of `n` bytes at `at`.
fn field(b: &[u8], at: usize, n: usize) -> Option<usize> {
    let bytes = b.get(at..at + n)?;
    Some(bytes.iter().rev().fold(0, |v, &x| v << 8 | x as usize))
}

fn segment(header: &[u8]) -> Option<Segment> {
    Some(Segment {
        vaddr: field(header, 16, 8)?,
        offset: field(header, 8, 8)?,
        file_size: field(header, 32, 8)?,
        mem_size: field(header, 40, 8)?,
    })
}

pub fn parse(b: &[u8]) -> Option<Elf> {
    let valid = b.starts_with(MAGIC)
        && field(b, 4, 1)? == CLASS_64
        && field(b, 18, 2)? == MACHINE_AARCH64;
    if !valid {
        return None;
    }
    let (offset, size) = (field(b, 32, 8)?, field(b, 54, 2)?);
    let header = |i| b.get(offset + i * size..);
    let headers: Vec<_> = (0..field(b, 56, 2)?).map(header).collect::<Option<_>>()?;
    let segments = headers
        .into_iter()
        .filter(|h| field(h, 0, 4) == Some(PT_LOAD))
        .map(segment)
        .collect::<Option<_>>()?;
    Some(Elf { entry: field(b, 24, 8)?, segments })
}
