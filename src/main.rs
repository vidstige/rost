#![no_std]
#![no_main]

extern crate alloc;

mod boot;
mod elf;
mod exception;
mod files;
mod frames;
mod global;
mod heap;
mod mmu;
mod process;
mod psci;
mod syscall;
mod uart;
mod virtio_blk;

use core::panic::PanicInfo;
use ext2::Fs;
use process::Process;
use virtio_blk::VirtioBlk;

const INIT: &str = "/bin/init";

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    println!("rost booted");
    heap::init();
    frames::init();
    exception::init();
    let kernel = mmu::AddressSpace::new();
    mmu::enable(&kernel);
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
