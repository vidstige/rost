//! The Swedish keyboard layout: characters of USB HID key usages. Dead
//! keys type their accent at once.

const CTRL: u8 = 0x11;
const SHIFT: u8 = 0x22;
const ALT_GR: u8 = 0x40;
const A: u8 = 0x04;
const Z: u8 = 0x1d;

/// Keys besides letters: the usage, then the key alone, with shift and
/// with AltGr.
const KEYS: [(u8, &str); 28] = [
    (0x1e, "1!"),
    (0x1f, "2\"@"),
    (0x20, "3#£"),
    (0x21, "4¤$"),
    (0x22, "5%€"),
    (0x23, "6&"),
    (0x24, "7/{"),
    (0x25, "8(["),
    (0x26, "9)]"),
    (0x27, "0=}"),
    (0x28, "\n\n"),
    (0x29, "\x1b\x1b"),
    (0x2a, "\x08\x08"),
    (0x2b, "\t\t"),
    (0x2c, "  "),
    (0x2d, "+?\\"),
    (0x2e, "´`"),
    (0x2f, "åÅ"),
    (0x30, "¨^~"),
    (0x31, "'*"),
    (0x32, "'*"),
    (0x33, "öÖ"),
    (0x34, "äÄ"),
    (0x35, "§½"),
    (0x36, ",;"),
    (0x37, ".:"),
    (0x38, "-_"),
    (0x64, "<>|"),
];

/// The character of key `usage` with `modifiers` held, as a boot report
/// gives them. Ctrl with a letter gives its control character.
pub fn char(usage: u8, modifiers: u8) -> Option<char> {
    let shift = modifiers & SHIFT != 0;
    if (A..=Z).contains(&usage) {
        let c = b'a' + usage - A;
        let c = if modifiers & CTRL != 0 {
            c & 0x1f
        } else if shift {
            c.to_ascii_uppercase()
        } else {
            c
        };
        return Some(c as char);
    }
    let level = if modifiers & ALT_GR != 0 { 2 } else { shift as usize };
    KEYS.iter().find(|(u, _)| *u == usage)?.1.chars().nth(level)
}
