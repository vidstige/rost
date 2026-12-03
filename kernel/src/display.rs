//! The display, as a linear framebuffer: memory the hardware scans out,
//! one 32-bit pixel each. Drivers only find the display and hand over its
//! framebuffer; drawing needs no driver.

mod font;
pub mod terminal;

/// 0xRRGGBB, stored as XRGB8888.
pub type Color = u32;
pub type Point = (usize, usize);
pub type Size = (usize, usize);

pub struct Framebuffer {
    pixels: &'static mut [Color],
    pub size: Size,
    /// Pixels from the start of one row to the next.
    stride: usize,
}

impl Framebuffer {
    pub fn new(pixels: &'static mut [Color], size: Size, stride: usize) -> Self {
        assert!(size.0 <= stride && pixels.len() >= stride * size.1);
        Self { pixels, size, stride }
    }

    /// Fills a rectangle, clipped to the screen.
    pub fn fill(&mut self, (x, y): Point, (w, h): Size, color: Color) {
        let (x1, y1) = ((x + w).min(self.size.0), (y + h).min(self.size.1));
        for row in self.pixels.chunks_mut(self.stride).take(y1).skip(y) {
            row[x.min(x1)..x1].fill(color);
        }
    }
}

/// The first display a driver finds.
pub fn find() -> Option<Framebuffer> {
    crate::drivers::gop::setup()
}
