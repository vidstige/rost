#![no_std]
#![no_main]

extern crate alloc;

mod arch;
mod console;
mod display;
mod drive;
mod drivers;
mod elf;
mod files;
mod frames;
mod global;
mod gpt;
mod heap;
mod input;
mod process;
mod syscall;
mod uefi;

use core::panic::PanicInfo;
use display::Framebuffer;
use display::terminal::Terminal;
use ext2::Fs;
use gpt::Partition;
use process::Process;

const INIT: &str = "/bin/init";
const BACKGROUND: display::Color = 0x1e1e2e;
const STRIPES: [display::Color; 3] = [0xb7410e, 0xe8a33d, 0xf2e8cf];
const INK: display::Color = STRIPES[2];

/// Rust-coloured stripes, with gaps as tall as they are, across the top
/// of the screen. Returns the first pixel row below them.
fn draw_splash(fb: &mut Framebuffer) -> usize {
    let (width, height) = fb.size;
    fb.fill((0, 0), fb.size, BACKGROUND);
    let stripe = height / 48;
    for (i, &color) in STRIPES.iter().enumerate() {
        fb.fill((width / 4, (2 * i + 2) * stripe), (width / 2, stripe), color);
    }
    (2 * STRIPES.len() + 3) * stripe
}

/// Runs once the architecture is set up, and starts init.
pub fn kmain(display: Option<Framebuffer>) -> ! {
    if let Some(mut fb) = display {
        let top = draw_splash(&mut fb);
        console::attach(Terminal::new(fb, top, INK, BACKGROUND));
    }
    println!("rost {} booted", env!("ROST_COMMIT"));
    input::init();
    let disk = drive::find().expect("no NVMe or SATA drive");
    let root = Partition::find(disk, &gpt::LINUX).expect("no Linux partition");
    let mut fs = Fs::mount(root).expect("mount root");
    let image = fs.read(INIT).expect("read init");
    files::mount(fs);
    Process::load(&image).expect("load init").run()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("panic: {info}");
    arch::halt()
}
