//! The same look drawn in pixels, for canvas apps (`cmf-wp2-ui`, feature `canvas`). An app can't show LVGL and the
//! framebuffer in one run (the first LVGL batch hides the framebuffer, SDK `docs/app-guide.md`, "LVGL or
//! `cmf-wp2-ui`?"), so a canvas app draws these: the kit's pieces at the kit's sizes and colors, with its glyphs and
//! dot digits, on a `Surface`. Text is `cmf_wp2_ui::font`, the system font's family. A glyph or a dot digit is drawn
//! through one scratch buffer of its size, so an app pays only for the kind it uses.

use crate::{self as kit, Glyph, dots, glyph};
use cmf_wp2_ui::color::Rgb;
use cmf_wp2_ui::{C, Surface, draw, font};

pub fn rgb(c: i32) -> Rgb {
    Rgb::from565(c as u16)
}

/// Copies a `w` x `h` block of pixels to (x, y), one rect per run of one color.
pub fn blit(s: &mut impl Surface, x: i32, y: i32, px: &[u16], w: i32, h: i32) {
    blit_from(s, x, y, px, w, 0, w, h);
}

/// [`blit`] of columns `from..from + w` of a block `stride` px wide.
#[allow(clippy::too_many_arguments)]
fn blit_from(s: &mut impl Surface, x: i32, y: i32, px: &[u16], stride: i32, from_x: i32, w: i32, h: i32) {
    for row in 0..h {
        let line = &px[(row * stride + from_x) as usize..(row * stride + from_x + w) as usize];
        let mut from = 0;
        while from < w {
            let c = line[from as usize];
            let mut to = from + 1;
            while to < w && line[to as usize] == c {
                to += 1;
            }
            s.rect(x + from, y + row, to - from, 1, c);
            from = to;
        }
    }
}

/// Draws through to `S`, cut to the round panel.
pub struct Round<'a, S: Surface>(pub &'a mut S);

impl<S: Surface> Surface for Round<'_, S> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u16) {
        for row in y.max(0)..(y + h).min(cmf_wp2_ui::SIZE) {
            let (x0, x1) = cmf_wp2_ui::geom::chord(row, row + 1, 0);
            let (from, to) = (x.max(x0), (x + w).min(x1));
            if from < to {
                self.0.rect(from, row, to - from, 1, c);
            }
        }
    }

    fn text(&mut self, x: i32, y: i32, s: &str, c: u16) {
        self.0.text(x, y, s, c);
    }
}

const GLYPH_PX: usize = (glyph::SIZE * glyph::SIZE) as usize;
const DOT_W: i32 = 5 * dots::PITCH + 2 * dots::PITCH + 3;
const DOT_PX: usize = (DOT_W * dots::height(dots::PITCH)) as usize;

/// One glyph at a time.
#[cfg(target_os = "none")]
fn glyph_scratch() -> &'static mut [u16] {
    static mut PX: [u16; GLYPH_PX] = [0; GLYPH_PX];
    // SAFETY: the app has one thread; every user is done with it before it returns
    unsafe { &mut *core::ptr::addr_of_mut!(PX) }
}

/// One dot digit at a time, at most the big pitch.
#[cfg(target_os = "none")]
fn dot_scratch() -> &'static mut [u16] {
    static mut PX: [u16; DOT_PX] = [0; DOT_PX];
    // SAFETY: as above
    unsafe { &mut *core::ptr::addr_of_mut!(PX) }
}

/// On a host (an app's tests, the simulator) tests run on parallel threads: one buffer of each per thread, made once.
#[cfg(not(target_os = "none"))]
mod host {
    extern crate std;
    use std::{boxed::Box, cell::Cell, thread_local, vec};

    thread_local! {
        static GLYPH: Cell<*mut [u16]> = Cell::new(Box::leak(vec![0u16; super::GLYPH_PX].into_boxed_slice()));
        static DOT: Cell<*mut [u16]> = Cell::new(Box::leak(vec![0u16; super::DOT_PX].into_boxed_slice()));
    }

    pub fn glyph() -> &'static mut [u16] {
        // SAFETY: this thread's own buffer; every user is done with it before it returns
        unsafe { &mut *GLYPH.with(Cell::get) }
    }

    pub fn dot() -> &'static mut [u16] {
        // SAFETY: as above
        unsafe { &mut *DOT.with(Cell::get) }
    }
}

#[cfg(not(target_os = "none"))]
use host::{dot as dot_scratch, glyph as glyph_scratch};

/// A glyph in `ink` on `fill`, centred on (cx, cy).
pub fn glyph_at(s: &mut impl Surface, cx: i32, cy: i32, g: Glyph, fill: i32, ink: i32) {
    let px = glyph_scratch();
    glyph::render(g, fill as u16, ink as u16, px);
    blit(s, cx - glyph::SIZE / 2, cy - glyph::SIZE / 2, px, glyph::SIZE, glyph::SIZE);
}

