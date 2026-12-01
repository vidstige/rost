//! virtio-blk over virtio-mmio version 2, as found on QEMU virt.
//! Polled, one request at a time.

use alloc::boxed::Box;
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{Ordering::SeqCst, fence};
use ext2::{Disk, Error, Result};

const MMIO_BASE: usize = 0x0a00_0000;
const MMIO_STRIDE: usize = 0x200;
const MMIO_SLOTS: usize = 32;
/// A request uses three descriptors: header, data and status.
const QUEUE_SIZE: usize = 4;

const MAGIC: u32 = 0x7472_6976;
const DEVICE_BLOCK: u32 = 2;

const REG_MAGIC: usize = 0x000;
const REG_VERSION: usize = 0x004;
const REG_DEVICE_ID: usize = 0x008;
const REG_DRIVER_FEATURES: usize = 0x020;
const REG_DRIVER_FEATURES_SEL: usize = 0x024;
const REG_QUEUE_SEL: usize = 0x030;
const REG_QUEUE_NUM_MAX: usize = 0x034;
const REG_QUEUE_NUM: usize = 0x038;
const REG_QUEUE_READY: usize = 0x044;
const REG_QUEUE_NOTIFY: usize = 0x050;
const REG_STATUS: usize = 0x070;
const REG_QUEUE_DESC: usize = 0x080;
const REG_QUEUE_DRIVER: usize = 0x090;
const REG_QUEUE_DEVICE: usize = 0x0a0;

const STATUS_ACKNOWLEDGE: u32 = 1;
const STATUS_DRIVER: u32 = 2;
const STATUS_DRIVER_OK: u32 = 4;
const STATUS_FEATURES_OK: u32 = 8;
/// VIRTIO_F_VERSION_1 is bit 32, i.e. bit 0 of the second feature word.
const FEATURE_VERSION_1: u32 = 1;

const DESC_NEXT: u16 = 1;
const DESC_WRITE: u16 = 2;

const REQUEST_IN: u32 = 0;
const REQUEST_OUT: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Desc {
    addr: u64,
    len: u32,
    flags: u16,
    next: u16,
}

#[repr(C)]
#[derive(Default)]
struct Avail {
    flags: u16,
    idx: u16,
    ring: [u16; QUEUE_SIZE],
}

#[repr(C)]
#[derive(Default)]
struct Used {
    flags: u16,
    idx: u16,
    ring: [[u32; 2]; QUEUE_SIZE],
}

#[repr(C)]
#[derive(Default)]
struct Header {
    kind: u32,
    reserved: u32,
    sector: u64,
}

/// Everything the device reads or writes, kept in one allocation.
#[repr(C, align(16))]
#[derive(Default)]
struct Queue {
    desc: [Desc; QUEUE_SIZE],
    avail: Avail,
    used: Used,
    header: Header,
    status: u8,
}

pub struct VirtioBlk {
    base: usize,
    queue: Box<Queue>,
}

fn read_reg(base: usize, reg: usize) -> u32 {
    unsafe { read_volatile((base + reg) as *const u32) }
}

fn write_reg(base: usize, reg: usize, value: u32) {
    unsafe { write_volatile((base + reg) as *mut u32, value) }
}

fn write_addr(base: usize, reg: usize, addr: usize) {
    write_reg(base, reg, addr as u32);
    write_reg(base, reg + 4, (addr >> 32) as u32);
}

fn is_block_device(base: usize) -> bool {
    read_reg(base, REG_MAGIC) == MAGIC
        && read_reg(base, REG_DEVICE_ID) == DEVICE_BLOCK
}

impl VirtioBlk {
    pub fn find() -> Option<Self> {
        (0..MMIO_SLOTS)
            .map(|i| MMIO_BASE + i * MMIO_STRIDE)
            .find(|&base| is_block_device(base))
            .map(Self::init)
    }

    fn init(base: usize) -> Self {
        assert_eq!(read_reg(base, REG_VERSION), 2, "legacy virtio-mmio");
        write_reg(base, REG_STATUS, 0);
        let mut status = STATUS_ACKNOWLEDGE | STATUS_DRIVER;
        write_reg(base, REG_STATUS, status);
        write_reg(base, REG_DRIVER_FEATURES_SEL, 1);
        write_reg(base, REG_DRIVER_FEATURES, FEATURE_VERSION_1);
        status |= STATUS_FEATURES_OK;
        write_reg(base, REG_STATUS, status);
        assert!(read_reg(base, REG_STATUS) & STATUS_FEATURES_OK != 0);

        let queue = Box::<Queue>::default();
        write_reg(base, REG_QUEUE_SEL, 0);
        assert!(read_reg(base, REG_QUEUE_NUM_MAX) as usize >= QUEUE_SIZE);
        write_reg(base, REG_QUEUE_NUM, QUEUE_SIZE as u32);
        write_addr(base, REG_QUEUE_DESC, &raw const queue.desc as usize);
        write_addr(base, REG_QUEUE_DRIVER, &raw const queue.avail as usize);
        write_addr(base, REG_QUEUE_DEVICE, &raw const queue.used as usize);
        write_reg(base, REG_QUEUE_READY, 1);
        write_reg(base, REG_STATUS, status | STATUS_DRIVER_OK);
        Self { base, queue }
    }

    fn request(&mut self, kind: u32, sector: u64, addr: usize, len: usize) -> Result<()> {
        let q = &mut *self.queue;
        q.header = Header { kind, reserved: 0, sector };
        q.status = 0xff;
        let data_flags = match kind {
            REQUEST_IN => DESC_NEXT | DESC_WRITE,
            _ => DESC_NEXT,
        };
        q.desc[0] = Desc {
            addr: &raw const q.header as u64,
            len: size_of::<Header>() as u32,
            flags: DESC_NEXT,
            next: 1,
        };
        q.desc[1] = Desc { addr: addr as u64, len: len as u32, flags: data_flags, next: 2 };
        q.desc[2] = Desc { addr: &raw const q.status as u64, len: 1, flags: DESC_WRITE, next: 0 };
        q.avail.ring[q.avail.idx as usize % QUEUE_SIZE] = 0;
        fence(SeqCst);
        q.avail.idx = q.avail.idx.wrapping_add(1);
        fence(SeqCst);
        write_reg(self.base, REG_QUEUE_NOTIFY, 0);
        while unsafe { read_volatile(&raw const q.used.idx) } != q.avail.idx {}
        fence(SeqCst);
        match unsafe { read_volatile(&raw const q.status) } {
            0 => Ok(()),
            _ => Err(Error::Io),
        }
    }
}

impl Disk for VirtioBlk {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> Result<()> {
        self.request(REQUEST_IN, sector, buf.as_mut_ptr() as usize, buf.len())
    }

    fn write(&mut self, sector: u64, buf: &[u8]) -> Result<()> {
        self.request(REQUEST_OUT, sector, buf.as_ptr() as usize, buf.len())
    }
}
