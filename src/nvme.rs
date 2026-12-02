//! NVMe drives: the first namespace of the first controller, through one
//! I/O queue, polled, one command at a time. Transfers go through a page
//! of the driver's own, so callers' buffers need no alignment.

use crate::pci;
use alloc::boxed::Box;
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{Ordering::SeqCst, fence};
use ext2::{Disk, Error, Result, SECTOR_SIZE};

const CLASS: u32 = 0x01_08_02;
const QUEUE_SIZE: usize = 16;
/// The controller's memory page size, as set in CC.
const PAGE: usize = 4096;
const NAMESPACE: u32 = 1;
/// log2 of SECTOR_SIZE, the only block size supported.
const SECTOR_SHIFT: u32 = 9;

const CAPABILITIES: usize = 0x00;
const CONFIGURATION: usize = 0x14;
const STATUS: usize = 0x1c;
const ADMIN_QUEUE_SIZES: usize = 0x24;
const ADMIN_SUBMISSIONS: usize = 0x28;
const ADMIN_COMPLETIONS: usize = 0x30;
const DOORBELLS: usize = 0x1000;

const ENABLE: u32 = 1;
/// 64-byte submission and 16-byte completion entries, as powers of two.
const ENTRY_SIZES: u32 = 6 << 16 | 4 << 20;
const READY: u32 = 1;

const CREATE_SUBMISSIONS: u32 = 0x01;
const CREATE_COMPLETIONS: u32 = 0x05;
const IDENTIFY: u32 = 0x06;
const IDENTIFY_NAMESPACE: u32 = 0;
const WRITE: u32 = 0x01;
const READ: u32 = 0x02;
const PHYSICALLY_CONTIGUOUS: u32 = 1;

type Command = [u32; 16];
type Completion = [u32; 4];

#[repr(C, align(4096))]
struct Page<T>(T);

struct Registers {
    base: usize,
    doorbell_stride: usize,
}

impl Registers {
    fn read32(&self, at: usize) -> u32 {
        unsafe { read_volatile((self.base + at) as *const u32) }
    }

    fn read64(&self, at: usize) -> u64 {
        unsafe { read_volatile((self.base + at) as *const u64) }
    }

    fn write32(&self, at: usize, value: u32) {
        unsafe { write_volatile((self.base + at) as *mut u32, value) }
    }

    fn write64(&self, at: usize, value: u64) {
        unsafe { write_volatile((self.base + at) as *mut u64, value) }
    }

    fn wait(&self, ready: bool) {
        while (self.read32(STATUS) & READY != 0) != ready {}
    }

    fn doorbell(&self, queue: usize, completions: bool) -> usize {
        DOORBELLS + (2 * queue + completions as usize) * self.doorbell_stride
    }
}

fn command(opcode: u32, data: usize, dwords: [u32; 3]) -> Command {
    let mut command = [0; 16];
    command[0] = opcode;
    command[1] = NAMESPACE;
    command[6] = data as u32;
    command[7] = (data >> 32) as u32;
    command[10..13].copy_from_slice(&dwords);
    command
}

struct Queue {
    id: usize,
    submissions: Box<Page<[Command; QUEUE_SIZE]>>,
    completions: Box<Page<[Completion; QUEUE_SIZE]>>,
    tail: usize,
    head: usize,
    /// The phase bit of new completions; it flips each lap.
    phase: u32,
}

impl Queue {
    fn new(id: usize) -> Self {
        Self {
            id,
            submissions: Box::new(Page([[0; 16]; QUEUE_SIZE])),
            completions: Box::new(Page([[0; 4]; QUEUE_SIZE])),
            tail: 0,
            head: 0,
            phase: 1,
        }
    }

    fn submissions_address(&self) -> usize {
        &raw const self.submissions.0 as usize
    }

    fn completions_address(&self) -> usize {
        &raw const self.completions.0 as usize
    }

    /// Submits a command and waits for it to complete.
    fn run(&mut self, registers: &Registers, mut command: Command) -> Result<()> {
        command[0] |= (self.tail as u32) << 16;
        self.submissions.0[self.tail] = command;
        self.tail = (self.tail + 1) % QUEUE_SIZE;
        fence(SeqCst);
        registers.write32(registers.doorbell(self.id, false), self.tail as u32);
        let entry = &raw const self.completions.0[self.head][3];
        let status = loop {
            let status = unsafe { read_volatile(entry) } >> 16;
            if status & 1 == self.phase {
                break status >> 1;
            }
        };
        fence(SeqCst);
        self.head = (self.head + 1) % QUEUE_SIZE;
        if self.head == 0 {
            self.phase ^= 1;
        }
        registers.write32(registers.doorbell(self.id, true), self.head as u32);
        if status == 0 { Ok(()) } else { Err(Error::Io) }
    }
}

