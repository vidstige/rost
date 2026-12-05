//! xHCI USB host controllers: every one on PCI, polled. Devices on
//! its root ports are set up once, at start, and their HID boot
//! interfaces then deliver reports. No hubs, and nothing plugged in
//! later.

mod ring;

use super::{BootInterface, Protocol, Setup};
use crate::drivers::{dma::Page, mmio::Mmio, pci, usb};
use crate::println;
use alloc::boxed::Box;
use alloc::vec::Vec;
use ring::{EventRing, Ring, Trb};

const CLASS: u32 = 0x0c_03_30;
const PAGE: usize = 4096;
const WORDS: usize = PAGE / 4;

const CAPABILITY_LENGTH: usize = 0x00;
const STRUCTURE: usize = 0x04;
const SCRATCHPAD: usize = 0x08;
const CAPABILITIES: usize = 0x10;
const DOORBELL_OFFSET: usize = 0x14;
const RUNTIME_OFFSET: usize = 0x18;

const COMMAND: usize = 0x00;
const STATUS: usize = 0x04;
const COMMAND_RING: usize = 0x18;
const CONTEXTS: usize = 0x30;
const CONFIGURE: usize = 0x38;
const PORTS: usize = 0x400;

const MICROFRAME: usize = 0x00;
const EVENT_TABLE_SIZE: usize = 0x28;
const EVENT_TABLE: usize = 0x30;
const EVENT_DEQUEUE: usize = 0x38;

const RUN: u32 = 1;
const RESET: u32 = 1 << 1;
const HALTED: u32 = 1;
const NOT_READY: u32 = 1 << 11;
const LARGE_CONTEXTS: u32 = 1 << 2;
const LEGACY_SUPPORT: u32 = 1;
const FIRMWARE_OWNED: u32 = 1 << 16;
const SYSTEM_OWNED: u32 = 1 << 24;
const EVENT_HANDLED: u64 = 1 << 3;

const CONNECTED: u32 = 1;
const ENABLED: u32 = 1 << 1;
const PORT_RESET: u32 = 1 << 4;
const POWER: u32 = 1 << 9;
const RESET_CHANGED: u32 = 1 << 21;

const FULL_SPEED: u32 = 1;
const LOW_SPEED: u32 = 2;
const HIGH_SPEED: u32 = 3;

const NORMAL: u32 = 1;
const SETUP_STAGE: u32 = 2;
const DATA_STAGE: u32 = 3;
const STATUS_STAGE: u32 = 4;
const ENABLE_SLOT: u32 = 9;
const ADDRESS_DEVICE: u32 = 11;
const CONFIGURE_ENDPOINT: u32 = 12;
const EVALUATE_CONTEXT: u32 = 13;
const TRANSFER_EVENT: u32 = 32;

const INTERRUPT_ON_COMPLETION: u32 = 1 << 5;
const IMMEDIATE_DATA: u32 = 1 << 6;
const IN_DATA_STAGE: u32 = 3 << 16;
const DIRECTION_IN: u32 = 1 << 16;
const SUCCESS: u32 = 1;
const SHORT_PACKET: u32 = 13;

const CONTROL_ENDPOINT: u32 = 4;
const INTERRUPT_IN_ENDPOINT: u32 = 7;
/// Retries on transaction errors, the most allowed.
const ERROR_COUNT: u32 = 3;

/// Takes the controller from firmware that drives it for a legacy
/// keyboard, through the extended capability for that.
fn take_from_firmware(base: Mmio) {
    let mut at = (base.read32(CAPABILITIES) >> 16) as usize * 4;
    while at != 0 {
        let capability = base.read32(at);
        if capability & 0xff == LEGACY_SUPPORT {
            base.write32(at, capability | SYSTEM_OWNED);
            while base.read32(at) & FIRMWARE_OWNED != 0 {}
        }
        let next = (capability >> 8 & 0xff) as usize * 4;
        at = if next == 0 { 0 } else { at + next };
    }
}

fn reset(operational: Mmio) {
    operational.write32(COMMAND, 0);
    while operational.read32(STATUS) & HALTED == 0 {}
    operational.write32(COMMAND, RESET);
    while operational.read32(COMMAND) & RESET != 0 {}
    while operational.read32(STATUS) & NOT_READY != 0 {}
}

/// The scratchpad array the controller asks for, of pages for its own
/// use. It goes first in the device context table.
fn scratchpad(parameters: u32) -> u64 {
    let count = ((parameters >> 21 & 0x1f) << 5 | parameters >> 27) as usize;
    let array = Box::leak(Box::new(Page([0u64; 1024])));
    for entry in &mut array.0[..count] {
        *entry = Box::leak(Box::new(Page([0u8; PAGE]))).address() as u64;
    }
    array.address() as u64
}

