//! System calls: the number and up to three arguments, from registers the
//! architecture picks. The result goes back as a negated `Errno` on
//! failure. Numbers,
//! codes and open flags must match std/sys/pal/rost/syscall.rs.

use crate::files::Files;
use crate::arch::{USER_END, USER_START};
use crate::process;

const EXIT: u64 = 0;
const WRITE: u64 = 1;
const READ: u64 = 2;
const OPEN: u64 = 3;
const CLOSE: u64 = 4;
const READ_DIR: u64 = 5;
const MAP: u64 = 6;

/// Longer paths are refused before the kernel copies them.
const MAX_PATH: u64 = 4096;

#[derive(Clone, Copy, Debug)]
pub enum Errno {
    NotFound = 1,
    NotADirectory = 2,
    IsADirectory = 3,
    InvalidInput = 4,
    NoSpace = 5,
    Io = 6,
    BadFd = 7,
    Unsupported = 8,
}

impl From<ext2::Error> for Errno {
    fn from(e: ext2::Error) -> Self {
        use ext2::Error::*;
        match e {
            NotFound => Errno::NotFound,
            NotDir => Errno::NotADirectory,
            IsDir => Errno::IsADirectory,
            NoSpace => Errno::NoSpace,
            InvalidName => Errno::InvalidInput,
            Io | BadMagic | Unsupported | Corrupt => Errno::Io,
        }
    }
}

/// The process's memory at `ptr`, if it lies in user space.
fn user_range(ptr: u64, len: u64) -> Result<(usize, usize), Errno> {
    let (start, len) = (ptr as usize, len as usize);
    let end = start.checked_add(len).ok_or(Errno::InvalidInput)?;
    // Empty slices may have any address.
    if len > 0 && (start < USER_START || end > USER_END) {
        return Err(Errno::InvalidInput);
    }
    Ok((start, len))
}

fn user_bytes<'a>(ptr: u64, len: u64) -> Result<&'a [u8], Errno> {
    let (start, len) = user_range(ptr, len)?;
    Ok(unsafe { core::slice::from_raw_parts(start as *const u8, len) })
}

fn user_bytes_mut<'a>(ptr: u64, len: u64) -> Result<&'a mut [u8], Errno> {
    let (start, len) = user_range(ptr, len)?;
    Ok(unsafe { core::slice::from_raw_parts_mut(start as *mut u8, len) })
}

fn user_path<'a>(ptr: u64, len: u64) -> Result<&'a str, Errno> {
    if len > MAX_PATH {
        return Err(Errno::InvalidInput);
    }
    core::str::from_utf8(user_bytes(ptr, len)?).map_err(|_| Errno::InvalidInput)
}

fn files() -> &'static mut Files {
    &mut process::current().files
}

fn call(n: u64, [a, b, c]: [u64; 3]) -> Result<usize, Errno> {
    match n {
        EXIT => process::exit(a as i32),
        WRITE => files().write(a as usize, user_bytes(b, c)?),
        READ => files().read(a as usize, user_bytes_mut(b, c)?),
        OPEN => files().open(user_path(a, b)?, c as usize),
        CLOSE => files().close(a as usize),
        READ_DIR => files().read_dir(a as usize, user_bytes_mut(b, c)?),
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
