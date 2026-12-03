//! A mounted ext2 file system: path lookup and reading files.

mod bitmap;
mod write;

use crate::bytes::u32_at;
use crate::dir::{self, DirEntry};
use crate::disk::Disk;
use crate::group::{DESC_SIZE, Group};
use crate::inode::{DIRECT, Ino, Inode, ROOT};
use crate::superblock::{self, Superblock};
use crate::{Error, Result};
use alloc::vec;
use alloc::vec::Vec;

pub type BlockNr = u32;

/// Indirection levels of the block tree hanging off each inode pointer.
const MAX_LEVEL: u32 = 3;

/// The group descriptor table, padded to whole blocks.
fn read_group_table<D: Disk>(disk: &mut D, sb: &Superblock) -> Result<Vec<u8>> {
    let (start, len) = sb.group_table();
    let mut table = vec![0; len.next_multiple_of(sb.block_size)];
    disk.read(sb.sector(start), &mut table)?;
    Ok(table)
}

pub struct Fs<D: Disk> {
    disk: D,
    sb: Superblock,
    groups: Vec<Group>,
}

impl<D: Disk> Fs<D> {
    pub fn mount(mut disk: D) -> Result<Self> {
        let mut raw = [0; superblock::SIZE];
        disk.read(superblock::SECTOR, &mut raw)?;
        let sb = Superblock::parse(&raw)?;
        let table = read_group_table(&mut disk, &sb)?;
        let count = sb.group_count();
        let groups = table.chunks(DESC_SIZE).take(count).map(Group::parse);
        Ok(Self { groups: groups.collect(), disk, sb })
    }

    fn read_block(&mut self, n: BlockNr) -> Result<Vec<u8>> {
        let mut block = vec![0; self.sb.block_size];
        self.disk.read(self.sb.sector(n), &mut block)?;
        Ok(block)
    }

    fn write_block(&mut self, n: BlockNr, block: &[u8]) -> Result<()> {
        self.disk.write(self.sb.sector(n), block)
    }

    /// The block holding an inode, and the inode's offset in it.
    fn inode_slot(&self, ino: Ino) -> (BlockNr, usize) {
        let i = (ino - 1) as usize;
        let per_group = self.sb.inodes_per_group as usize;
        let table = self.groups[i / per_group].inode_table;
        let byte = i % per_group * self.sb.inode_size;
        let bs = self.sb.block_size;
        (table + (byte / bs) as BlockNr, byte % bs)
    }

    fn read_inode(&mut self, ino: Ino) -> Result<Inode> {
        let (n, at) = self.inode_slot(ino);
        Ok(Inode::parse(&self.read_block(n)?[at..]))
    }

    fn pointers_per_block(&self) -> u64 {
        (self.sb.block_size / 4) as u64
    }

    /// Where logical block `n` of a file hangs: the inode pointer to
    /// start from, the indirection levels below it and the index within.
    fn locate(&self, n: u64) -> Result<(usize, u32, u64)> {
        let Some(mut n) = n.checked_sub(DIRECT as u64) else {
            return Ok((n as usize, 0, 0));
        };
        for level in 1..=MAX_LEVEL {
            let span = self.pointers_per_block().pow(level);
            if n < span {
                return Ok((DIRECT - 1 + level as usize, level, n));
            }
            n -= span;
        }
        Err(Error::Corrupt)
    }

    /// The physical block behind logical block `n`, or 0 for a hole.
    fn block_of(&mut self, inode: &Inode, n: u64) -> Result<BlockNr> {
        let (slot, level, index) = self.locate(n)?;
        let per = self.pointers_per_block();
        (0..level).rev().try_fold(inode.block[slot], |b, l| {
            if b == 0 {
                return Ok(0);
            }
            let at = 4 * (index / per.pow(l) % per) as usize;
            Ok(u32_at(&self.read_block(b)?, at))
        })
    }

