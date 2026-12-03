//! Just enough ELF to load a static position-independent executable: its
//! segments, and the relative relocations that place it at a base.

use crate::arch::{ELF_MACHINE, RELATIVE_RELOCATION};
use alloc::vec::Vec;

const MAGIC: &[u8] = b"\x7fELF";
const CLASS_64: usize = 2;
const POSITION_INDEPENDENT: usize = 3;
const PT_LOAD: usize = 1;
const PT_DYNAMIC: usize = 2;
const DT_RELA: usize = 7;
const DT_RELASZ: usize = 8;
const DYNAMIC_ENTRY_SIZE: usize = 16;
const RELA_SIZE: usize = 24;

/// A part of the file to place in memory, zero-filled up to `mem_size`.
/// Addresses are relative to where the image is placed.
pub struct Segment {
    pub vaddr: usize,
    pub offset: usize,
    pub file_size: usize,
    pub mem_size: usize,
}

/// Where the base address plus `addend` is stored, at `offset`.
pub type Relocation = (usize, usize);

pub struct Elf {
    pub entry: usize,
    pub segments: Vec<Segment>,
    pub relocations: Vec<Relocation>,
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

/// Where the image's `vaddr` comes from in the file.
fn file_offset(segments: &[Segment], vaddr: usize) -> Option<usize> {
    let s = segments.iter().find(|s| (s.vaddr..s.vaddr + s.file_size).contains(&vaddr))?;
    Some(s.offset + vaddr - s.vaddr)
}

fn relocation(entry: &[u8], segments: &[Segment]) -> Option<Relocation> {
    let offset = field(entry, 0, 8)?;
    let inside = segments.iter().any(|s| offset + 8 <= s.vaddr + s.mem_size && s.vaddr <= offset);
    let relative = field(entry, 8, 4)? == RELATIVE_RELOCATION;
    (inside && relative).then_some((offset, field(entry, 16, 8)?))
}

/// The relocations the dynamic segment lists, all of which must be
/// relative.
fn relocations(b: &[u8], dynamic: &[u8], segments: &[Segment]) -> Option<Vec<Relocation>> {
    let (offset, size) = (field(dynamic, 8, 8)?, field(dynamic, 32, 8)?);
    let entries = b.get(offset..offset + size)?.chunks(DYNAMIC_ENTRY_SIZE);
    let tag = |tag| entries.clone().find(|e| field(e, 0, 8) == Some(tag));
    let (Some(table), Some(size)) = (tag(DT_RELA), tag(DT_RELASZ)) else {
        return Some(Vec::new());
    };
    let start = file_offset(segments, field(table, 8, 8)?)?;
    let table = b.get(start..start + field(size, 8, 8)?)?;
    table.chunks(RELA_SIZE).map(|e| relocation(e, segments)).collect()
}

pub fn parse(b: &[u8]) -> Option<Elf> {
    let valid = b.starts_with(MAGIC)
        && field(b, 4, 1)? == CLASS_64
        && field(b, 16, 2)? == POSITION_INDEPENDENT
        && field(b, 18, 2)? == ELF_MACHINE;
    if !valid {
        return None;
    }
    let (offset, size) = (field(b, 32, 8)?, field(b, 54, 2)?);
    let header = |i| b.get(offset + i * size..);
    let headers: Vec<_> = (0..field(b, 56, 2)?).map(header).collect::<Option<_>>()?;
    let of_type = |t| headers.iter().filter(move |h| field(h, 0, 4) == Some(t));
    let segments: Vec<_> = of_type(PT_LOAD).map(|h| segment(h)).collect::<Option<_>>()?;
    let relocations = match of_type(PT_DYNAMIC).next() {
        Some(dynamic) => relocations(b, dynamic, &segments)?,
        None => Vec::new(),
    };
    Some(Elf { entry: field(b, 24, 8)?, segments, relocations })
}
