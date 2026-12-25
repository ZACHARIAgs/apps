//! The line icons of the stock round and pill buttons (cancel, confirm, plus, minus, back, next, alert), drawn by
//! this crate as 36 x 36 RGB565 images: 4 px strokes with round ends and a soft edge, in one color on the button's
//! fill. Opaque on purpose: the emulator stops on RGB565 + A8 images (SDK `docs/emoji.md`), and a glyph always
//! sits on a known fill.

/// Side of a glyph image.
pub const SIZE: i32 = 36;
const STROKE: i32 = 4;
const PIXELS: usize = (SIZE * SIZE) as usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Glyph {
    /// The stock confirm screen's left button: an X.
    Cancel,
    /// Its right button, and the picker's pill: a check mark.
    Confirm,
    Plus,
    Minus,
    /// A chevron pointing left.
    Back,
    /// A chevron pointing right.
    Next,
    /// An exclamation mark, for an error state.
    Alert,
}

/// Strokes of a glyph as (x0, y0, x1, y1) in the 36 px box; (0, 0, 0, 0) ends the list early.
fn strokes(g: Glyph) -> [(i32, i32, i32, i32); 3] {
    match g {
        // stock X: 30 px across, centred
        Glyph::Cancel => [(5, 5, 31, 31), (31, 5, 5, 31), (0, 0, 0, 0)],
        // stock check: 34 x 25 px
        Glyph::Confirm => [(3, 19, 12, 28), (12, 28, 33, 7), (0, 0, 0, 0)],
        Glyph::Plus => [(18, 5, 18, 31), (5, 18, 31, 18), (0, 0, 0, 0)],
        Glyph::Minus => [(5, 18, 31, 18), (0, 0, 0, 0), (0, 0, 0, 0)],
        Glyph::Back => [(22, 6, 10, 18), (10, 18, 22, 30), (0, 0, 0, 0)],
        Glyph::Next => [(14, 6, 26, 18), (26, 18, 14, 30), (0, 0, 0, 0)],
        Glyph::Alert => [(18, 4, 18, 22), (18, 31, 18, 31), (0, 0, 0, 0)],
    }
}

/// Whether the point (in 1/8 px) is within `STROKE / 2` of the segment.
fn inside(px: i32, py: i32, s: (i32, i32, i32, i32)) -> bool {
    let (ax, ay, bx, by) = (s.0 * 8, s.1 * 8, s.2 * 8, s.3 * 8);
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy);
    let t = if len2 == 0 { 0 } else { (i64::from(px - ax) * i64::from(dx) + i64::from(py - ay) * i64::from(dy)).clamp(0, len2) };
    // closest point, scaled by len2
    let (cx, cy) = (
        i64::from(ax) * len2.max(1) + t * i64::from(dx),
        i64::from(ay) * len2.max(1) + t * i64::from(dy),
    );
    let l = len2.max(1);
    let (ex, ey) = (i64::from(px) * l - cx, i64::from(py) * l - cy);
    let r = i64::from(STROKE * 4); // STROKE / 2 px in 1/8 px
    ex * ex + ey * ey <= r * r * l * l
}

/// `ink` over `fill` at `cover` sixteenths, per RGB565 channel.
fn mix(fill: u16, ink: u16, cover: u32) -> u16 {
    let ch = |shift: u16, mask: u16| {
        let (f, i) = (u32::from(fill >> shift & mask), u32::from(ink >> shift & mask));
        ((f * (16 - cover) + i * cover + 8) / 16) as u16 & mask
    };
    ch(11, 31) << 11 | ch(5, 63) << 5 | ch(0, 31)
}

/// Renders `g` in `ink` on `fill` into `out`.
pub fn render(g: Glyph, fill: u16, ink: u16, out: &mut [u16]) {
    let s = strokes(g);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut n = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let (px, py) = (x * 8 + sx * 2 + 1, y * 8 + sy * 2 + 1);
                    n += u32::from(s.iter().filter(|t| **t != (0, 0, 0, 0)).any(|t| inside(px, py, *t)));
                }
            }
            out[(y * SIZE + x) as usize] = mix(fill, ink, n);
        }
    }
}

/// One glyph image (36 x 36 RGB565, 2.6 KiB) and what it shows. Its pixels start on a 64-byte boundary, as the
/// stock icons do (the emulator's display engine stops on unaligned pixels, SDK `docs/recon.md`): found at run time
/// by [`crate::dots::aligned`], since the loader places an app only 8-byte aligned.
pub struct Slot {
    px: [u16; crate::dots::room(PIXELS)],
    held: Option<(Glyph, u16, u16)>,
}

impl Slot {
    pub const EMPTY: Slot = Slot { px: [0; crate::dots::room(PIXELS)], held: None };
}

/// The app's glyph images: `cmf_look::glyph_slots!(N);` once in the app crate (`main.rs`), N the number of
/// different glyphs (glyph, fill and ink each) it shows in a run. Each costs 2.6 KiB of the app image, so an app
/// pays only for the buttons it has. A kit button past the N-th different one fails with `-22`; a host test that
/// builds every screen finds that. N may be 0 for an app without kit buttons.
#[macro_export]
macro_rules! glyph_slots {
    ($n:expr) => {
        #[unsafe(no_mangle)]
        static mut CMF_LOOK_GLYPH_SLOTS: [$crate::glyph::Slot; $n] = [const { $crate::glyph::Slot::EMPTY }; $n];
        #[unsafe(no_mangle)]
        static CMF_LOOK_GLYPH_COUNT: usize = $n;
    };
}