/// The kit's two kinds of button fill and the ink on each.
pub fn colors(accent: Option<i32>) -> (i32, i32) {
    accent.map_or((kit::RAISED, kit::ICON), |a| (a, kit::on_accent(a)))
}

/// The pill at the bottom (the picker's): grey, or filled with `accent`.
pub fn pill(s: &mut impl Surface, accent: Option<i32>, g: Glyph) {
    let (fill, ink) = colors(accent);
    let x = C - 2 - kit::PILL_W / 2;
    draw::rrect(s, x, kit::PILL_TOP, kit::PILL_W, kit::PILL_H, kit::PILL_H / 2, rgb(fill), rgb(kit::BLACK));
    glyph_at(s, C - 2, kit::PILL_TOP + kit::PILL_H / 2, g, fill, ink);
}

/// The pill with a word on it instead of a glyph.
pub fn text_pill(s: &mut impl Surface, accent: Option<i32>, text: &str) {
    let (fill, ink) = colors(accent);
    let x = C - 2 - kit::PILL_W / 2;
    draw::rrect(s, x, kit::PILL_TOP, kit::PILL_W, kit::PILL_H, kit::PILL_H / 2, rgb(fill), rgb(kit::BLACK));
    font::centre(s, C - 2, kit::PILL_TOP + (kit::PILL_H - font::HEIGHT) / 2, text, ink as u16);
}

/// Whether a tap at (x, y) is on the pill.
pub fn on_pill(x: i32, y: i32) -> bool {
    (x - (C - 2)).abs() <= kit::PILL_W / 2 && (kit::PILL_TOP..kit::PILL_TOP + kit::PILL_H).contains(&y)
}

/// A round button of the stock pair: `dx` is `kit::ROUND_LEFT` or `kit::ROUND_RIGHT`.
pub fn round(s: &mut impl Surface, dx: i16, accent: Option<i32>, g: Glyph) {
    let (fill, ink) = colors(accent);
    let (cx, cy) = (C + i32::from(dx), kit::ROUND_TOP + kit::ROUND / 2);
    draw::disc(s, cx, cy, kit::ROUND / 2, rgb(fill), rgb(kit::BLACK));
    glyph_at(s, cx, cy, g, fill, ink);
}

/// Whether a tap at (x, y) is on the round button at `dx`.
pub fn on_round(x: i32, y: i32, dx: i16) -> bool {
    let (ex, ey) = (x - C - i32::from(dx), y - kit::ROUND_TOP - kit::ROUND / 2);
    // the disc's soft edge reaches a pixel past its radius
    ex * ex + ey * ey <= (kit::ROUND / 2 + 1) * (kit::ROUND / 2 + 1)
}

/// Lines of `text` centred on `cx`, wrapped at `w` px, the middle of the block at `mid`, `pitch` apart.
pub fn lines(s: &mut impl Surface, mid: i32, text: &str, w: i32, pitch: i32, c: i32) {
    let mut out = [""; 4];
    let n = font::wrap(text, w, &mut out) as i32;
    let top = mid - (n * pitch - (pitch - font::HEIGHT)) / 2;
    for (i, l) in out.iter().take(n as usize).enumerate() {
        font::centre(s, C, top + i as i32 * pitch, l, c as u16);
    }
}

/// A grey line under the time saying what the screen is about.
pub fn caption(s: &mut impl Surface, text: &str) {
    font::centre(s, C, CAPTION_Y, text, kit::GREY as u16);
}

/// The caption's text top: the middle of the kit's caption line (56 .. 96).
pub const CAPTION_Y: i32 = 76 - font::HEIGHT / 2;

/// The stock empty state: a grey circle with a glyph, a white line under it.
pub fn empty(s: &mut impl Surface, g: Glyph, text: &str) {
    let (cx, cy) = (C - 2, kit::EMPTY_TOP + kit::ROUND / 2);
    draw::disc(s, cx, cy, kit::ROUND / 2, rgb(kit::RAISED), rgb(kit::BLACK));
    glyph_at(s, cx, cy, g, kit::RAISED, kit::ICON);
    lines(s, kit::EMPTY_LABEL, text, kit::ASK_W, LINE, kit::WHITE);
}

/// The stock confirm screen: the question, a grey X on the left, the accent check on the right.
pub fn confirm(s: &mut impl Surface, question: &str, accent: i32) {
    s.rect(0, 0, cmf_wp2_ui::SIZE, cmf_wp2_ui::SIZE, 0);
    lines(s, kit::ASK_MID, question, kit::ASK_W, LINE, kit::WHITE);
    round(s, kit::ROUND_LEFT, None, Glyph::Cancel);
    round(s, kit::ROUND_RIGHT, Some(accent), Glyph::Confirm);
}

/// Line pitch of text in these screens.
pub const LINE: i32 = 28;

