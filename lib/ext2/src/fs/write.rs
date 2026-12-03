//! Writing files: their block trees and their directory entries.

use super::{BlockNr, Fs};
use crate::bytes::{put_u32, u32_at};
use crate::dir::{self, MAX_NAME, TYPE_FILE};
use crate::disk::{Disk, SECTOR_SIZE};
use crate::inode::{DIRECT, Ino, Inode, POINTERS};
use crate::{Error, Result};
use alloc::vec;

impl<D: Disk> Fs<D> {
    fn sectors_per_block(&self) -> u32 {
        (self.sb.block_size / SECTOR_SIZE) as u32
    }

    fn patch_inode(&mut self, ino: Ino, f: impl FnOnce(&mut [u8])) -> Result<()> {
        let (n, at) = self.inode_slot(ino);
        let mut block = self.read_block(n)?;
        f(&mut block[at..at + self.sb.inode_size]);
        self.write_block(n, &block)
    }

    fn write_inode(&mut self, ino: Ino, inode: &Inode) -> Result<()> {
        self.patch_inode(ino, |raw| inode.encode(raw))
    }

    /// Allocates a block for the file and writes `data` to it. The block
    /// is not yet part of the file.
    fn add_block(&mut self, inode: &mut Inode, data: &[u8]) -> Result<BlockNr> {
        let b = self.alloc_block()?;
        let mut block = vec![0; self.sb.block_size];
        block[..data.len()].copy_from_slice(data);
        self.write_block(b, &block)?;
        inode.sectors += self.sectors_per_block();
        Ok(b)
    }

    /// Points logical block `n` of the file at `b`, adding indirect
    /// blocks on the way as needed.
    fn map_block(&mut self, inode: &mut Inode, n: u64, b: BlockNr) -> Result<()> {
        let (slot, level, index) = self.locate(n)?;
        if level == 0 {
            inode.block[slot] = b;
            return Ok(());
        }
        if inode.block[slot] == 0 {
            inode.block[slot] = self.add_block(inode, &[])?;
        }
        let per = self.pointers_per_block();
        let mut table = inode.block[slot];
        for l in (0..level).rev() {
            let at = 4 * (index / per.pow(l) % per) as usize;
            let mut pointers = self.read_block(table)?;
            let child = match (l, u32_at(&pointers, at)) {
                (0, _) => b,
                (_, 0) => self.add_block(inode, &[])?,
                (_, child) => {
                    table = child;
                    continue;
                }
            };
            put_u32(&mut pointers, at, child);
            self.write_block(table, &pointers)?;
            table = child;
        }
        Ok(())
    }

    fn append_block(&mut self, inode: &mut Inode, n: u64, data: &[u8]) -> Result<()> {
        let b = self.add_block(inode, data)?;
        self.map_block(inode, n, b)
    }

    fn free_tree(&mut self, b: BlockNr, level: u32) -> Result<()> {
        if b == 0 {
            return Ok(());
        }
        if level > 0 {
            let pointers = self.read_block(b)?;
            for i in 0..self.pointers_per_block() as usize {
                self.free_tree(u32_at(&pointers, 4 * i), level - 1)?;
            }
        }
        self.free_block(b)
    }

    fn truncate(&mut self, inode: &mut Inode) -> Result<()> {
        for (i, b) in inode.block.into_iter().enumerate() {
            self.free_tree(b, i.saturating_sub(DIRECT - 1) as u32)?;
        }
        inode.block = [0; POINTERS];
        inode.sectors = 0;
        inode.size = 0;
        Ok(())
    }

    fn file_type(&self) -> u8 {
        if self.sb.filetype { TYPE_FILE } else { 0 }
    }

    fn link(&mut self, dir: Ino, name: &str, ino: Ino) -> Result<()> {
        let mut inode = self.read_inode(dir)?;
        let file_type = self.file_type();
        let bs = self.sb.block_size;
        let count = inode.size.div_ceil(bs as u64);
        for n in 0..count {
            let b = self.block_of(&inode, n)?;
            let mut block = self.read_block(b)?;
            if dir::insert(&mut block, ino, name, file_type) {
                return self.write_block(b, &block);
            }
        }
        let block = dir::block_with(bs, ino, name, file_type);
        self.append_block(&mut inode, count, &block)?;
        inode.size += bs as u64;
        self.write_inode(dir, &inode)
    }

