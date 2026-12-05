//! SATA disks behind an AHCI controller: the first disk on the first
//! controller, through command slot 0, polled, one command at a time.
//! Transfers go through a page of the driver's own, so callers' buffers
//! need no alignment.

use crate::drivers::{dma::Page, mmio::Mmio, pci};
use crate::println;
use alloc::boxed::Box;
use core::sync::atomic::{Ordering::SeqCst, fence};
use ext2::{Disk, Error, Result, SECTOR_SIZE};

const CLASS: u32 = 0x01_06_01;
const REGISTERS_BAR: u8 = 5;
const PAGE: usize = 4096;

const GLOBAL_CONTROL: usize = 0x04;
const PORTS_IMPLEMENTED: usize = 0x0c;
const PORTS: usize = 0x100;
const PORT_SIZE: usize = 0x80;
const AHCI_ENABLE: u32 = 1 << 31;

const COMMAND_LIST: usize = 0x00;
const RECEIVED_FIS: usize = 0x08;
const INTERRUPT_STATUS: usize = 0x10;
const COMMAND: usize = 0x18;
const TASK_FILE: usize = 0x20;
const SIGNATURE: usize = 0x24;
const SATA_STATUS: usize = 0x28;
const SATA_ERROR: usize = 0x30;
const COMMAND_ISSUE: usize = 0x38;

const START: u32 = 1 << 0;
const FIS_RECEIVE: u32 = 1 << 4;
const FIS_RUNNING: u32 = 1 << 14;
const LIST_RUNNING: u32 = 1 << 15;
const TASK_FILE_ERROR: u32 = 1 << 30;
const ERROR: u32 = 1 << 0;
const DATA_REQUEST: u32 = 1 << 3;
const BUSY: u32 = 1 << 7;
/// A device present and talking to the controller, in SATA_STATUS.
const LINK_UP: u32 = 3;
const DISK: u32 = 0x0000_0101;

const REGISTER_FIS: u8 = 0x27;
/// The FIS carries a command, not a control register update.
const COMMAND_FIS: u8 = 1 << 7;
const LBA_MODE: u8 = 1 << 6;
const READ_DMA_EXT: u8 = 0x25;
const WRITE_DMA_EXT: u8 = 0x35;
const FIS_DWORDS: u32 = 5;
const WRITE_HEADER: u32 = 1 << 6;

type Header = [u32; 8];

#[repr(C)]
struct Table {
    /// The command FIS, then room for an ATAPI command and reserved
    /// bytes, up to the table of memory regions at 0x80.
    fis: [u8; 0x80],
    /// The one memory region of a transfer.
    region: [u32; 4],
}

/// What the controller reads and writes itself. Being page aligned puts
/// each part on the alignment the controller needs: 1 KiB, 256 and 128
/// bytes.
#[repr(C)]
struct Memory {
    headers: [Header; 32],
    received: [u8; 256],
    table: Table,
}

fn register_fis(command: u8, sector: u64, count: u16) -> [u8; 14] {
    let [l0, l1, l2, l3, l4, l5, ..] = sector.to_le_bytes();
    let [c0, c1] = count.to_le_bytes();
    let device = LBA_MODE;
    [REGISTER_FIS, COMMAND_FIS, command, 0, l0, l1, l2, device, l3, l4, l5, 0, c0, c1]
}

pub struct Ahci {
    port: Mmio,
    memory: Box<Page<Memory>>,
    buffer: Box<Page<[u8; PAGE]>>,
}

impl Ahci {
    pub fn find() -> Option<Self> {
        let device = pci::find(CLASS)?;
        device.enable();
        let hba = Mmio(device.bar(REGISTERS_BAR));
        hba.write32(GLOBAL_CONTROL, hba.read32(GLOBAL_CONTROL) | AHCI_ENABLE);
        let implemented = hba.read32(PORTS_IMPLEMENTED);
        let port = |n| Mmio(hba.0 + PORTS + n * PORT_SIZE);
        let n = (0..32).filter(|n| implemented & 1 << n != 0).find(|&n| {
            port(n).read32(SATA_STATUS) & 0xf == LINK_UP && port(n).read32(SIGNATURE) == DISK
        })?;
        println!("ahci: disk on port {n}");
        let ahci = Self {
            port: port(n),
            memory: Box::new(Page(Memory {
                headers: [[0; 8]; 32],
                received: [0; 256],
                table: Table { fis: [0; 0x80], region: [0; 4] },
            })),
            buffer: Box::new(Page([0; PAGE])),
        };
        ahci.start();
        Some(ahci)
    }

