#![no_std]
#![no_main]

extern crate alloc;

mod boot;
mod heap;
mod psci;
mod uart;
mod virtio_blk;

use core::panic::PanicInfo;
use virtio_blk::VirtioBlk;

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    println!("rost booted");
    let disk = VirtioBlk::find().expect("no virtio-blk disk");
    let mut fs = ext2::Fs::mount(disk).expect("mount root");
    for entry in fs.read_dir("/").expect("read /") {
        println!("  {}", entry.name);
    }
    let hello = fs.read("/hello.txt").expect("read /hello.txt");
    print!("{}", core::str::from_utf8(&hello).expect("utf-8"));
    psci::system_off()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("panic: {info}");
    psci::system_off()
}
