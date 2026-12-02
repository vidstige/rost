//! System calls: `svc #0` with the number in x8 and arguments in x0..x2.
//! The result goes back in x0, as a negated `Errno` on failure. Numbers
//! and codes must match std/sys/pal/rost/syscall.rs.

use crate::process::{self, USER_END, USER_START};
use crate::uart;

const EXIT: u64 = 0;
const WRITE: u64 = 1;
const MAP: u64 = 6;

const STDOUT: u64 = 1;
const STDERR: u64 = 2;

#[derive(Clone, Copy, Debug)]
pub enum Errno {
    InvalidInput = 4,
    NoSpace = 5,
    BadFd = 7,
    Unsupported = 8,
}

/// The process's memory at `ptr`, if it lies in user space.
fn user_bytes<'a>(ptr: u64, len: u64) -> Result<&'a [u8], Errno> {
    let (start, len) = (ptr as usize, len as usize);
    // Empty slices may have any address.
    if len == 0 {
        return Ok(&[]);
    }
    let end = start.checked_add(len).ok_or(Errno::InvalidInput)?;
    if start < USER_START || end > USER_END {
        return Err(Errno::InvalidInput);
    }
    Ok(unsafe { core::slice::from_raw_parts(start as *const u8, len) })
}

fn write(fd: u64, bytes: &[u8]) -> Result<usize, Errno> {
    match fd {
        STDOUT | STDERR => uart::write_bytes(bytes),
        _ => return Err(Errno::BadFd),
    }
    Ok(bytes.len())
}

fn call(n: u64, [a, b, c]: [u64; 3]) -> Result<usize, Errno> {
    match n {
        EXIT => process::exit(a as i32),
        WRITE => write(a, user_bytes(b, c)?),
        MAP => process::current().map(a as usize).ok_or(Errno::NoSpace),
        _ => Err(Errno::Unsupported),
    }
}

pub fn dispatch(n: u64, args: [u64; 3]) -> i64 {
    match call(n, args) {
        Ok(value) => value as i64,
        Err(errno) => -(errno as i64),
    }
}
