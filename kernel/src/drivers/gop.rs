//! UEFI's graphics output protocol: the framebuffer the firmware set up,
//! which stays when boot services are left.

use crate::display::{Color, Framebuffer};
use crate::uefi::{self, Guid};

const GUID: Guid = Guid(
    0x9042_a9de,
    0x23dc,
    0x4a38,
    [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
);
/// Blue, green, red and a reserved byte: XRGB8888 read as a u32.
const BGR_RESERVED: u32 = 1;

#[repr(C)]
struct GraphicsOutput {
    _query_mode: usize,
    _set_mode: usize,
    _blt: usize,
    mode: &'static Mode,
}

#[repr(C)]
struct Mode {
    max_mode: u32,
    mode: u32,
    info: &'static ModeInfo,
    info_size: usize,
    frame_buffer_base: u64,
    frame_buffer_size: usize,
}

#[repr(C)]
struct ModeInfo {
    version: u32,
    width: u32,
    height: u32,
    pixel_format: u32,
    pixel_masks: [u32; 4],
    pixels_per_scan_line: u32,
}

/// The firmware's current mode, if its pixels are XRGB8888.
pub fn setup() -> Option<Framebuffer> {
    let output = uefi::locate_protocol(&GUID)? as *const GraphicsOutput;
    let mode = unsafe { (*output).mode };
    if mode.info.pixel_format != BGR_RESERVED {
        return None;
    }
    let base = mode.frame_buffer_base as *mut Color;
    let len = mode.frame_buffer_size / size_of::<Color>();
    let pixels = unsafe { core::slice::from_raw_parts_mut(base, len) };
    let size = (mode.info.width as usize, mode.info.height as usize);
    Some(Framebuffer::new(pixels, size, mode.info.pixels_per_scan_line as usize))
}
