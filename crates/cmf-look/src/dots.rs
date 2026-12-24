//! Dot-matrix digits as the stock timer, stopwatch and time picker draw them: 5x7 round dots that touch, on a
//! `pitch`-px grid. At the stock size (pitch 7) a digit is 35 x 49 px and the next one starts 43 px on.
//! Rendered into an app's RGB565 buffer on black, for [`cmf_wp2_app::lv::Batch::set_image`].

/// The stock readout's pitch (timer, stopwatch, the picker's selected row) and the picker's other rows.
pub const PITCH: i32 = 7;
pub const SMALL: i32 = 5;

/// Room for `n` pixels that start on a 64-byte boundary, wherever the buffer lands: `n` and 32 spare. The watch's
/// display engine reads image pixels from 64-byte boundaries (the emulator stops on unaligned ones), and the loader
/// places an app only 8-byte aligned, so a declared alignment is not kept at run time; [`aligned`] finds the
/// boundary when the app runs.
pub const fn room(n: usize) -> usize {
    n + SLACK
}

const SLACK: usize = 32;

/// A buffer for a [`crate::Readout`]: declare it `static mut` with `N = room(pixels)` and hand its `0` to one readout.
pub struct Pixels<const N: usize>(pub [u16; N]);

impl<const N: usize> Pixels<N> {
    pub const fn new() -> Self {
        Pixels([0; N])
    }
}

/// The part of `raw` from its first 64-byte boundary on (at most 31 pixels in). The address is read at run time:
/// the compiler would otherwise take a declared alignment as given and drop the offset.
pub fn aligned(raw: &mut [u16]) -> &mut [u16] {
    let at = core::hint::black_box(raw.as_ptr() as usize);
    let skip = ((64 - at % 64) % 64) / 2;
    let skip = skip.min(raw.len());
    &mut raw[skip..]
}

/// One glyph: 7 rows, bit 4 the left column.
fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c {
        '0' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x0E, 0x11, 0x01, 0x06, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x04, 0x04, 0x04],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        _ => return None,
    })
}

/// Where each char's dots go: (lead space, dot columns, trail space). A digit is 5 columns and a gap of
/// `pitch + 1`; the colon and the period one column each, spaced as the stock timer and stopwatch space them.
fn slot(c: char, p: i32) -> (i32, i32, i32) {
    match c {
        ':' => (2 * p - 3, 1, 2 * p + 2),
        '.' => (p + 1, 1, 2 * p + 3),
        ' ' => (0, 0, 6 * p + 1),
        _ => (0, 5, p + 1),
    }
}

/// Width of `text` at `pitch`, without the gap after the last char.
pub fn width(text: &str, p: i32) -> i32 {
    let mut w = 0;
    let mut last_trail = 0;
    for c in text.chars() {
        let (lead, cols, trail) = slot(c, p);
        w += lead + cols * p + trail;
        last_trail = trail;
    }
    w - last_trail
}

pub const fn height(p: i32) -> i32 {
    7 * p
}

/// `c` at `cover` sixteenths over black.
fn shade(c: u16, cover: u32) -> u16 {
    if cover >= 16 {
        return c;
    }
    let r = (u32::from(c >> 11) * cover / 16) as u16;
    let g = (u32::from(c >> 5 & 63) * cover / 16) as u16;
    let b = (u32::from(c & 31) * cover / 16) as u16;
    r << 11 | g << 5 | b
}

/// Draws `text` in `color` into `px` (`w` px per row), black elsewhere, and returns its size. `fade` dims the rows
/// away from one edge as the picker's rows above (`Some(true)`: the top fades) and below (`Some(false)`) the
/// selected one. Chars without a glyph are left out. Stops at the buffer's edge.
pub fn render(px: &mut [u16], w: i32, text: &str, p: i32, color: u16, fade: Option<bool>) -> (i32, i32) {
    render_by(px, w, text, p, |_| color, fade)
}

/// As [`render`], with each char's color from `color(i)`, `i` its index in `text`: the stock alarm picker draws the
/// column the crown turns in the accent and the other in white.
pub fn render_by(
    px: &mut [u16],
    w: i32,
    text: &str,
    p: i32,
    color: impl Fn(usize) -> u16,
    fade: Option<bool>,
) -> (i32, i32) {
    let h = height(p).min(px.len() as i32 / w.max(1));
    px.iter_mut().for_each(|v| *v = 0);
    // a dot is a disc of diameter `p` (they touch, as the stock ones do), 4x4 samples per pixel
    let d2 = p * p * 16; // (p/2)^2 in 1/8 px units squared: (4p)^2
    let mut x0 = 0;
    for (ci, c) in text.chars().enumerate() {
        let color = color(ci);
        let (lead, cols, trail) = slot(c, p);
        x0 += lead;
        let rows: [u8; 7] = match c {
            ':' => [0, 0, 1, 0, 0, 1, 0],
            '.' => [0, 0, 0, 0, 0, 0, 1],
            _ => glyph(c).unwrap_or([0; 7]),
        };
        for (row, bits) in rows.iter().enumerate() {
            for col in 0..cols {
                if bits >> (cols - 1 - col) & 1 == 0 {
                    continue;
                }
                let (dx, dy) = (x0 + col * p, row as i32 * p);
                for y in dy..(dy + p).min(h) {
                    for x in dx..(dx + p).min(w) {
                        let mut n = 0;
                        for sy in 0..4 {
                            for sx in 0..4 {
                                // offsets from the dot's centre, in 1/8 px
                                let ox = (x - dx) * 8 + sx * 2 + 1 - 4 * p;
                                let oy = (y - dy) * 8 + sy * 2 + 1 - 4 * p;
                                n += u32::from(ox * ox + oy * oy <= d2);
                            }
                        }
                        let k = match fade {
                            None => 16,
                            // 15/16 next to the selected row down to 3/16 at the far edge
                            Some(top) => {
                                let from_near = if top { h - 1 - y } else { y };
                                (15 - from_near * 12 / h.max(1)) as u32
                            }
                        };
                        let i = (y * w + x) as usize;
                        px[i] = shade(color, n * k / 16);
                    }
                }
            }
        }
        x0 += cols * p + trail;
    }
    (width(text, p).min(w), h)
}

