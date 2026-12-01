#![no_std]
#![no_main]

extern crate alloc;

mod boot;
mod heap;
mod psci;
mod uart;

use core::panic::PanicInfo;

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    println!("rost booted");
    psci::system_off()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("panic: {info}");
    psci::system_off()
}