    fn create(&mut self, dir: Ino, name: &str) -> Result<Ino> {
        let ino = self.alloc_inode()?;
        self.patch_inode(ino, |raw| {
            raw.fill(0);
            Inode::file().encode(raw);
        })?;
        self.link(dir, name, ino)?;
        Ok(ino)
    }

    /// Creates or replaces the file at `path`. When the disk fills up,
    /// the file keeps what fit and the error is returned.
    pub fn write(&mut self, path: &str, data: &[u8]) -> Result<()> {
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        if name.is_empty() || name.len() > MAX_NAME {
            return Err(Error::InvalidName);
        }
        let dir = self.lookup(parent)?;
        let ino = match self.find(dir, name) {
            Err(Error::NotFound) => self.create(dir, name)?,
            found => found?,
        };
        let mut inode = self.read_inode(ino)?;
        if inode.is_dir() {
            return Err(Error::IsDir);
        }
        self.truncate(&mut inode)?;
        let mut result = Ok(());
        for (n, chunk) in data.chunks(self.sb.block_size).enumerate() {
            result = self.append_block(&mut inode, n as u64, chunk);
            if result.is_err() {
                break;
            }
            inode.size += chunk.len() as u64;
        }
        self.write_inode(ino, &inode)?;
        self.flush()?;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fixture, pattern};
    use alloc::format;

    fn remount(fs: Fs<Vec<u8>>) -> Fs<Vec<u8>> {
        Fs::mount(fs.disk).unwrap()
    }

    #[test]
    fn written_file_reads_back_after_remount() {
        let mut fs = fixture();
        let data = pattern(290 * 1024);
        fs.write("/docs/copy.bin", &data).unwrap();
        assert_eq!(remount(fs).read("/docs/copy.bin").unwrap(), data);
    }

    #[test]
    fn writing_new_file_leaves_others_intact() {
        let mut fs = fixture();
        fs.write("/docs/copy.bin", &[7; 100 * 1024]).unwrap();
        let big = fs.read("/docs/big.bin").unwrap();
        assert_eq!(big, pattern(300 * 1024));
    }

    #[test]
    fn overwriting_replaces_contents() {
        let mut fs = fixture();
        fs.write("/hello.txt", b"bye").unwrap();
        assert_eq!(fs.read("/hello.txt").unwrap(), b"bye");
    }

    #[test]
    fn emptying_a_file_returns_all_its_blocks() {
        let mut fs = fixture();
        let free = fs.sb.free_blocks;
        fs.write("/big", &pattern(400 * 1024)).unwrap();
        assert!(fs.sb.free_blocks < free - 400);
        fs.write("/big", b"").unwrap();
        assert_eq!(fs.sb.free_blocks, free);
    }

    #[test]
    fn group_free_counts_sum_to_superblock_after_remount() {
        let mut fs = fixture();
        fs.write("/a", &pattern(50 * 1024)).unwrap();
        let fs = remount(fs);
        let blocks: u32 = fs.groups.iter().map(|g| g.free_blocks as u32).sum();
        let inodes: u32 = fs.groups.iter().map(|g| g.free_inodes as u32).sum();
        assert_eq!((blocks, inodes), (fs.sb.free_blocks, fs.sb.free_inodes));
    }

    #[test]
    fn directory_grows_when_its_blocks_fill_up() {
        let mut fs = fixture();
        let names: Vec<_> = (0..100).map(|i| format!("file-{i:04}-with-a-long-name")).collect();
        for name in &names {
            fs.write(&format!("/docs/{name}"), name.as_bytes()).unwrap();
        }
        let docs = fs.lookup("/docs").unwrap();
        assert!(fs.read_inode(docs).unwrap().size > fs.sb.block_size as u64);
        for name in &names {
            assert_eq!(fs.read(&format!("/docs/{name}")).unwrap(), name.as_bytes());
        }
    }

    #[test]
    fn full_disk_keeps_what_fit() {
        let mut fs = fixture();
        let data = pattern(2 * 1024 * 1024);
        assert_eq!(fs.write("/huge", &data), Err(Error::NoSpace));
        let kept = fs.read("/huge").unwrap();
        assert!(!kept.is_empty() && data.starts_with(&kept));
        assert_eq!(fs.sb.free_blocks, 0);
    }

    #[test]
    fn writing_a_directory_is_an_error() {
        assert_eq!(fixture().write("/docs", b""), Err(Error::IsDir));
    }

    #[test]
    fn path_ending_in_slash_is_an_invalid_name() {
        assert_eq!(fixture().write("/docs/", b""), Err(Error::InvalidName));
    }
}
