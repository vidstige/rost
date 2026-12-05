//! Input from USB: characters typed on keyboards, on any controller,
//! polled for while a process waits for them.

mod keyboard;
mod keymap;

use crate::drivers::usb::{Protocol, xhci::Xhci};
use crate::global::Global;
use crate::println;
use keyboard::Keyboard;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

struct Input {
    usb: Vec<Xhci>,
    keyboard: Keyboard,
    typed: VecDeque<char>,
}

static INPUT: Global<Option<Input>> = Global::new(None);

pub fn init() {
    let usb = Xhci::all();
    let found = usb.iter().any(|usb| usb.has(Protocol::Keyboard));
    if !found {
        println!("input: no keyboard, so input ends at once");
    }
    let keyboard = Keyboard::new();
    *INPUT.get() = found.then(|| Input { usb, keyboard, typed: VecDeque::new() });
}

/// The next character typed, once there is one; none without a
/// keyboard.
pub fn next() -> Option<char> {
    let Input { usb, keyboard, typed } = INPUT.get().as_mut()?;
    while typed.is_empty() {
        for usb in usb.iter_mut() {
            usb.poll(|protocol, report| match protocol {
                Protocol::Keyboard => typed.extend(keyboard.typed(report)),
                // Nothing takes pointer movement yet.
                Protocol::Mouse => {}
            });
        }
    }
    typed.pop_front()
}
