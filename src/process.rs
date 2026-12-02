//! User processes. User memory holds the program image, then pages handed
//! out by `map`, then the stack. Only one process runs, and the machine
//! powers off when it exits.

use crate::arch::{self, AddressSpace, PAGE_SIZE, USER_END, USER_START, VirtAddr};
use crate::files::Files;
use crate::global::Global;
use crate::{elf, println};

/// Room for the program image; `map` hands out memory after it.
const IMAGE_SPACE: usize = 0x1_0000_0000;
const MAP_START: VirtAddr = USER_START + IMAGE_SPACE;
const STACK_SIZE: usize = 256 * 1024;

pub struct Process {
    space: AddressSpace,
    entry: VirtAddr,
    next_map: VirtAddr,
    pub files: Files,
}

static CURRENT: Global<Option<Process>> = Global::new(None);

fn pages(start: VirtAddr, len: usize) -> impl Iterator<Item = VirtAddr> {
    (start / PAGE_SIZE * PAGE_SIZE..start + len).step_by(PAGE_SIZE)
}

impl Process {
    /// Loads a static executable at USER_START, in a new address space
    /// which is left active.
    pub fn load(image: &[u8]) -> Option<Self> {
        let elf = elf::parse(image)?;
        let mut space = AddressSpace::new();
        for s in &elf.segments {
            let fits = s.vaddr.checked_add(s.mem_size)? <= IMAGE_SPACE;
            if !fits || s.file_size > s.mem_size {
                return None;
            }
            for page in pages(USER_START + s.vaddr, s.mem_size) {
                space.map_zeroed(page)?;
            }
        }
        for page in pages(USER_END - STACK_SIZE, STACK_SIZE) {
            space.map_zeroed(page)?;
        }
        space.activate();
        for s in &elf.segments {
            let data = image.get(s.offset..s.offset + s.file_size)?;
            let to = (USER_START + s.vaddr) as *mut u8;
            unsafe { core::ptr::copy_nonoverlapping(data.as_ptr(), to, data.len()) };
        }
        for &(offset, addend) in &elf.relocations {
            let at = (USER_START + offset) as *mut usize;
            unsafe { at.write_unaligned(USER_START.wrapping_add(addend)) };
        }
        let entry = USER_START + elf.entry;
        Some(Self { space, entry, next_map: MAP_START, files: Files::new() })
    }

    /// Fresh zeroed memory of at least `len` bytes. Pages mapped before
    /// running out are handed out again by the next call.
    pub fn map(&mut self, len: usize) -> Option<VirtAddr> {
        let start = self.next_map;
        let end = start.checked_add(len.next_multiple_of(PAGE_SIZE))?;
        if end > USER_END - STACK_SIZE {
            return None;
        }
        for page in pages(start, end - start) {
            self.space.map_zeroed(page)?;
        }
        self.next_map = end;
        Some(start)
    }

    pub fn run(self) -> ! {
        let entry = self.entry;
        *CURRENT.get() = Some(self);
        arch::enter_user(entry, USER_END)
    }
}

pub fn is_user(va: VirtAddr) -> bool {
    (USER_START..USER_END).contains(&va)
}

pub fn current() -> &'static mut Process {
    CURRENT.get().as_mut().expect("no process")
}

pub fn exit(code: i32) -> ! {
    println!("process exited with code {code}");
    arch::power_off()
}
