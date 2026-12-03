//! The first 16550 serial port, COM1, at 115200 baud. Without one, writes
//! go nowhere.

use super::port::{Port, in8, out8};

const COM1: Port = 0x3f8;
const DATA: Port = COM1;
const INTERRUPTS: Port = COM1 + 1;
const FIFO: Port = COM1 + 2;
const LINE_CONTROL: Port = COM1 + 3;
const MODEM_CONTROL: Port = COM1 + 4;
const LINE_STATUS: Port = COM1 + 5;

/// With this set, DATA and INTERRUPTS hold the baud rate divisor.
const DIVISOR_LATCH: u8 = 0x80;
const EIGHT_BITS_NO_PARITY: u8 = 0x03;
const FIFO_ENABLE_AND_CLEAR: u8 = 0x07;
const DATA_TERMINAL_READY_AND_REQUEST_TO_SEND: u8 = 0x03;
const TRANSMIT_EMPTY: u8 = 0x20;

pub fn init() {
    out8(INTERRUPTS, 0);
    out8(LINE_CONTROL, DIVISOR_LATCH);
    out8(DATA, 1);
    out8(INTERRUPTS, 0);
    out8(LINE_CONTROL, EIGHT_BITS_NO_PARITY);
    out8(FIFO, FIFO_ENABLE_AND_CLEAR);
    out8(MODEM_CONTROL, DATA_TERMINAL_READY_AND_REQUEST_TO_SEND);
}

pub fn write_bytes(bytes: &[u8]) {
    for &byte in bytes {
        while in8(LINE_STATUS) & TRANSMIT_EMPTY == 0 {}
        out8(DATA, byte);
    }
}