/// `text` in the stock dot digits at `pitch`, in `color`, centred, its top at `y`.
pub fn readout(s: &mut impl Surface, y: i32, text: &str, pitch: i32, color: i32) {
    let pitch = pitch.min(dots::PITCH);
    let left = C - dots::width(text, pitch) / 2;
    // one char at a time, through the scratch buffer: a char alone is drawn after its own lead
    let w = 5 * pitch + 2 * pitch + 3;
    let h = dots::height(pitch);
    for (i, at, cw) in dots::spans(text, pitch) {
        let Some(ch) = text.get(i..i + 1).filter(|_| cw > 0) else { continue };
        let lead = dots::spans(ch, pitch).next().map_or(0, |(_, x, _)| x);
        let px = dot_scratch();
        dots::render(px, w, ch, pitch, color as u16, None);
        blit_from(s, left + at, y, px, w, lead, cw, h);
    }
}

/// The time at the top on the Watch 3 Pro, as the stock screens show it: its loader draws no status bar (the Watch
/// Pro 2's does, so there this draws nothing).
pub struct Clock {
    on: bool,
    shown: Option<(u8, u8)>,
}

/// The band the time is drawn in.
const CLOCK_Y: i32 = 9;
const CLOCK_W: i32 = 72;

impl Clock {
    pub fn new(api: &cmf_wp2_app::Api) -> Clock {
        let on = cmf_wp2_app::accent::Accent::open(api).and_then(|a| a.face()).is_ok_and(|f| f.model == 1);
        Clock { on, shown: None }
    }

    /// Draws the time again on the next [`Clock::tick`]: the screen under it was cleared.
    pub fn lost(&mut self) {
        self.shown = None;
    }

    /// Writes the time if it changed or was lost; `true` when it drew (the screen needs a `show`).
    pub fn tick(&mut self, s: &mut impl Surface, api: &cmf_wp2_app::Api) -> bool {
        let Some(t) = api.time().filter(|_| self.on) else { return false };
        if self.shown == Some((t.hour, t.minute)) {
            return false;
        }
        let text = [b'0' + t.hour / 10 % 10, b'0' + t.hour % 10, b':', b'0' + t.minute / 10 % 10, b'0' + t.minute % 10];
        s.rect(C - CLOCK_W / 2, CLOCK_Y - 2, CLOCK_W, font::HEIGHT + 4, 0);
        font::centre(s, C, CLOCK_Y, core::str::from_utf8(&text).unwrap_or(""), kit::WHITE as u16);
        self.shown = Some((t.hour, t.minute));
        true
    }

    /// Milliseconds to the next minute; `None` without a clock.
    pub fn wait(&self, api: &cmf_wp2_app::Api) -> Option<u32> {
        let t = api.time().filter(|_| self.on)?;
        Some((60 - u32::from(t.second.min(59))) * 1000)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use cmf_wp2_ui::{Fb, SIZE, geom};

    fn on_screen(what: &str, paint: impl Fn(&mut Round<'_, Fb<'_>>)) -> std::vec::Vec<u16> {
        let mut px = std::vec![0u16; (SIZE * SIZE) as usize];
        paint(&mut Round(&mut Fb::new(&mut px)));
        for y in 0..SIZE {
            for x in 0..SIZE {
                if px[(y * SIZE + x) as usize] != 0 {
                    assert!(geom::inside(x, y), "{what} at {x},{y}");
                }
            }
        }
        px
    }

    #[test]
    fn every_piece_draws_on_the_round_screen() {
        let accent = kit::ACCENT;
        on_screen("pill", |s| pill(s, Some(accent), Glyph::Confirm));
        on_screen("text pill", |s| text_pill(s, None, "Sync"));
        on_screen("rounds", |s| {
            round(s, kit::ROUND_LEFT, None, Glyph::Cancel);
            round(s, kit::ROUND_RIGHT, Some(accent), Glyph::Confirm);
        });
        on_screen("confirm", |s| confirm(s, "Erase every card from the watch?", accent));
        on_screen("empty", |s| empty(s, Glyph::Plus, "No cards yet"));
        on_screen("caption", |s| caption(s, "Wallet"));
        let big = on_screen("readout", |s| readout(s, 160, "12:34", dots::PITCH, accent));
        assert!(big.iter().any(|&c| c == accent as u16), "the readout draws in its color");
        // a pitch above the scratch buffer's is drawn at the biggest it holds
        on_screen("big pitch", |s| readout(s, 160, "8", dots::PITCH + 3, accent));
    }

    #[test]
    fn taps_find_the_buttons() {
        assert!(on_pill(C, kit::PILL_TOP + kit::PILL_H / 2));
        assert!(!on_pill(C, kit::PILL_TOP - 4));
        let (cy, l) = (kit::ROUND_TOP + kit::ROUND / 2, C + i32::from(kit::ROUND_LEFT));
        assert!(on_round(l, cy, kit::ROUND_LEFT));
        assert!(!on_round(l, cy, kit::ROUND_RIGHT));
    }
}
