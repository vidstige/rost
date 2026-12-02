use crate::io;
use crate::sys::pal::syscall::{self, READ, WRITE};

pub struct Stdin;
pub struct Stdout;
pub struct Stderr;

const STDIN: usize = 0;
const STDOUT: usize = 1;
const STDERR: usize = 2;

pub const STDIN_BUF_SIZE: usize = 4096;

fn write(fd: usize, buf: &[u8]) -> io::Result<usize> {
    syscall::call(WRITE, [fd, buf.as_ptr() as usize, buf.len()])
}

impl Stdin {
    pub const fn new() -> Stdin {
        Stdin
    }
}

impl io::Read for Stdin {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        syscall::call(READ, [STDIN, buf.as_mut_ptr() as usize, buf.len()])
    }
}

impl Stdout {
    pub const fn new() -> Stdout {
        Stdout
    }
}

impl io::Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        write(STDOUT, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Stderr {
    pub const fn new() -> Stderr {
        Stderr
    }
}

impl io::Write for Stderr {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        write(STDERR, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn is_ebadf(_err: &io::Error) -> bool {
    false
}

pub fn panic_output() -> Option<impl io::Write> {
    Some(Stderr::new())
}
