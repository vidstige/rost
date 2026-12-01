#![no_std]
#![no_main]

mod boot;

use core::panic::PanicInfo;

fn halt() -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    halt()
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    halt()
}