    fn wait_clear(&self, at: usize, bits: u32) {
        while self.port.read32(at) & bits != 0 {}
    }

    /// Takes the port over from the firmware: stops it, points it at our
    /// memory and starts it again.
    fn start(&self) {
        let port = self.port;
        port.write32(COMMAND, port.read32(COMMAND) & !START);
        self.wait_clear(COMMAND, LIST_RUNNING);
        port.write32(COMMAND, port.read32(COMMAND) & !FIS_RECEIVE);
        self.wait_clear(COMMAND, FIS_RUNNING);
        let memory = self.memory.address();
        port.write64(COMMAND_LIST, memory as u64);
        port.write64(RECEIVED_FIS, (memory + size_of::<[Header; 32]>()) as u64);
        port.write32(COMMAND, port.read32(COMMAND) | FIS_RECEIVE);
        port.write32(SATA_ERROR, !0);
        port.write32(INTERRUPT_STATUS, !0);
        self.wait_clear(TASK_FILE, BUSY | DATA_REQUEST);
        port.write32(COMMAND, port.read32(COMMAND) | START);
    }

    /// Moves `len` bytes between the buffer and the disk at `sector`.
    fn transfer(&mut self, command: u8, sector: u64, len: usize) -> Result<()> {
        let memory = &mut self.memory.0;
        let fis = register_fis(command, sector, (len / SECTOR_SIZE) as u16);
        memory.table.fis[..fis.len()].copy_from_slice(&fis);
        let buffer = self.buffer.address();
        memory.table.region = [buffer as u32, (buffer >> 32) as u32, 0, len as u32 - 1];
        let table = &raw const memory.table as usize;
        let write = if command == WRITE_DMA_EXT { WRITE_HEADER } else { 0 };
        let flags = FIS_DWORDS | write | 1 << 16;
        memory.headers[0] = [flags, 0, table as u32, (table >> 32) as u32, 0, 0, 0, 0];
        fence(SeqCst);
        self.port.write32(INTERRUPT_STATUS, !0);
        self.port.write32(COMMAND_ISSUE, 1);
        while self.port.read32(COMMAND_ISSUE) & 1 != 0
            && self.port.read32(INTERRUPT_STATUS) & TASK_FILE_ERROR == 0
        {}
        fence(SeqCst);
        let failed = self.port.read32(TASK_FILE) & ERROR != 0
            || self.port.read32(INTERRUPT_STATUS) & TASK_FILE_ERROR != 0;
        if failed { Err(Error::Io) } else { Ok(()) }
    }
}

const SECTORS_PER_PAGE: u64 = (PAGE / SECTOR_SIZE) as u64;

impl Disk for Ahci {
    fn read(&mut self, sector: u64, buf: &mut [u8]) -> Result<()> {
        for (i, chunk) in buf.chunks_mut(PAGE).enumerate() {
            self.transfer(READ_DMA_EXT, sector + i as u64 * SECTORS_PER_PAGE, chunk.len())?;
            chunk.copy_from_slice(&self.buffer.0[..chunk.len()]);
        }
        Ok(())
    }

    fn write(&mut self, sector: u64, buf: &[u8]) -> Result<()> {
        for (i, chunk) in buf.chunks(PAGE).enumerate() {
            self.buffer.0[..chunk.len()].copy_from_slice(chunk);
            self.transfer(WRITE_DMA_EXT, sector + i as u64 * SECTORS_PER_PAGE, chunk.len())?;
        }
        Ok(())
    }
}
