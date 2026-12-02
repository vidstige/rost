//! Booting from UEFI firmware, as a UEFI application. The kernel takes
//! memory and the display from the firmware's boot services, leaves
//! them, and keeps the runtime services to power off.

use crate::global::Global;
use crate::{arch, display, frames, heap};
use alloc::vec;
use core::ffi::c_void;
use core::ops::Range;
use core::ptr::null;

pub type Handle = *const c_void;
pub type Status = usize;

const SUCCESS: Status = 0;
const ALLOCATE_ANY_PAGES: u32 = 0;
const LOADER_DATA: u32 = 2;
const RESET_SHUTDOWN: u32 = 2;
/// UEFI pages are 4 KiB whatever the architecture.
const UEFI_PAGE_SIZE: usize = 4096;

const HEAP_SIZE: usize = 32 << 20;
const FRAMES_SIZE: usize = 128 << 20;
const MEMORY_MAP_SIZE: usize = 64 << 10;

#[repr(C)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

#[repr(C)]
struct Header {
    signature: u64,
    revision: u32,
    size: u32,
    crc32: u32,
    reserved: u32,
}

#[repr(C)]
pub struct SystemTable {
    header: Header,
    firmware_vendor: *const u16,
    firmware_revision: u32,
    /// Handles and protocols of the text console's in, out and error.
    console: [usize; 6],
    runtime: &'static RuntimeServices,
    boot: &'static BootServices,
}

/// Only the services used; the arrays skip the rest, in table order.
#[repr(C)]
struct BootServices {
    header: Header,
    _tpl: [usize; 2],
    allocate_pages: unsafe extern "efiapi" fn(u32, u32, usize, &mut u64) -> Status,
    _free_pages: usize,
    get_memory_map: unsafe extern "efiapi" fn(
        &mut usize,
        *mut u8,
        &mut usize,
        &mut usize,
        &mut u32,
    ) -> Status,
    _pool_to_unload_image: [usize; 21],
    exit_boot_services: unsafe extern "efiapi" fn(Handle, usize) -> Status,
    _monotonic_count_to_locate_handle_buffer: [usize; 10],
    locate_protocol: unsafe extern "efiapi" fn(&Guid, *const c_void, &mut *const c_void) -> Status,
}

#[repr(C)]
struct RuntimeServices {
    header: Header,
    _time_to_monotonic_count: [usize; 10],
    reset_system: unsafe extern "efiapi" fn(u32, Status, usize, *const c_void) -> !,
}

static BOOT: Global<Option<&'static BootServices>> = Global::new(None);
static RUNTIME: Global<Option<&'static RuntimeServices>> = Global::new(None);

fn boot() -> &'static BootServices {
    BOOT.get().expect("boot services are gone")
}

fn allocate(size: usize) -> Range<usize> {
    let mut at = 0;
    let pages = size / UEFI_PAGE_SIZE;
    let status = unsafe { (boot().allocate_pages)(ALLOCATE_ANY_PAGES, LOADER_DATA, pages, &mut at) };
    assert_eq!(status, SUCCESS, "allocate {size} bytes");
    at as usize..at as usize + size
}

/// The firmware's instance of a protocol, while boot services last.
pub fn locate_protocol(guid: &Guid) -> Option<*const c_void> {
    let mut protocol = null();
    let status = unsafe { (boot().locate_protocol)(guid, null(), &mut protocol) };
    (status == SUCCESS).then_some(protocol)
}

fn exit_boot_services(image: Handle) {
    let mut map = vec![0u8; MEMORY_MAP_SIZE];
    // Leaving takes the key of the current memory map, which changes
    // whenever the map does, so retry until it holds.
    loop {
        let (mut size, mut key, mut descriptor_size, mut version) = (map.len(), 0, 0, 0);
        let status = unsafe {
            (boot().get_memory_map)(
                &mut size,
                map.as_mut_ptr(),
                &mut key,
                &mut descriptor_size,
                &mut version,
            )
        };
        assert_eq!(status, SUCCESS, "get memory map");
        if unsafe { (boot().exit_boot_services)(image, key) } == SUCCESS {
            break;
        }
    }
    *BOOT.get() = None;
}

pub fn power_off() -> ! {
    let runtime = RUNTIME.get().expect("no runtime services");
    unsafe { (runtime.reset_system)(RESET_SHUTDOWN, SUCCESS, 0, null()) }
}

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: Handle, system: &'static SystemTable) -> Status {
    arch::init_console();
    *BOOT.get() = Some(system.boot);
    *RUNTIME.get() = Some(system.runtime);
    heap::init(allocate(HEAP_SIZE));
    frames::init(allocate(FRAMES_SIZE));
    let display = display::find();
    exit_boot_services(image);
    arch::init();
    crate::kmain(display)
}
