//! Power control through PSCI firmware calls (QEMU virt uses the HVC conduit).

const SYSTEM_OFF: u64 = 0x8400_0008;

pub fn system_off() -> ! {
    unsafe {
        core::arch::asm!("hvc #0", in("x0") SYSTEM_OFF, options(noreturn));
    }
}
