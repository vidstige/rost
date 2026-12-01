#![no_std]
#![no_main]

mod boot;
mod uart;

use core::panic::PanicInfo;

fn halt() -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    println!("rost booted");
    halt()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("panic: {info}");
    halt()
}
