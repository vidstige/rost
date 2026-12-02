//! The kernel console: the architecture's console, and a terminal on the
//! screen once one is attached. `print!` and `println!` write to it.

use crate::arch;
use crate::display::terminal::Terminal;
use crate::global::Global;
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