    fn file_block(&mut self, inode: &Inode, n: u64) -> Result<Vec<u8>> {
        match self.block_of(inode, n)? {
            0 => Ok(vec![0; self.sb.block_size]),
            b => self.read_block(b),
        }
    }

    fn read_data(&mut self, inode: &Inode) -> Result<Vec<u8>> {
        let count = inode.size.div_ceil(self.sb.block_size as u64);
        let blocks = (0..count)
            .map(|n| self.file_block(inode, n))
            .collect::<Result<Vec<_>>>()?;
        let mut data = blocks.concat();
        data.truncate(inode.size as usize);
        Ok(data)
    }

    fn entries(&mut self, dir: Ino) -> Result<Vec<DirEntry>> {
        let inode = self.read_inode(dir)?;
        if !inode.is_dir() {
            return Err(Error::NotDir);
        }
        let data = self.read_data(&inode)?;
        let blocks = data.chunks(self.sb.block_size);
        Ok(blocks.flat_map(dir::entries).collect())
    }

    fn find(&mut self, dir: Ino, name: &str) -> Result<Ino> {
        let entries = self.entries(dir)?;
        let entry = entries.into_iter().find(|e| e.name == name);
        entry.map(|e| e.inode).ok_or(Error::NotFound)
    }

    pub fn lookup(&mut self, path: &str) -> Result<Ino> {
        let mut names = path.split('/').filter(|s| !s.is_empty());
        names.try_fold(ROOT, |dir, name| self.find(dir, name))
    }

    pub fn is_dir(&mut self, path: &str) -> Result<bool> {
        let ino = self.lookup(path)?;
        Ok(self.read_inode(ino)?.is_dir())
    }

    pub fn read_dir(&mut self, path: &str) -> Result<Vec<DirEntry>> {
        let dir = self.lookup(path)?;
        self.entries(dir)
    }

    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        let ino = self.lookup(path)?;
        let inode = self.read_inode(ino)?;
        if inode.is_dir() {
            return Err(Error::IsDir);
        }
        self.read_data(&inode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fixture, pattern};

    fn names(fs: &mut Fs<Vec<u8>>, path: &str) -> Vec<String> {
        let mut names: Vec<_> =
            fs.read_dir(path).unwrap().into_iter().map(|e| e.name).collect();
        names.sort();
        names
    }

    #[test]
    fn reads_small_file() {
        assert_eq!(fixture().read("/hello.txt").unwrap(), b"hello from ext2\n");
    }

    #[test]
    fn reads_file_through_double_indirect_blocks() {
        let data = fixture().read("/docs/big.bin").unwrap();
        assert_eq!(data, pattern(300 * 1024));
    }

    #[test]
    fn root_lists_files_and_dot_entries() {
        let expected = [".", "..", "docs", "hello.txt", "lost+found"];
        assert_eq!(names(&mut fixture(), "/"), expected);
    }

    #[test]
    fn dot_dot_of_subdirectory_is_root() {
        assert_eq!(fixture().lookup("/docs/..").unwrap(), ROOT);
    }

    #[test]
    fn is_dir_tells_directories_from_files() {
        let mut fs = fixture();
        assert_eq!(fs.is_dir("/docs"), Ok(true));
        assert_eq!(fs.is_dir("/hello.txt"), Ok(false));
        assert_eq!(fs.is_dir("/nope"), Err(Error::NotFound));
    }

    #[test]
    fn missing_file_is_not_found() {
        assert_eq!(fixture().read("/nope"), Err(Error::NotFound));
    }

    #[test]
    fn file_in_middle_of_path_is_not_a_directory() {
        assert_eq!(fixture().lookup("/hello.txt/x"), Err(Error::NotDir));
    }

    #[test]
    fn reading_a_directory_is_an_error() {
        assert_eq!(fixture().read("/docs"), Err(Error::IsDir));
    }

    #[test]
    fn disk_without_magic_is_rejected() {
        let mounted = Fs::mount(vec![0u8; 4096]);
        assert!(matches!(mounted, Err(Error::BadMagic)));
    }
}
