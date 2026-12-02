//! The kernel console: the architecture's console, and a terminal on the
//! screen once one is attached. `print!` and `println!` write to it. It
//! reads what is typed, a line at a time.

use crate::arch;
use crate::display::terminal::Terminal;
use crate::global::Global;
use crate::input;
use alloc::collections::VecDeque;
use alloc::string::String;
use core::fmt;

static SCREEN: Global<Option<Terminal>> = Global::new(None);

pub fn attach(terminal: Terminal) {
    *SCREEN.get() = Some(terminal);
}

/// Bytes that are not UTF-8 show as '?' on the screen.
pub fn write(bytes: &[u8]) {
    arch::console_write(bytes);
    if let Some(screen) = SCREEN.get().as_mut() {
        for chunk in bytes.utf8_chunks() {
            screen.write(chunk.valid());
            if !chunk.invalid().is_empty() {
                screen.write("?");
            }
        }
    }
}

/// Typed input not yet read.
static PENDING: Global<VecDeque<u8>> = Global::new(VecDeque::new());

/// A typed line, through its newline, echoed as it is typed and edited
/// with backspace. Ctrl-D on an empty line, or no keyboard, gives none.
fn read_line() -> String {
    let mut line = String::new();
    while let Some(c) = input::next() {
        match c {
            '\n' => {
                line.push('\n');
                write(b"\n");
                break;
            }
            '\u{8}' => {
                if line.pop().is_some() {
                    write(b"\x08 \x08");
                }
            }
            '\u{4}' if line.is_empty() => break,
            c if c.is_control() => {}
            c => {
                line.push(c);
                write(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
    }
    line
}

/// Reads what is typed into `buf`; 0 once input has ended.
pub fn read(buf: &mut [u8]) -> usize {
    let pending = PENDING.get();
    if pending.is_empty() {
        pending.extend(read_line().bytes());
    }
    let n = buf.len().min(pending.len());
    for (to, from) in buf.iter_mut().zip(pending.drain(..n)) {
        *to = from;
    }
    n
}

pub struct Console;

impl fmt::Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        write(s.as_bytes());
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let _ = write!($crate::console::Console, $($arg)*);
    }};
}

#[macro_export]
macro_rules! println {
    ($($arg:tt)*) => {{
        $crate::print!($($arg)*);
        $crate::print!("\n");
    }};
}
