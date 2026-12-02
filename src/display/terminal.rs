//! Text on a framebuffer, from a given pixel row down: a grid of glyphs,
//! a cell's width in from the sides, written like a teletype, which
//! scrolls up when the last line is full.

use super::{Color, Framebuffer, font};
use alloc::vec;
use alloc::vec::Vec;

pub struct Terminal {
    fb: Framebuffer,
    top: usize,
    /// Screen pixels per font pixel, so text stays readable on large
    /// screens.
    scale: usize,
    ink: Color,
    paper: Color,
    columns: usize,
    /// Row after row.
    cells: Vec<font::Glyph>,
    /// The cell the next glyph goes in.
    cursor: usize,
}

impl Terminal {
    pub fn new(fb: Framebuffer, top: usize, ink: Color, paper: Color) -> Self {
        let (width, height) = fb.size;
        let scale = 1 + height / 1000;
        let columns = width / (font::WIDTH * scale) - 2;
        let rows = (height - top) / (font::HEIGHT * scale);
        let cells = vec![font::find(' '); columns * rows];
        let mut terminal = Self { fb, top, scale, ink, paper, columns, cells, cursor: 0 };
        terminal.redraw();
        terminal
    }

    fn draw(&mut self, cell: usize) {
        let s = self.scale;
        let x = (cell % self.columns + 1) * font::WIDTH * s;
        let y = self.top + cell / self.columns * font::HEIGHT * s;
        for (dy, row) in font::rows(self.cells[cell]).iter().enumerate() {
            for dx in 0..font::WIDTH {
                let color = if row << dx & 0x80 != 0 { self.ink } else { self.paper };
                self.fb.fill((x + dx * s, y + dy * s), (s, s), color);
            }
        }
    }

    fn redraw(&mut self) {
        for cell in 0..self.cells.len() {
            self.draw(cell);
        }
    }

    /// Scrolls a line up if the cursor is past the last cell.
    fn make_room(&mut self) {
        if self.cursor == self.cells.len() {
            self.cells.copy_within(self.columns.., 0);
            let last = self.cells.len() - self.columns;
            self.cells[last..].fill(font::find(' '));
            self.cursor = last;
            self.redraw();
        }
    }

    fn put(&mut self, glyph: font::Glyph) {
        self.make_room();
        self.cells[self.cursor] = glyph;
        self.draw(self.cursor);
        self.cursor += 1;
    }

    fn new_line(&mut self) {
        self.make_room();
        self.cursor = (self.cursor / self.columns + 1) * self.columns;
    }

    /// Writes `text`, skipping control characters other than newlines.
    pub fn write(&mut self, text: &str) {
        for c in text.chars() {
            match c {
                '\n' => self.new_line(),
                c if c.is_control() => {}
                c => self.put(font::find(c)),
            }
        }
    }
}
