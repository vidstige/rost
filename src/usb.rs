//! USB: requests on a device's control endpoint, and the HID boot
//! interfaces found in its configuration. Host controller drivers do the
//! transfers.

pub mod xhci;

use alloc::vec::Vec;

pub const DEVICE: u8 = 1;
pub const CONFIGURATION: u8 = 2;
const INTERFACE: u8 = 4;
const ENDPOINT: u8 = 5;

const DEVICE_TO_HOST: u8 = 0x80;
const CLASS_INTERFACE: u8 = 0x21;
const GET_DESCRIPTOR: u8 = 6;
const SET_CONFIGURATION: u8 = 9;
const SET_IDLE: u8 = 0x0a;
const SET_PROTOCOL: u8 = 0x0b;
const BOOT_PROTOCOL: u16 = 0;

const HID: u8 = 3;
const BOOT_SUBCLASS: u8 = 1;
const ENDPOINT_IN: u8 = 0x80;
const INTERRUPT: u8 = 3;

/// The setup packet of a control transfer.
pub struct Setup {
    request_type: u8,
    request: u8,
    value: u16,
    index: u16,
    /// Bytes the device sends back, if any; requests here send none.
    pub length: u16,
}

impl Setup {
    /// The eight bytes on the wire, little-endian.
    pub fn packet(&self) -> u64 {
        let (value, index) = (self.value as u64, self.index as u64);
        let head = self.request_type as u64 | (self.request as u64) << 8;
        head | value << 16 | index << 32 | (self.length as u64) << 48
    }
}

pub fn get_descriptor(kind: u8, length: u16) -> Setup {
    let value = (kind as u16) << 8;
    Setup { request_type: DEVICE_TO_HOST, request: GET_DESCRIPTOR, value, index: 0, length }
}

pub fn set_configuration(value: u8) -> Setup {
    let value = value as u16;
    Setup { request_type: 0, request: SET_CONFIGURATION, value, index: 0, length: 0 }
}

/// Reports only when something changes.
pub fn set_idle(interface: u8) -> Setup {
    let index = interface as u16;
    Setup { request_type: CLASS_INTERFACE, request: SET_IDLE, value: 0, index, length: 0 }
}

pub fn set_boot_protocol(interface: u8) -> Setup {
    let (value, index) = (BOOT_PROTOCOL, interface as u16);
    Setup { request_type: CLASS_INTERFACE, request: SET_PROTOCOL, value, index, length: 0 }
}

/// What a HID boot interface reports, in a format fixed by the spec.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Protocol {
    Keyboard,
    Mouse,
}

impl Protocol {
    fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Protocol::Keyboard),
            2 => Some(Protocol::Mouse),
            _ => None,
        }
    }
}

pub struct BootInterface {
    pub number: u8,
    pub protocol: Protocol,
    /// The address of its interrupt IN endpoint.
    pub endpoint: u8,
    pub max_packet: u16,
    /// As the descriptor gives it, which depends on the device's speed.
    pub interval: u8,
}

/// The descriptors packed in `bytes`, each starting with its length.
fn descriptors(mut bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    core::iter::from_fn(move || {
        let len = *bytes.first()? as usize;
        if len < 2 || len > bytes.len() {
            return None;
        }
        let (descriptor, rest) = bytes.split_at(len);
        bytes = rest;
        Some(descriptor)
    })
}

/// The HID boot interfaces of a configuration descriptor, each with its
/// first interrupt IN endpoint.
pub fn boot_interfaces(configuration: &[u8]) -> Vec<BootInterface> {
    let mut found = Vec::new();
    let mut interface = None;
    for d in descriptors(configuration) {
        match (d[1], d.len()) {
            (INTERFACE, 9..) => {
                let boot = d[5] == HID && d[6] == BOOT_SUBCLASS;
                interface = boot.then(|| Protocol::from_code(d[7]).map(|p| (d[2], p))).flatten();
            }
            (ENDPOINT, 7..) if d[2] & ENDPOINT_IN != 0 && d[3] & 3 == INTERRUPT => {
                if let Some((number, protocol)) = interface.take() {
                    let max_packet = u16::from_le_bytes([d[4], d[5]]) & 0x7ff;
                    found.push(BootInterface {
                        number,
                        protocol,
                        endpoint: d[2],
                        max_packet,
                        interval: d[6],
                    });
                }
            }
            _ => {}
        }
    }
    found
}
