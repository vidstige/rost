#![no_std]
#![no_main]

extern crate alloc;

mod boot;
mod display;
mod elf;
mod exception;
mod files;
mod frames;
mod fw_cfg;
mod global;
mod heap;
mod mmu;
mod process;
mod psci;
mod syscall;
mod uart;
mod virtio_blk;

use core::panic::PanicInfo;
use display::Framebuffer;
use ext2::Fs;
use process::Process;
use virtio_blk::VirtioBlk;

const INIT: &str = "/bin/init";
const BACKGROUND: display::Color = 0x1e1e2e;
const STRIPES: [display::Color; 3] = [0xb7410e, 0xe8a33d, 0xf2e8cf];

/// Rust-coloured stripes, with gaps as tall as they are, in the middle of
/// the screen.
fn draw_splash(fb: &mut Framebuffer) {
    let (width, height) = fb.size;
    fb.fill((0, 0), fb.size, BACKGROUND);
    let stripe = height / 12;
    let top = (height - (2 * STRIPES.len() - 1) * stripe) / 2;
    for (i, &color) in STRIPES.iter().enumerate() {
        fb.fill((width / 4, top + 2 * i * stripe), (width / 2, stripe), color);
    }
}

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    println!("rost booted");
    heap::init();
    frames::init();
    exception::init();
    let kernel = mmu::AddressSpace::new();
    mmu::enable(&kernel);
    if let Some(mut fb) = display::find() {
        draw_splash(&mut fb);
    }
    let disk = VirtioBlk::find().expect("no virtio-blk disk");
    let mut fs = Fs::mount(disk).expect("mount root");
    let image = fs.read(INIT).expect("read init");
    files::mount(fs);
    Process::load(&image).expect("load init").run()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("panic: {info}");
    psci::system_off()
}
