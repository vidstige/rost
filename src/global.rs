//! Kernel-wide mutable state.

use core::cell::UnsafeCell;

/// A value reachable from anywhere in the kernel. Sound only because the
/// kernel runs on one core without interrupts, and callers never hold
/// two references from `get` at once.
pub struct Global<T>(UnsafeCell<T>);

unsafe impl<T> Sync for Global<T> {}

impl<T> Global<T> {
    pub const fn new(value: T) -> Self {
        Self(UnsafeCell::new(value))
    }

    #[allow(clippy::mut_from_ref)]
    pub fn get(&self) -> &mut T {
        unsafe { &mut *self.0.get() }
    }
}
