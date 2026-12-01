//! Reads and writes ext2 file systems from a sector-addressed disk. No I/O of its own.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod bytes;
mod dir;
mod disk;
mod fs;
mod group;
mod inode;
mod superblock;
#[cfg(test)]
mod testing;

pub use dir::DirEntry;
pub use disk::{Disk, SECTOR_SIZE};
pub use fs::Fs;
pub use inode::Ino;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Io,
    BadMagic,
    Unsupported,
    NotFound,
    NotDir,
    IsDir,
    Corrupt,
    NoSpace,
    InvalidName,
}

pub type Result<T> = core::result::Result<T, Error>;
