//! Text on a framebuffer, from a given pixel row down: a grid of glyphs,
//! a cell's width in from the sides, written like a teletype, which
//! scrolls up when the last line is full. The cursor shows as an inverted
//! cell.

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

    fn draw(&mut self, cell: usize, inverted: bool) {
        let (ink, paper) = if inverted { (self.paper, self.ink) } else { (self.ink, self.paper) };
        let s = self.scale;
        let x = (cell % self.columns + 1) * font::WIDTH * s;
        let y = self.top + cell / self.columns * font::HEIGHT * s;
        for (dy, row) in font::rows(self.cells[cell]).iter().enumerate() {
            for dx in 0..font::WIDTH {
                let color = if row << dx & 0x80 != 0 { ink } else { paper };
                self.fb.fill((x + dx * s, y + dy * s), (s, s), color);
            }
        }
    }

    fn redraw(&mut self) {
        for cell in 0..self.cells.len() {
            self.draw(cell, false);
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
        self.draw(self.cursor, false);
        self.cursor += 1;
    }

    fn new_line(&mut self) {
        self.make_room();
        self.cursor = (self.cursor / self.columns + 1) * self.columns;
    }

    /// Unless the cursor waits past the last cell for a scroll.
    fn show_cursor(&mut self, shown: bool) {
        if self.cursor < self.cells.len() {
            self.draw(self.cursor, shown);
        }
    }

    /// Writes `text`, skipping control characters other than newlines
    /// and backspace, which moves the cursor back.
    pub fn write(&mut self, text: &str) {
        self.show_cursor(false);
        for c in text.chars() {
            match c {
                '\n' => self.new_line(),
                '\u{8}' => self.cursor = self.cursor.saturating_sub(1),
                c if c.is_control() => {}
                c => self.put(font::find(c)),
            }
        }
        self.show_cursor(true);
    }
}