unsafe extern "Rust" {
    static mut CMF_LOOK_GLYPH_SLOTS: [Slot; 0];
    static CMF_LOOK_GLYPH_COUNT: usize;
}

/// The pixels of `g` in `ink` on `fill`, drawn on first use and kept for the app's run (36 x 36, for
/// `set_image`). `None` once the app's [`glyph_slots!`] are all taken by other glyphs.
pub fn pixels(g: Glyph, fill: u16, ink: u16) -> Option<&'static [u16]> {
    let key = Some((g, fill, ink));
    // SAFETY: the app defines CMF_LOOK_GLYPH_SLOTS with CMF_LOOK_GLYPH_COUNT slots (glyph_slots!); an app has one
    // thread, and a slot is written once, before its first reference is handed out
    unsafe {
        let base = core::ptr::addr_of_mut!(CMF_LOOK_GLYPH_SLOTS) as *mut Slot;
        let slots = core::slice::from_raw_parts_mut(base, CMF_LOOK_GLYPH_COUNT);
        let i = match slots.iter().position(|s| s.held == key) {
            Some(i) => i,
            None => {
                let i = slots.iter().position(|s| s.held.is_none())?;
                render(g, fill, ink, crate::dots::aligned(&mut slots[i].px));
                slots[i].held = key;
                i
            }
        };
        Some(&crate::dots::aligned(&mut slots[i].px)[..PIXELS])
    }
}

/// Frees the glyph images drawn in color `c` (as fill or ink): call it with the old accent when the accent changed
/// (on RESUME), before setting the buttons' glyphs again, so the new accent's images take the old ones' slots.
pub fn release_color(c: u16) {
    // SAFETY: as in `pixels`
    unsafe {
        let base = core::ptr::addr_of_mut!(CMF_LOOK_GLYPH_SLOTS) as *mut Slot;
        for s in core::slice::from_raw_parts_mut(base, CMF_LOOK_GLYPH_COUNT) {
            if s.held.is_some_and(|(_, f, i)| f == c || i == c) {
                s.held = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec;

    /// How much of the ink each pixel has, 0..=255, for white on black.
    fn alpha(g: Glyph) -> std::vec::Vec<u8> {
        let mut out = vec![0u16; PIXELS];
        render(g, 0, 0xFFFF, &mut out);
        out.iter().map(|p| ((p >> 11) * 255 / 31) as u8).collect()
    }

    fn bbox(a: &[u8]) -> (i32, i32, i32, i32) {
        let lit: std::vec::Vec<(i32, i32)> =
            (0..SIZE * SIZE).filter(|i| a[*i as usize] > 127).map(|i| (i % SIZE, i / SIZE)).collect();
        let xs = lit.iter().map(|p| p.0);
        let ys = lit.iter().map(|p| p.1);
        (xs.clone().min().unwrap(), ys.clone().min().unwrap(), xs.max().unwrap(), ys.max().unwrap())
    }

    #[test]
    fn stock_sizes() {
        // the stock X is 30 px across, the check 34 x 25 (measured in the emulator)
        let (x0, y0, x1, y1) = bbox(&alpha(Glyph::Cancel));
        assert!((29..=32).contains(&(x1 - x0 + 1)) && (29..=32).contains(&(y1 - y0 + 1)), "{x0} {y0} {x1} {y1}");
        let (x0, y0, x1, y1) = bbox(&alpha(Glyph::Confirm));
        assert!((33..=36).contains(&(x1 - x0 + 1)) && (24..=27).contains(&(y1 - y0 + 1)), "{x0} {y0} {x1} {y1}");
    }

    #[test]
    fn soft_edges_and_white() {
        let a = alpha(Glyph::Minus);
        // full in the stroke, a partial edge, nothing away from it
        assert_eq!(a[(18 * SIZE + 18) as usize], 255);
        assert!(a.iter().any(|v| *v > 0 && *v < 255));
        assert_eq!(a[(5 * SIZE + 18) as usize], 0);
        // on a fill: the fill where there is no stroke, the ink in it
        let mut out = vec![0u16; PIXELS];
        render(Glyph::Minus, 0x3186, 0xF79E, &mut out);
        assert_eq!(out[0], 0x3186);
        assert_eq!(out[(18 * SIZE + 18) as usize], 0xF79E);
    }

    #[test]
    fn aligned_and_kept() {
        let px = pixels(Glyph::Cancel, 0x3186, 0xF79E).unwrap();
        assert_eq!(px.as_ptr() as usize % 64, 0);
        assert_eq!(pixels(Glyph::Cancel, 0x3186, 0xF79E).unwrap().as_ptr(), px.as_ptr());
        assert_ne!(pixels(Glyph::Cancel, 0x3186, 0x5AEB).unwrap().as_ptr(), px.as_ptr());
    }

    #[test]
    fn every_glyph_draws_something() {
        for g in [Glyph::Cancel, Glyph::Confirm, Glyph::Plus, Glyph::Minus, Glyph::Back, Glyph::Next, Glyph::Alert] {
            assert!(alpha(g).iter().filter(|v| **v > 127).count() > 40, "{g:?}");
        }
    }
}
