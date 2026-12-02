//! rost, a small aarch64 kernel. Processes are single threaded, and talk
//! to the kernel through the system calls in `syscall`.

#[expect(dead_code)]
#[path = "../unsupported/common.rs"]
mod unsupported_common;

pub use unsupported_common::{cleanup, init, unsupported, unsupported_err};

pub mod syscall;

#[cfg(not(test))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _start() -> ! {
    unsafe extern "C" {
        fn main(argc: isize, argv: *const *const u8) -> i32;
    }
    let code = unsafe { main(0, crate::ptr::null()) };
    syscall::exit(code)
}

pub fn abort_internal() -> ! {
    syscall::exit(134)
}
