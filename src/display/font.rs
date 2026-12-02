//! The console font: Terminus Font in 8×16, a PSF1 file with 256 glyphs
//! and a table of the characters each one shows. See fonts/OFL.txt.

const PSF: &[u8] = include_bytes!("../../fonts/Lat15-Terminus16.psf");
const HEADER: usize = 4;
const GLYPHS: usize = 256;
/// Ends the characters of one glyph in the table.
const NEXT_GLYPH: u16 = 0xffff;
pub const WIDTH: usize = 8;
pub const HEIGHT: usize = 16;

pub type Glyph = u8;

/// The glyph showing `c`, or else '?'.
pub fn find(c: char) -> Glyph {
    let table = PSF[HEADER + GLYPHS * HEIGHT..].chunks(2);
    let mut glyph = 0;
    for code in table.map(|b| u16::from_le_bytes([b[0], b[1]])) {
        match code {
            NEXT_GLYPH => glyph += 1,
            code if code as u32 == c as u32 => return glyph,
            _ => {}
        }
    }
    b'?'
}

/// A glyph's rows, top first, a byte each with the leftmost pixel in
/// the highest bit.
pub fn rows(glyph: Glyph) -> &'static [u8] {
    let start = HEADER + glyph as usize * HEIGHT;
    &PSF[start..start + HEIGHT]
}
