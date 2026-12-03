//! Input from USB: characters typed on keyboards, polled for while a
//! process waits for them.

use crate::global::Global;
use crate::keyboard::Keyboard;
use crate::drivers::usb::Protocol;
use crate::drivers::usb::xhci::Xhci;
use alloc::collections::VecDeque;

struct Input {
    usb: Xhci,
    keyboard: Keyboard,
    typed: VecDeque<char>,
}

static INPUT: Global<Option<Input>> = Global::new(None);

pub fn init() {
    let found = Xhci::find().filter(|usb| usb.has(Protocol::Keyboard));
    *INPUT.get() = found.map(|usb| Input { usb, keyboard: Keyboard::new(), typed: VecDeque::new() });
}

/// The next character typed, once there is one; none without a
/// keyboard.
pub fn next() -> Option<char> {
    let Input { usb, keyboard, typed } = INPUT.get().as_mut()?;
    while typed.is_empty() {
        usb.poll(|protocol, report| match protocol {
            Protocol::Keyboard => typed.extend(keyboard.typed(report)),
            // Nothing takes pointer movement yet.
            Protocol::Mouse => {}
        });
    }
    typed.pop_front()
}
