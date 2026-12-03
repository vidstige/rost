//! Rings of transfer request blocks (TRBs), in a page each: the ones the
//! kernel fills, with commands or transfers, and the one the controller
//! fills with events. A cycle bit in each TRB tells whose turn it is, and
//! flips every lap.

use crate::drivers::dma::Page;
use alloc::boxed::Box;
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{Ordering::SeqCst, fence};

const SIZE: usize = 256;
const CYCLE: u32 = 1;
const TOGGLE_CYCLE: u32 = 1 << 1;
const LINK: u32 = 6;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Trb {
    pub parameter: u64,
    pub status: u32,
    pub control: u32,
}

impl Trb {
    pub fn new(kind: u32, parameter: u64, status: u32, flags: u32) -> Self {
        Self { parameter, status, control: kind << 10 | flags }
    }

    pub fn kind(&self) -> u32 {
        self.control >> 10 & 0x3f
    }

    pub fn completion(&self) -> u32 {
        self.status >> 24
    }

    pub fn slot(&self) -> u8 {
        (self.control >> 24) as u8
    }

    /// The device context index of a transfer event's endpoint.
    pub fn endpoint(&self) -> u8 {
        (self.control >> 16 & 0x1f) as u8
    }
}

/// A ring the kernel fills. Its last TRB links back to the first.
pub struct Ring {
    trbs: Box<Page<[Trb; SIZE]>>,
    next: usize,
    cycle: u32,
}

impl Ring {
    pub fn new() -> Self {
        let mut trbs = Box::new(Page([Trb::default(); SIZE]));
        trbs.0[SIZE - 1] = Trb::new(LINK, trbs.address() as u64, 0, TOGGLE_CYCLE);
        Self { trbs, next: 0, cycle: CYCLE }
    }

    /// The first TRB, with the cycle bit the controller starts on in
    /// bit 0, as rings are given to it.
    pub fn start(&self) -> u64 {
        self.trbs.address() as u64 | CYCLE as u64
    }

    /// Writes `trb` with the current cycle bit last, so the controller
    /// never takes it half written.
    fn write(&mut self, i: usize, trb: Trb) {
        let at = &raw mut self.trbs.0[i];
        unsafe {
            write_volatile(&raw mut (*at).parameter, trb.parameter);
            write_volatile(&raw mut (*at).status, trb.status);
            fence(SeqCst);
            write_volatile(&raw mut (*at).control, trb.control & !CYCLE | self.cycle);
        }
    }

    /// Hands `trb` to the controller, which takes it once its doorbell
    /// rings, and returns its address.
    pub fn push(&mut self, trb: Trb) -> u64 {
        let address = &raw const self.trbs.0[self.next] as u64;
        self.write(self.next, trb);
        self.next += 1;
        if self.next == SIZE - 1 {
            self.write(SIZE - 1, self.trbs.0[SIZE - 1]);
            self.cycle ^= 1;
            self.next = 0;
        }
        address
    }
}

/// The ring the controller fills with events, and its one-entry segment
/// table.
pub struct EventRing {
    trbs: Box<Page<[Trb; SIZE]>>,
    table: Box<Page<[u64; 2]>>,
    next: usize,
    cycle: u32,
}

impl EventRing {
    pub fn new() -> Self {
        let trbs = Box::new(Page([Trb::default(); SIZE]));
        let table = Box::new(Page([trbs.address() as u64, SIZE as u64]));
        Self { trbs, table, next: 0, cycle: CYCLE }
    }

    pub fn table(&self) -> u64 {
        self.table.address() as u64
    }

    /// Where the kernel reads next, which the controller must be told.
    pub fn dequeue(&self) -> u64 {
        &raw const self.trbs.0[self.next] as u64
    }

    /// The next event, if the controller has written one.
    pub fn pop(&mut self) -> Option<Trb> {
        let at = &raw const self.trbs.0[self.next];
        if unsafe { read_volatile(&raw const (*at).control) } & CYCLE != self.cycle {
            return None;
        }
        fence(SeqCst);
        let event = unsafe { read_volatile(at) };
        self.next = (self.next + 1) % SIZE;
        if self.next == 0 {
            self.cycle ^= 1;
        }
        Some(event)
    }
}