pub struct Nvme {
    registers: Registers,
    admin: Queue,
    io: Queue,
    buffer: Box<Page<[u8; PAGE]>>,
}

impl Nvme {
    pub fn find() -> Option<Self> {
        let device = pci::find(CLASS)?;
        device.enable();
        let mut registers = Registers { base: device.bar(0), doorbell_stride: 0 };
        registers.doorbell_stride = 4 << (registers.read64(CAPABILITIES) >> 32 & 0xf);
        registers.write32(CONFIGURATION, 0);
        registers.wait(false);
        let admin = Queue::new(0);
        let sizes = (QUEUE_SIZE as u32 - 1) << 16 | (QUEUE_SIZE as u32 - 1);
        registers.write32(ADMIN_QUEUE_SIZES, sizes);
        registers.write64(ADMIN_SUBMISSIONS, admin.submissions_address() as u64);
        registers.write64(ADMIN_COMPLETIONS, admin.completions_address() as u64);
        registers.write32(CONFIGURATION, ENABLE | ENTRY_SIZES);
        registers.wait(true);
        let buffer = Box::new(Page([0; PAGE]));
        let mut nvme = Self { registers, admin, io: Queue::new(1), buffer };
        nvme.create_io_queue().ok()?;
        (nvme.sector_shift().ok()? == SECTOR_SHIFT).then_some(nvme)
    }

    fn admin(&mut self, opcode: u32, data: usize, dwords: [u32; 3]) -> Result<()> {
        self.admin.run(&self.registers, command(opcode, data, dwords))
    }

    fn create_io_queue(&mut self) -> Result<()> {
        let (id, size) = (self.io.id as u32, (QUEUE_SIZE as u32 - 1) << 16);
        let completions = self.io.completions_address();
        self.admin(CREATE_COMPLETIONS, completions, [size | id, PHYSICALLY_CONTIGUOUS, 0])?;
        let submissions = self.io.submissions_address();
        let completion_queue = id << 16;
        self.admin(
            CREATE_SUBMISSIONS,
            submissions,
            [size | id, completion_queue | PHYSICALLY_CONTIGUOUS, 0],
        )
    }

    fn buffer_address(&self) -> usize {
        &raw const self.buffer.0 as usize
    }

    /// log2 of the namespace's block size, from its current LBA format.
    fn sector_shift(&mut self) -> Result<u32> {
        self.admin(IDENTIFY, self.buffer_address(), [IDENTIFY_NAMESPACE, 0, 0])?;
        let format = (self.buffer.0[26] & 0xf) as usize;
        Ok(self.buffer.0[128 + 4 * format + 2] as u32)
    }

    /// Moves `len` bytes between the buffer and the disk at `sector`.
    fn transfer(&mut self, opcode: u32, sector: u64, len: usize) -> Result<()> {
        let blocks = (len / SECTOR_SIZE) as u32 - 1;
        let dwords = [sector as u32, (sector >> 32) as u32, blocks];
        let command = command(opcode, self.buffer_address(), dwords);
        self.io.run(&self.registers, command)
    }
}

const SECTORS_PER_PAGE: u64 = (PAGE / SECTOR_SIZE) as u64;

impl Disk for Nvme {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> Result<()> {
        for (i, chunk) in buf.chunks_mut(PAGE).enumerate() {
            self.transfer(READ, sector + i as u64 * SECTORS_PER_PAGE, chunk.len())?;
            chunk.copy_from_slice(&self.buffer.0[..chunk.len()]);
        }
        Ok(())
    }

    fn write(&mut self, sector: u64, buf: &[u8]) -> Result<()> {
        for (i, chunk) in buf.chunks(PAGE).enumerate() {
            self.buffer.0[..chunk.len()].copy_from_slice(chunk);
            self.transfer(WRITE, sector + i as u64 * SECTORS_PER_PAGE, chunk.len())?;
        }
        Ok(())
    }
}