/// The packet size endpoint 0 starts with; full speed devices tell
/// theirs in the device descriptor.
fn first_max_packet(speed: u32) -> u32 {
    match speed {
        FULL_SPEED | LOW_SPEED => 8,
        HIGH_SPEED => 64,
        _ => 512,
    }
}

/// An interrupt endpoint's interval as the controller takes it: a power
/// of two in 125 µs microframes.
fn interval(speed: u32, given: u8) -> u32 {
    match speed {
        FULL_SPEED | LOW_SPEED => (given.max(1) as u32 * 8).ilog2(),
        _ => given.max(1) as u32 - 1,
    }
}

/// The device context index of an endpoint address: two per endpoint
/// number, for out and in, after endpoint 0's one.
fn context_index(endpoint: u8) -> usize {
    2 * (endpoint & 0xf) as usize + (endpoint >> 7) as usize
}

/// A device being set up: its input context, which commands take, and
/// endpoint 0's ring.
struct Device {
    slot: u8,
    speed: u32,
    /// Dwords per context.
    words: usize,
    input: Box<Page<[u32; WORDS]>>,
    control: Ring,
}

impl Device {
    /// A dword of input context `index`: 0 says which contexts to take,
    /// 1 is the slot, and endpoint context `i` is at `i + 1`.
    fn input(&mut self, index: usize, dword: usize) -> &mut u32 {
        &mut self.input.0[index * self.words + dword]
    }

    /// Endpoint context `i`, for a ring starting at `start`. `average`
    /// is the expected transfer size.
    fn set_endpoint(&mut self, i: usize, kind: u32, max_packet: u32, start: u64, average: u32) {
        *self.input(i + 1, 1) = ERROR_COUNT << 1 | kind << 3 | max_packet << 16;
        *self.input(i + 1, 2) = start as u32;
        *self.input(i + 1, 3) = (start >> 32) as u32;
        *self.input(i + 1, 4) = average;
    }
}

/// A boot interface's endpoint, which always has a transfer waiting.
struct Input {
    slot: u8,
    endpoint: u8,
    protocol: Protocol,
    length: u32,
    ring: Ring,
    buffer: Box<Page<[u8; 64]>>,
}

pub struct Xhci {
    operational: Mmio,
    runtime: Mmio,
    doorbells: Mmio,
    /// Bytes per context.
    context_size: usize,
    contexts: Box<Page<[u64; 256]>>,
    commands: Ring,
    events: EventRing,
    /// For control transfers.
    buffer: Box<Page<[u8; PAGE]>>,
    inputs: Vec<Input>,
}

impl Xhci {
    /// Waits by the controller's microframe count, which ticks every
    /// 125 µs while it runs and wraps at 2^14.
    fn sleep(&self, ms: u32) {
        let mut left = ms * 8;
        let mut last = self.runtime.read32(MICROFRAME);
        while left > 0 {
            let now = self.runtime.read32(MICROFRAME);
            left = left.saturating_sub(now.wrapping_sub(last) & 0x3fff);
            last = now;
        }
    }

    fn next_event(&mut self) -> Option<Trb> {
        let event = self.events.pop()?;
        self.runtime.write64(EVENT_DEQUEUE, self.events.dequeue() | EVENT_HANDLED);
        Some(event)
    }

    /// Waits for the event on the TRB at `address`, passing over others.
    fn wait(&mut self, address: u64) -> Trb {
        loop {
            if let Some(event) = self.next_event()
                && event.parameter == address
            {
                return event;
            }
        }
    }

    fn command(&mut self, trb: Trb) -> Option<Trb> {
        let address = self.commands.push(trb);
        self.doorbells.write32(0, 0);
        let event = self.wait(address);
        (event.completion() == SUCCESS).then_some(event)
    }

    fn doorbell(&self, slot: u8, endpoint: usize) {
        self.doorbells.write32(4 * slot as usize, endpoint as u32);
    }

    /// A transfer on endpoint 0, whose data, if any, lands in `buffer`.
    fn control(&mut self, device: &mut Device, setup: Setup) -> Option<()> {
        let length = setup.length as u32;
        let stage = if length > 0 { IN_DATA_STAGE } else { 0 };
        let flags = IMMEDIATE_DATA | stage;
        device.control.push(Trb::new(SETUP_STAGE, setup.packet(), 8, flags));
        if length > 0 {
            let buffer = self.buffer.address() as u64;
            device.control.push(Trb::new(DATA_STAGE, buffer, length, DIRECTION_IN));
        }
        let direction = if length > 0 { 0 } else { DIRECTION_IN };
        let flags = INTERRUPT_ON_COMPLETION | direction;
        let status = device.control.push(Trb::new(STATUS_STAGE, 0, 0, flags));
        self.doorbell(device.slot, 1);
        (self.wait(status).completion() == SUCCESS).then_some(())
    }

