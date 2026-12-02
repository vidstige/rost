#![no_std]
#![no_main]

extern crate alloc;

mod boot;
mod exception;
mod global;
mod heap;
mod mmu;
mod psci;
mod uart;
mod virtio_blk;

use alloc::format;
use core::panic::PanicInfo;
use ext2::Fs;
use virtio_blk::VirtioBlk;

const BOOTS: &str = "/boots";

/// Bumps the boot count kept on disk and returns it.
fn count_boot(fs: &mut Fs<VirtioBlk>) -> u32 {
    let previous = fs.read(BOOTS).ok().and_then(|b| {
        core::str::from_utf8(&b).ok()?.trim().parse().ok()
    });
    let boots = previous.unwrap_or(0) + 1;
    let text = format!("{boots}\n");
    fs.write(BOOTS, text.as_bytes()).expect("write boot count");
    boots
}

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    println!("rost booted");
    heap::init();
    exception::init();
    let kernel = mmu::AddressSpace::new();
    mmu::enable(&kernel);
    let disk = VirtioBlk::find().expect("no virtio-blk disk");
    let mut fs = Fs::mount(disk).expect("mount root");
    for entry in fs.read_dir("/").expect("read /") {
        println!("  {}", entry.name);
    }
    let hello = fs.read("/hello.txt").expect("read /hello.txt");
    print!("{}", core::str::from_utf8(&hello).expect("utf-8"));
    println!("boot number {}", count_boot(&mut fs));
    psci::system_off()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("panic: {info}");
    psci::system_off()
}
