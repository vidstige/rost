//! Claiming and releasing blocks and inodes in the group bitmaps. Free
//! counts are kept in memory until `flush`.

use super::{BlockNr, Fs, read_group_table};
use crate::disk::Disk;
use crate::group::DESC_SIZE;
use crate::inode::Ino;
use crate::superblock;
use crate::{Error, Result};

fn is_set(map: &[u8], bit: u32) -> bool {
    map[bit as usize / 8] & 1 << (bit % 8) != 0
}

impl<D: Disk> Fs<D> {
    /// Sets the first clear bit among the first `bits` of a bitmap block.
    fn claim_bit(&mut self, bitmap: BlockNr, bits: u32) -> Result<u32> {
        let mut map = self.read_block(bitmap)?;
        let bit = (0..bits).find(|&i| !is_set(&map, i));
        let bit = bit.ok_or(Error::Corrupt)?;
        map[bit as usize / 8] |= 1 << (bit % 8);
        self.write_block(bitmap, &map)?;
        Ok(bit)
    }

    pub(super) fn alloc_block(&mut self) -> Result<BlockNr> {
        let g = self.groups.iter().position(|g| g.free_blocks > 0);
        let g = g.ok_or(Error::NoSpace)?;
        let per_group = self.sb.blocks_per_group;
        let bit = self.claim_bit(self.groups[g].block_bitmap, per_group)?;
        self.groups[g].free_blocks -= 1;
        self.sb.free_blocks -= 1;
        Ok(self.sb.first_data_block + g as u32 * per_group + bit)
    }

    pub(super) fn alloc_inode(&mut self) -> Result<Ino> {
        let g = self.groups.iter().position(|g| g.free_inodes > 0);
        let g = g.ok_or(Error::NoSpace)?;
        let per_group = self.sb.inodes_per_group;
        let bit = self.claim_bit(self.groups[g].inode_bitmap, per_group)?;
        self.groups[g].free_inodes -= 1;
        self.sb.free_inodes -= 1;
        Ok(g as u32 * per_group + bit + 1)
    }

    pub(super) fn free_block(&mut self, b: BlockNr) -> Result<()> {
        let n = b - self.sb.first_data_block;
        let g = (n / self.sb.blocks_per_group) as usize;
        let bit = n % self.sb.blocks_per_group;
        let bitmap = self.groups[g].block_bitmap;
        let mut map = self.read_block(bitmap)?;
        map[bit as usize / 8] &= !(1 << (bit % 8));
        self.write_block(bitmap, &map)?;
        self.groups[g].free_blocks += 1;
        self.sb.free_blocks += 1;
        Ok(())
    }

    /// Writes the free counts to the superblock and group descriptors.
    pub(super) fn flush(&mut self) -> Result<()> {
        let mut raw = [0; superblock::SIZE];
        self.disk.read(superblock::SECTOR, &mut raw)?;
        self.sb.encode_counts(&mut raw);
        self.disk.write(superblock::SECTOR, &raw)?;

        let mut table = read_group_table(&mut self.disk, &self.sb)?;
        for (group, b) in self.groups.iter().zip(table.chunks_mut(DESC_SIZE)) {
            group.encode(b);
        }
        let (start, _) = self.sb.group_table();
        self.disk.write(self.sb.sector(start), &table)
    }
}