    /// Gives a device on `port` an address, and endpoint 0 its packet
    /// size.
    fn address(&mut self, port: u8, speed: u32) -> Option<Device> {
        let slot = self.command(Trb::new(ENABLE_SLOT, 0, 0, 0))?.slot();
        let output = Box::leak(Box::new(Page([0u32; WORDS])));
        self.contexts.0[slot as usize] = output.address() as u64;
        let input = Box::new(Page([0u32; WORDS]));
        let words = self.context_size / 4;
        let mut device = Device { slot, speed, words, input, control: Ring::new() };
        *device.input(0, 1) = 0b11;
        *device.input(1, 0) = speed << 20 | 1 << 27;
        *device.input(1, 1) = (port as u32) << 16;
        let start = device.control.start();
        device.set_endpoint(1, CONTROL_ENDPOINT, first_max_packet(speed), start, 8);
        let flags = (slot as u32) << 24;
        let input = device.input.address() as u64;
        self.command(Trb::new(ADDRESS_DEVICE, input, 0, flags))?;
        self.control(&mut device, usb::get_descriptor(usb::DEVICE, 8))?;
        if speed == FULL_SPEED {
            *device.input(0, 1) = 0b10;
            let max_packet = self.buffer.0[7] as u32;
            *device.input(2, 1) = *device.input(2, 1) & 0xffff | max_packet << 16;
            self.command(Trb::new(EVALUATE_CONTEXT, input, 0, flags))?;
        }
        Some(device)
    }

    /// The boot interfaces of a device's configuration, which is then
    /// set.
    fn configure(&mut self, device: &mut Device) -> Option<Vec<BootInterface>> {
        self.control(device, usb::get_descriptor(usb::CONFIGURATION, 9))?;
        let total = u16::from_le_bytes([self.buffer.0[2], self.buffer.0[3]]).min(PAGE as u16);
        let value = self.buffer.0[5];
        self.control(device, usb::get_descriptor(usb::CONFIGURATION, total))?;
        let interfaces = usb::boot_interfaces(&self.buffer.0[..total as usize]);
        self.control(device, usb::set_configuration(value))?;
        for interface in &interfaces {
            self.control(device, usb::set_boot_protocol(interface.number))?;
            self.control(device, usb::set_idle(interface.number))?;
        }
        Some(interfaces)
    }

    /// Sets up the interrupt endpoints of a device's boot interfaces.
    fn open(&mut self, mut device: Device, interfaces: Vec<BootInterface>) -> Option<()> {
        let indices = interfaces.iter().map(|i| context_index(i.endpoint));
        *device.input(0, 1) = indices.clone().fold(1, |flags, i| flags | 1 << i);
        let last = indices.max().unwrap_or(1) as u32;
        *device.input(1, 0) = *device.input(1, 0) & !(0x1f << 27) | last << 27;
        let inputs: Vec<Input> = interfaces.iter().map(|interface| Input {
            slot: device.slot,
            endpoint: context_index(interface.endpoint) as u8,
            protocol: interface.protocol,
            length: (interface.max_packet as u32).min(64),
            ring: Ring::new(),
            buffer: Box::new(Page([0; 64])),
        }).collect();
        for (input, interface) in inputs.iter().zip(&interfaces) {
            let i = input.endpoint as usize;
            let max_packet = interface.max_packet as u32;
            // The average transfer is a packet, and so is the most per
            // interval, in the high half.
            let average = max_packet | max_packet << 16;
            let start = input.ring.start();
            device.set_endpoint(i, INTERRUPT_IN_ENDPOINT, max_packet, start, average);
            *device.input(i + 1, 0) = interval(device.speed, interface.interval) << 16;
        }
        let input = device.input.address() as u64;
        let flags = (device.slot as u32) << 24;
        self.command(Trb::new(CONFIGURE_ENDPOINT, input, 0, flags))?;
        self.inputs.extend(inputs);
        Some(())
    }

    /// The status and control register of `port`, counted from 1.
    fn port_register(port: u8) -> usize {
        PORTS + 0x10 * (port as usize - 1)
    }

