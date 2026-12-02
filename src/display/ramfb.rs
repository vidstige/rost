//! QEMU's ramfb: a framebuffer in guest memory that QEMU shows, set up by
//! writing its configuration to the fw_cfg file "etc/ramfb".

use super::{Color, Framebuffer, Size, pixels};
use crate::fw_cfg;

const XRGB8888: u32 = u32::from_le_bytes(*b"XR24");

pub fn setup(size: Size) -> Option<Framebuffer> {
    let key = fw_cfg::find("etc/ramfb")?;
    let (width, height) = size;
    let pixels = pixels(width * height);
    let config = [
        &(pixels.as_ptr() as u64).to_be_bytes()[..],
        &XRGB8888.to_be_bytes(),
        &0u32.to_be_bytes(),
        &(width as u32).to_be_bytes(),
        &(height as u32).to_be_bytes(),
        &((width * size_of::<Color>()) as u32).to_be_bytes(),
    ]
    .concat();
    fw_cfg::write(key, &config)?;
    Some(Framebuffer::new(pixels, size, width))
}
