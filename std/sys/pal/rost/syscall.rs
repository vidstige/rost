//! System calls: `syscall` with the number in rax and arguments in rdi,
//! rsi and rdx. The result comes back in rax, negative for an error.
//! Numbers and error codes must match the kernel's src/syscall.rs; only
//! `call` depends on the architecture.

use crate::arch::asm;
use crate::io;

pub const EXIT: usize = 0;
pub const WRITE: usize = 1;
pub const READ: usize = 2;
pub const OPEN: usize = 3;
pub const CLOSE: usize = 4;
pub const READ_DIR: usize = 5;
pub const MAP: usize = 6;

pub const OPEN_READ: usize = 1;
pub const OPEN_WRITE: usize = 2;
pub const OPEN_CREATE: usize = 4;
pub const OPEN_TRUNCATE: usize = 8;
pub const OPEN_APPEND: usize = 16;

fn error(code: isize) -> io::Error {
    use io::ErrorKind::*;
    io::Error::from(match code {
        1 => NotFound,
        2 => NotADirectory,
        3 => IsADirectory,
        4 => InvalidInput,
        5 => StorageFull,
        7 => InvalidInput,
        8 => Unsupported,
        _ => Other,
    })
}

pub fn call(n: usize, args: [usize; 3]) -> io::Result<usize> {
    let ret: isize;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") n as isize => ret,
            in("rdi") args[0],
            in("rsi") args[1],
            in("rdx") args[2],
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
    }
    if ret < 0 { Err(error(-ret)) } else { Ok(ret as usize) }
}

pub fn exit(code: i32) -> ! {
    let _ = call(EXIT, [code as usize, 0, 0]);
    unreachable!("exit returned")
}
