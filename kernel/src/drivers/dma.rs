//! Memory that devices read and write themselves. The kernel maps memory
//! one to one, so a device uses the same address as the kernel.

/// Page aligned, so it never crosses a page boundary when it fits one.
#[repr(C, align(4096))]
pub struct Page<T>(pub T);

impl<T> Page<T> {
    pub fn address(&self) -> usize {
        &raw const self.0 as usize
    }
}