/// Where each char of `text` sits at `pitch`: (its index, its left x, its dot width). The x of a char past the
/// buffer is still given.
pub fn spans(text: &str, p: i32) -> impl Iterator<Item = (usize, i32, i32)> + '_ {
    let mut x0 = 0;
    text.chars().enumerate().map(move |(i, c)| {
        let (lead, cols, trail) = slot(c, p);
        let x = x0 + lead;
        x0 = x + cols * p + trail;
        (i, x, cols * p)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec;

    #[test]
    fn aligned_starts_on_a_boundary_wherever_the_buffer_is() {
        let mut raw = vec![0u16; room(100) + 8];
        for start in 0..8 {
            let a = aligned(&mut raw[start..]);
            assert_eq!(a.as_ptr() as usize % 64, 0);
            assert!(a.len() >= 100);
        }
    }

    #[test]
    fn spans_follow_the_stock_spacing() {
        let s: std::vec::Vec<_> = spans("04:12", PITCH).collect();
        assert_eq!(s[0], (0, 0, 35));
        assert_eq!(s[1], (1, 43, 35));
        // across the colon, 42 px from a digit's end to the next, as width("00:00") has it
        assert_eq!(s[3].1, 78 + 42);
        assert_eq!(s[4].1, s[3].1 + 43);
    }

    #[test]
    fn a_char_in_its_own_color() {
        let w = width("00", PITCH);
        let mut px = vec![0u16; (w * height(PITCH)) as usize];
        render_by(&mut px, w, "00", PITCH, |i| if i == 0 { 0xF800 } else { 0x001F }, None);
        // the middle of the left dot of the top row of each digit
        let at = |x: i32, y: i32| px[(y * w + x) as usize];
        assert_eq!(at(7 + 3, 3), 0xF800);
        assert_eq!(at(43 + 7 + 3, 3), 0x001F);
    }

    #[test]
    fn stock_spacing() {
        // the stock timer "00:02:57": digits 35 px, the next 43 px on, 43 px from a digit's end to the next across a colon
        assert_eq!(width("0", PITCH), 35);
        assert_eq!(width("00", PITCH), 78);
        assert_eq!(width("00:00", PITCH), 78 + 42 + 78);
        assert_eq!(height(PITCH), 49);
        // the stopwatch's period: 40 px between the digits
        assert_eq!(width("0.0", PITCH), 35 + 40 + 35);
    }

    #[test]
    fn draws_round_dots_that_touch() {
        let w = 120;
        let mut px = vec![0u16; (w * 49) as usize];
        let (dw, dh) = render(&mut px, w, "0", PITCH, 0xFFFF, None);
        assert_eq!((dw, dh), (35, 49));
        let at = |x: i32, y: i32| px[(y * w + x) as usize];
        // the top-left dot of "0" is off, the next one on, full at its centre, dark at its corner
        assert_eq!(at(3, 3), 0);
        assert_eq!(at(7 + 3, 3), 0xFFFF);
        assert_eq!(at(7, 0), 0);
        // nothing past the glyph
        assert!(px.iter().enumerate().all(|(i, &v)| v == 0 || (i as i32 % w) < 35));
    }

    #[test]
    fn fades_away_from_the_selected_row() {
        let w = 40;
        let mut px = vec![0u16; (w * 35) as usize];
        render(&mut px, w, "8", SMALL, 0xFFFF, Some(true));
        let lum = |y: i32| px[(y * w + 7 + 2) as usize] >> 11;
        // the middle column dot of the top row is dimmer than the one of the bottom row
        assert!(lum(2) < lum(32), "{} {}", lum(2), lum(32));
    }

    #[test]
    fn stays_in_a_small_buffer() {
        let mut px = vec![0u16; 50 * 10];
        let (dw, dh) = render(&mut px, 50, "88:88", PITCH, 0xFFFF, None);
        assert_eq!((dw, dh), (50, 10));
    }
}
