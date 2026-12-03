//! USB boot keyboards: reports of the keys held become the characters of
//! keys as they go down. No key repeat.

use super::keymap;
use alloc::vec::Vec;

/// Usages below this report errors, such as too many keys held.
const FIRST_KEY: u8 = 4;

pub struct Keyboard {
    held: [u8; 6],
}

impl Keyboard {
    pub fn new() -> Self {
        Self { held: [0; 6] }
    }

    /// The characters typed since the last report, given the next one:
    /// modifiers, a reserved byte and six keys.
    pub fn typed(&mut self, report: &[u8]) -> Vec<char> {
        let Some(&[modifiers, _, ref keys @ ..]) = report.first_chunk::<8>() else {
            return Vec::new();
        };
        let pressed = keys.iter().filter(|k| **k >= FIRST_KEY && !self.held.contains(k));
        let typed = pressed.filter_map(|&k| keymap::char(k, modifiers)).collect();
        self.held = *keys;
        typed
    }
}