    /// Enables `port`, resetting it when needed, then addresses and
    /// configures its device.
    fn set_up(&mut self, port: u8) -> Option<(Device, Vec<BootInterface>)> {
        let at = Self::port_register(port);
        if self.operational.read32(at) & ENABLED == 0 {
            self.operational.write32(at, POWER | PORT_RESET);
            while self.operational.read32(at) & RESET_CHANGED == 0 {}
            self.operational.write32(at, POWER | RESET_CHANGED);
            self.sleep(10);
        }
        let status = self.operational.read32(at);
        if status & ENABLED == 0 {
            return None;
        }
        let mut device = self.address(port, status >> 10 & 0xf)?;
        let interfaces = self.configure(&mut device)?;
        Some((device, interfaces))
    }

    /// Sets up the device on `port`, if there is one. Says on screen when
    /// it cannot, as a PC has no serial port to tell.
    fn attach(&mut self, port: u8) -> Option<()> {
        if self.operational.read32(Self::port_register(port)) & CONNECTED == 0 {
            return None;
        }
        let Some((device, interfaces)) = self.set_up(port) else {
            println!("usb: port {port}: setup failed");
            return None;
        };
        if interfaces.is_empty() {
            println!("usb: port {port}: no keyboard or mouse");
        }
        for interface in &interfaces {
            println!("usb: {:?} on port {port}", interface.protocol);
        }
        self.open(device, interfaces)
    }

    fn receive(&mut self, i: usize) {
        let input = &mut self.inputs[i];
        let buffer = input.buffer.address() as u64;
        let trb = Trb::new(NORMAL, buffer, input.length, INTERRUPT_ON_COMPLETION);
        input.ring.push(trb);
        let (slot, endpoint) = (input.slot, input.endpoint as usize);
        self.doorbell(slot, endpoint);
    }

    /// Starts every controller, and sets up the devices on their ports.
    /// A PC can have several, such as one for USB-C ports besides the
    /// chipset's own.
    pub fn all() -> Vec<Self> {
        pci::all(CLASS).map(Self::start).collect()
    }

    fn start(device: pci::Device) -> Self {
        let id = device.id();
        println!("usb: xHCI {:04x}:{:04x}", id & 0xffff, id >> 16);
        device.enable();
        let base = Mmio(device.bar(0));
        take_from_firmware(base);
        let operational = Mmio(base.0 + (base.read32(CAPABILITY_LENGTH) & 0xff) as usize);
        let runtime = Mmio(base.0 + (base.read32(RUNTIME_OFFSET) & !0x1f) as usize);
        let doorbells = Mmio(base.0 + (base.read32(DOORBELL_OFFSET) & !0x3) as usize);
        let large = base.read32(CAPABILITIES) & LARGE_CONTEXTS != 0;
        reset(operational);
        let mut xhci = Self {
            operational,
            runtime,
            doorbells,
            context_size: if large { 64 } else { 32 },
            contexts: Box::new(Page([0; 256])),
            commands: Ring::new(),
            events: EventRing::new(),
            buffer: Box::new(Page([0; PAGE])),
            inputs: Vec::new(),
        };
        xhci.contexts.0[0] = scratchpad(base.read32(SCRATCHPAD));
        let structure = base.read32(STRUCTURE);
        operational.write32(CONFIGURE, structure & 0xff);
        operational.write64(CONTEXTS, xhci.contexts.address() as u64);
        operational.write64(COMMAND_RING, xhci.commands.start());
        runtime.write32(EVENT_TABLE_SIZE, 1);
        runtime.write64(EVENT_DEQUEUE, xhci.events.dequeue());
        runtime.write64(EVENT_TABLE, xhci.events.table());
        operational.write32(COMMAND, RUN);
        let ports = 1..=(structure >> 24) as u8;
        for port in ports.clone() {
            operational.write32(Self::port_register(port), POWER);
        }
        // Long enough for devices to connect after the reset.
        xhci.sleep(200);
        for port in ports {
            xhci.attach(port);
        }
        for i in 0..xhci.inputs.len() {
            xhci.receive(i);
        }
        xhci
    }

    pub fn has(&self, protocol: Protocol) -> bool {
        self.inputs.iter().any(|i| i.protocol == protocol)
    }

    /// Hands each report that has come to `report`, with the protocol of
    /// its interface, and asks for the next one.
    pub fn poll(&mut self, mut report: impl FnMut(Protocol, &[u8])) {
        while let Some(event) = self.next_event() {
            let key = (event.slot(), event.endpoint());
            let found = self.inputs.iter().position(|i| (i.slot, i.endpoint) == key);
            if event.kind() == TRANSFER_EVENT
                && let Some(i) = found
            {
                let input = &self.inputs[i];
                if matches!(event.completion(), SUCCESS | SHORT_PACKET) {
                    let length = input.length - (event.status & 0xff_ffff);
                    report(input.protocol, &input.buffer.0[..length as usize]);
                }
                self.receive(i);
            }
        }
    }
}
