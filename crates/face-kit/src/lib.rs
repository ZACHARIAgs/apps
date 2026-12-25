//! A dial composed row by row: every pixel is worked out in a line buffer and written once, so layers over a changing
//! background (a theme that fades, digits that roll) never flicker. Shapes take 1/16 px, text comes from
//! `bake-type` next to this crate, or from a face's own baker as a [`Strike`] per size.
#![cfg_attr(not(test), no_std)]
use cmf_wp2_app::Api;
use cmf_wp2_ui::motion::{Q14, cos, isqrt, sin};
use cmf_wp2_ui::{C, ONE, Rgb, SIZE};

const W: usize = SIZE as usize;
const LINES: usize = 8;

/// One row of the dial being composed.
pub struct Row<'a> {
    pub y: i32,
    px: &'a mut [Rgb; W],
    /// the columns being composed
    from: i32,
    to: i32,
    /// the columns written to
    lo: i32,
    hi: i32,
}

/// Composes the rows y0..y1 over `bg` and puts them on the screen (without `show`). App thread only.
pub fn paint(api: &Api, y0: i32, y1: i32, bg: Rgb, layers: impl FnMut(&mut Row)) {
    paint_box(api, (0, y0, SIZE, y1), bg, layers);
}

/// [`paint`] for the pixels x0..x1 of the rows y0..y1 only, as (x0, y0, x1, y1): what moves on a dial is a small part of it.
pub fn paint_box(api: &Api, (x0, y0, x1, y1): (i32, i32, i32, i32), bg: Rgb, mut layers: impl FnMut(&mut Row)) {
    // statics: the fast copy (Api::pixels) takes pixels of the app's own image, and the stack is 8 KiB
    static mut LINE: [Rgb; W] = [Rgb(0, 0, 0); W];
    static mut OUT: [u16; W * LINES] = [0; W * LINES];
    let (line, out) = unsafe { (&mut *core::ptr::addr_of_mut!(LINE), &mut *core::ptr::addr_of_mut!(OUT)) };
    let (x0, y0, x1, y1) = (x0.max(0), y0.max(0), x1.min(SIZE), y1.min(SIZE));
    if x0 >= x1 {
        return;
    }
    let w = (x1 - x0) as usize;
    let mut y = y0;
    line.fill(bg);
    while y < y1 {
        let n = ((out.len() / w) as i32).min(y1 - y);
        let out = &mut out[..n as usize * w];
        out.fill(bg.rgb565());
        for (i, out) in out.chunks_exact_mut(w).enumerate() {
            let mut row = Row { y: y + i as i32, px: &mut *line, from: x0, to: x1, lo: x1, hi: x0 };
            layers(&mut row);
            let (lo, hi) = (row.lo, row.hi);
            for x in lo..hi {
                out[(x - x0) as usize] = line[x as usize].rgb565();
                line[x as usize] = bg;
            }
        }
        api.pixels(out, x0 as i16, y as i16, w as u16, n as u16);
        y += n;
    }
}

impl Row<'_> {
    /// `c` over the pixel at `x`, `k` of [`ONE`] of it.
    pub fn mix(&mut self, x: i32, c: Rgb, k: i32) {
        if k > 0 && x >= self.from && x < self.to {
            let p = &mut self.px[x as usize];
            *p = if k >= ONE { c } else { p.mix(c, k) };
            (self.lo, self.hi) = (self.lo.min(x), self.hi.max(x + 1));
        }
    }

    /// A rectangle in whole pixels.
    pub fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb, k: i32) {
        if (y..y + h).contains(&self.y) {
            (x..x + w).for_each(|x| self.mix(x, c, k));
        }
    }

    /// Pixels at a distance from (cx, cy) under `r1`, with their distance.
    fn around(&mut self, cx: i32, cy: i32, r0: i32, r1: i32, mut f: impl FnMut(&mut Self, i32, i32, i32, i32)) {
        let dy = 16 * self.y - cy;
        if dy.abs() >= r1 {
            return;
        }
        let out = isqrt(r1 * r1 - dy * dy) / 16 + 1;
        let hole = if r0 > dy.abs() { isqrt(r0 * r0 - dy * dy) / 16 - 1 } else { -1 };
        for x in (cx / 16 - out).max(self.from)..(cx / 16 + out + 2).min(self.to) {
            let dx = 16 * x - cx;
            if dx.abs() / 16 >= hole {
                f(self, x, dx, dy, isqrt(dx * dx + dy * dy));
            }
        }
    }

    pub fn disc(&mut self, cx: i32, cy: i32, r: i32, c: Rgb, k: i32) {
        self.around(cx, cy, 0, r + 8, |s, x, _, _, d| s.mix(x, c, cover(r + 8 - d) * k / ONE));
    }

    /// The disc without the part another disc of the same size, moved by (mx, my), covers.
    #[allow(clippy::too_many_arguments)]
    pub fn crescent(&mut self, cx: i32, cy: i32, r: i32, mx: i32, my: i32, c: Rgb, k: i32) {
        self.around(cx, cy, 0, r + 8, |s, x, dx, dy, d| {
            let bite = cover(r + 8 - isqrt((dx - mx).pow(2) + (dy - my).pow(2)));
            s.mix(x, c, cover(r + 8 - d) * (ONE - bite) / ONE * k / ONE);
        });
    }

    /// A ring segment `w` wide around (cx, cy), clockwise from `start` over `sweep` (at most half a turn), butt ends.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&mut self, cx: i32, cy: i32, r: i32, w: i32, start: u16, sweep: u16, c: Rgb, k: i32) {
        let (a, b) = (start, start.wrapping_add(sweep));
        let (a, b) = ((cos(a), sin(a)), (cos(b), sin(b)));
        self.around(cx, cy, r - w / 2 - 24, r + w / 2 + 8, |s, x, dx, dy, d| {
            let past = |(ux, uy): (i32, i32)| (ux * (dy / 2) - uy * (dx / 2)) / (Q14 / 2);
            let side = cover(past(a) + 8).min(cover(8 - past(b)));
            s.mix(x, c, cover(w / 2 + 8 - (d - r).abs()).min(side) * k / ONE);
        });
    }

    /// A rectangle in whole pixels with corners of the radius `r`; `r` half its height: a pill, half its width too: a disc.
    #[allow(clippy::too_many_arguments)]
    pub fn round(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: Rgb) {
        if !(y..y + h).contains(&self.y) || w <= 0 {
            return;
        }
        // half a pixel in: this row's middle over the corners' middle, 1/16 px
        let up = 16 * (y + r - self.y).max(self.y + 1 - (y + h - r)) - 8;
        let (x1, mut solid) = (x + w, 0);
        if up > 0 {
            // only the corner's edge needs a distance: from where it starts to be covered to where it is whole
            while solid < r {
                let dx = 16 * (r - solid) - 8;
                let k = cover(16 * r + 8 - isqrt(dx * dx + up * up));
                self.mix(x + solid, c, k);
                self.mix(x1 - 1 - solid, c, k);
                solid += 1;
                if k >= ONE {
                    break;
                }
            }
        }
        let (a, b) = ((x + solid).max(self.from), (x1 - solid).min(self.to));
        if a < b {
            self.px[a as usize..b as usize].fill(c);
            (self.lo, self.hi) = (self.lo.min(a), self.hi.max(b));
        }
    }

    /// A slot's arc: a track `w` px wide on a circle of `r` px round (cx, cy), 300 degrees and open below, `k` of [`ONE`] of
    /// it lit. Round ends.
    #[allow(clippy::too_many_arguments)]
    pub fn gauge(&mut self, cx: i32, cy: i32, r: i32, w: i32, k: i32, on: Rgb, off: Rgb) {
        const FROM: u16 = 21845;
        const SWEEP: i32 = 54613;
        if (self.y - cy).abs() > r + w {
            return;
        }
        let lit = SWEEP * k.clamp(0, ONE) / ONE;
        let end = |sweep: i32| FROM.wrapping_add(sweep as u16);
        let way = |a: u16| (cos(a), sin(a));
        let (a, b, z) = (way(FROM), way(end(lit)), way(end(SWEEP)));
        let past = |(ux, uy): (i32, i32), dx: i32, dy: i32| (ux * dy - uy * dx) / Q14;
        // over half a turn it is all but what lies both before the start and past the end
        let part = |sweep: i32, x: i32, y: i32| if sweep > 32768 { x.max(y) } else { x.min(y) };
        // (cx, cy) is a corner between pixels, as the middle of an even [`Row::round`] is
        let (cx, cy, r, w) = (16 * cx - 8, 16 * cy - 8, 16 * r, 16 * w);
        self.around(cx, cy, r - w / 2 - 24, r + w / 2 + 8, |s, x, dx, dy, d| {
            let ring = cover(w / 2 + 8 - (d - r).abs());
            if ring > 0 {
                let start = cover(past(a, dx, dy) + 8);
                s.mix(x, off, part(SWEEP, start, cover(8 - past(z, dx, dy))) * ring / ONE);
                // (of less than the dot at the start the two edges are one line, and it goes on past the middle)
                let lit = if lit < 512 { 0 } else { part(lit, start, cover(8 - past(b, dx, dy))) };
                s.mix(x, on, lit * ring / ONE);
            }
        });
        for ((ux, uy), c) in [(z, if k >= ONE { on } else { off }), (a, on), (b, on)] {
            self.disc(cx + (r * ux >> 14), cy + (r * uy >> 14), w / 2, c, ONE);
        }
    }

    /// A round-capped stroke `w` wide.
    #[allow(clippy::too_many_arguments)]
    pub fn stroke(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, w: i32, c: Rgb, k: i32) {
        let (edge, py) = (w / 2 + 8, 16 * self.y);
        if py < y0.min(y1) - edge || py > y0.max(y1) + edge {
            return;
        }
        let len = isqrt((x1 - x0).pow(2) + (y1 - y0).pow(2)).max(1);
        let (ux, uy) = ((x1 - x0) * Q14 / len, (y1 - y0) * Q14 / len);
        for x in (x0.min(x1) - edge) / 16..=(x0.max(x1) + edge) / 16 + 1 {
            let (dx, dy) = (16 * x - x0, py - y0);
            let along = ((dx * ux + dy * uy) >> 14).clamp(0, len);
            let (ex, ey) = (dx - (along * ux >> 14), dy - (along * uy >> 14));
            self.mix(x, c, cover(edge - isqrt(ex * ex + ey * ey)) * k / ONE);
        }
    }

    /// A big digit with its origin at (x, base), only between the rows of `clip`.
    #[allow(clippy::too_many_arguments)]
    pub fn digit(&mut self, t: &Digits, d: u8, x: i32, base: i32, clip: (i32, i32), c: Rgb, k: i32) {
        let g = &t.glyphs[usize::from(d % 10)];
        let r = self.y - base - i32::from(g.y);
        if r < 0 || r >= i32::from(g.h) || self.y < clip.0 || self.y >= clip.1 {
            return;
        }
        let at = usize::from(g.rows) + r as usize;
        let mut x = x + i32::from(g.x);
        for run in &t.runs[usize::from(t.rows[at])..usize::from(t.rows[at + 1])] {
            let n = i32::from(run & 15) + 1;
            let v = i32::from(run >> 4) * ONE / 15 * k / ONE;
            let v = if run >> 4 == 15 { k } else { v };
            (x..x + n).for_each(|x| self.mix(x, c, v));
            x += n;
        }
    }

    /// A line of text from `x` on, the middle of its figures at `y`. Its letters are drawn as they were baked, at their one size.
    pub fn text(&mut self, t: &Strike, s: &str, x: i32, y: i32, c: Rgb) {
        let r = self.y - y - i32::from(t.base);
        if r < i32::from(t.top) || r >= i32::from(t.end) {
            return;
        }
        t.each(s, |g, at| {
            let r = r - i32::from(g.y);
            if r >= 0 && r < i32::from(g.h) {
                let x = x + at + i32::from(g.x);
                let row = usize::from(g.at) + r as usize * usize::from(g.w).div_ceil(2);
                for i in 0..usize::from(g.w) {
                    self.mix(x + i as i32, c, i32::from(t.px[row + i / 2] >> (4 * (i & 1)) & 15) * ONE / 15);
                }
            }
        });
    }

    /// Placed letters moved down by `down` px, only between the rows of `clip`.
    pub fn letters(&mut self, t: &Labels, text: &[Placed], down: i32, clip: (i32, i32), c: Rgb, k: i32) {
        if self.y < clip.0 || self.y >= clip.1 {
            return;
        }
        for p in text {
            let g = &t.glyphs[usize::from(p.glyph)];
            let dy = 16 * (self.y - down) - p.y;
            if dy.abs() > p.reach {
                continue;
            }
            // a quarter of a pixel each way: four samples a pixel, in the letter's own frame
            for x in (p.x - p.reach) / 16..=(p.x + p.reach) / 16 {
                let dx = 16 * x - p.x;
                let mut sum = 0;
                for (ox, oy) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] {
                    let (dx, dy) = (dx + ox, dy + oy);
                    let u = ((dx * p.ux + dy * p.uy) >> 14) * p.inv / 256 + 8 * i32::from(g.adv);
                    let v = ((dy * p.ux - dx * p.uy) >> 14) * p.inv / 256 - 8 * t.cap;
                    sum += g.at(t, (u >> 4) - i32::from(g.x), (v >> 4) - i32::from(g.y));
                }
                self.mix(x, c, sum * ONE / 60 * k / ONE);
            }
        }
    }
}

fn cover(v: i32) -> i32 {
    v.clamp(0, 16) * (ONE / 16)
}

/// Big digits, run-length coded by row.
pub struct Digits {
    pub glyphs: &'static [Digit],
    pub rows: &'static [u16],
    pub runs: &'static [u8],
}
pub struct Digit {
    pub rows: u16,
    pub w: u8,
    pub h: u8,
    pub x: i8,
    pub y: i16,
    pub adv: u8,
}

/// Capitals and figures, 4 bits a pixel, `cap` px high; drawn at any size and angle.
pub struct Labels {
    pub cap: i32,
    pub glyphs: &'static [Label],
    pub px: &'static [u8],
}
pub struct Label {
    pub code: u8,
    pub at: u16,
    pub w: u8,
    pub h: u8,
    pub x: i8,
    pub y: i8,
    pub adv: u8,
}

/// Letters or icons of one size, 4 bits a pixel. Other characters than the baked ones are spaces.
pub struct Strike {
    /// the baseline under the middle of the figures
    pub base: i8,
    /// the rows with ink, from the baseline
    pub top: i8,
    pub end: i8,
    /// two letters and how much further apart they stand
    pub kern: &'static [(u8, u8, i8)],
    pub glyphs: &'static [Label],
    pub px: &'static [u8],
}

impl Strike {
    /// Each letter of `s` with where its pen stands; returns the line's width.
    fn each(&self, s: &str, mut f: impl FnMut(&Label, i32)) -> i32 {
        let (mut at, mut last) = (0, 0);
        for c in s.bytes() {
            at += self.kern.iter().find(|k| (k.0, k.1) == (last, c)).map_or(0, |k| i32::from(k.2));
            last = c;
            match self.glyphs.iter().find(|g| g.code == c) {
                Some(g) => {
                    f(g, at);
                    at += i32::from(g.adv);
                }
                None => at -= i32::from(self.top) / 3,
            }
        }
        at
    }

    pub fn width(&self, s: &str) -> i32 {
        self.each(s, |_, _| {})
    }
}

impl Label {
    fn at(&self, t: &Labels, x: i32, y: i32) -> i32 {
        let (w, h) = (i32::from(self.w), i32::from(self.h));
        if x < 0 || y < 0 || x >= w || y >= h {
            return 0;
        }
        let i = usize::from(self.at) + (y * ((w + 1) / 2) + x / 2) as usize;
        i32::from(t.px[i] >> (4 * (x & 1)) & 15)
    }
}

/// A letter on the dial: its middle (1/16 px, at half the height of a capital) and the way its line runs (Q14).
#[derive(Clone, Copy, Default)]
pub struct Placed {
    glyph: u8,
    x: i32,
    y: i32,
    ux: i32,
    uy: i32,
    inv: i32,
    reach: i32,
}

/// Where a line of text runs.
#[derive(Clone, Copy)]
pub enum Along {
    /// centred on this point (px)
    Middle(i32, i32),
    /// clockwise round the dial's centre: radius, the angle of its middle; letters stand away from the centre
    Over(i32, u16),
    /// the other way round, for the lower half: letters stand towards the centre
    Under(i32, u16),
}

/// Places `text` (other characters than the baked ones are spaces) with capitals `cap` px high and `track` 1/16 px between
/// letters. Returns the letters.
pub fn place<'a, const N: usize>(t: &Labels, text: &[&str], cap: i32, track: i32, way: Along, out: &'a mut [Placed; N]) -> &'a [Placed] {
    let chars = || text.iter().flat_map(|s| s.bytes());
    let find = |c: u8| t.glyphs.iter().position(|g| g.code == c);
    let adv = |c: u8| find(c).map_or(t.cap * 5, |i| 16 * i32::from(t.glyphs[i].adv)) * cap / t.cap + track;
    let mut at = -(chars().map(adv).sum::<i32>() - track) / 2;
    let mut n = 0;
    for c in chars() {
        let mid = at + (adv(c) - track) / 2;
        at += adv(c);
        let Some(i) = find(c).filter(|_| n < N) else { continue };
        // 65536 / 2π turns of a radian
        let turn = |r: i32| (mid * 10430 / (16 * r)) as i16 as u16;
        let ring = |r: i32, a: u16| (16 * C + (16 * r * cos(a) >> 14), 16 * C + (16 * r * sin(a) >> 14));
        let ((x, y), ux, uy) = match way {
            Along::Middle(x, y) => ((16 * x + mid, 16 * y), Q14, 0),
            Along::Over(r, a) => {
                let a = a.wrapping_add(turn(r));
                (ring(r, a), -sin(a), cos(a))
            }
            Along::Under(r, a) => {
                let a = a.wrapping_sub(turn(r));
                (ring(r, a), sin(a), -cos(a))
            }
        };
        let g = &t.glyphs[i];
        let reach = (i32::from(g.w.max(g.adv)) + i32::from(g.h)) * 16 * cap / t.cap * 3 / 4;
        out[n] = Placed { glyph: i as u8, x, y, ux, uy, inv: 256 * t.cap / cap, reach };
        n += 1;
    }
    &out[..n]
}

/// `app_features!` flag of an app that can be the watch face (stub 27) and the event for its always-on frame, `delta` 1 at
/// screen-off and 0 at wake.
// ponytail: cmf-watch-sdk has both from ca1811a on; use its own once WP2_APPS_REV is past that
pub const FACE: u8 = 4;
pub const AOD: u8 = 14;

/// The way a changed digit rolls in figOS: a critically damped spring of stiffness 260, 0 to [`ONE`] in [`ROLL_MS`].
pub const ROLL_MS: u32 = 520;
pub fn roll(ms: u32) -> i32 {
    // 1 - (1 + wt)e^-wt, w = √260, every 40 ms
    const P: [i16; 14] = [0, 140, 378, 590, 746, 852, 920, 962, 988, 1003, 1012, 1017, 1020, 1024];
    let i = (ms / 40) as usize;
    if i >= P.len() - 1 {
        return ONE;
    }
    let (a, b) = (i32::from(P[i]), i32::from(P[i + 1]));
    a + (b - a) * (ms % 40) as i32 / 40
}

/// Two digits, `now` rolled in over `old` by `p` ([`roll`]): a digit that changed goes up and out as the new one comes up
/// from below, the other stays. `x` is the pair's left edge, `step` the way to the second digit, `rise` how far they go.
#[allow(clippy::too_many_arguments)]
pub fn rolled(s: &mut Row, t: &Digits, old: u8, now: u8, p: i32, x: i32, base: i32, step: i32, rise: i32, c: Rgb) {
    let clip = (base + t.glyphs.iter().map(|g| i32::from(g.y)).min().unwrap_or(0) - 4, base + 5);
    for (i, (o, n)) in [(old / 10, now / 10), (old % 10, now % 10)].into_iter().enumerate() {
        // centred in its half: the digits have different widths
        let left = |d: u8| x + step * i as i32 + (step - i32::from(t.glyphs[usize::from(d % 10)].adv)) / 2;
        if o == n || p >= ONE {
            s.digit(t, n, left(n), base, clip, c, ONE);
        } else {
            s.digit(t, o, left(o), base - p * rise / ONE, clip, c, (ONE - p * 8 / 5).clamp(0, ONE));
            s.digit(t, n, left(n), base + (ONE - p) * rise / ONE, clip, c, (p * 7 / 5 - ONE / 5).clamp(0, ONE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roll_runs_from_0_to_one() {
        assert_eq!((roll(0), roll(ROLL_MS), roll(9999)), (0, ONE, ONE));
        assert!((1..ROLL_MS).all(|t| roll(t) >= roll(t - 1)));
    }

    /// A row with `f` drawn on it, as light.
    fn row(y: i32, f: impl Fn(&mut Row)) -> [i32; W] {
        let mut px = [Rgb(0, 0, 0); W];
        f(&mut Row { y, px: &mut px, from: 0, to: SIZE, lo: SIZE, hi: 0 });
        px.map(|p| i32::from(p.0))
    }

    #[test]
    fn round_corners_cover_their_pixels() {
        let on = Rgb(255, 255, 255);
        for (x, y, w, h, r) in [(75, 88, 316, 200, 60), (100, 100, 84, 84, 42), (100, 100, 40, 36, 10), (100, 100, 90, 44, 22)] {
            for at in y - 1..=y + h {
                let got = row(at, |s| s.round(x, y, w, h, r, on));
                for (i, got) in got.iter().enumerate() {
                    // the distance of the pixel's middle from the shape
                    let (px, py) = (i as f64 + 0.5, f64::from(at) + 0.5);
                    let far = |p: f64, a: i32, l: i32| (f64::from(a + r) - p).max(p - f64::from(a + l - r));
                    let (dx, dy) = (far(px, x, w), far(py, y, h));
                    let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - f64::from(r);
                    let want = (0.5 - d).clamp(0.0, 1.0) * 255.0;
                    assert!((f64::from(*got) - want).abs() < 40.0, "{x} {y} {w} {h} {r} at {i} {at}: {got} {want}");
                }
            }
        }
    }

    #[test]
    fn a_gauge_fills_from_the_left_foot_to_the_right() {
        // the light of the ring at an angle (degrees clockwise from the right), 100 the track and 255 the value
        let at = |k: i32, deg: f64| {
            let (x, y) = (200.0 + 36.0 * deg.to_radians().cos(), 200.0 + 36.0 * deg.to_radians().sin());
            row(y.round() as i32, |s| s.gauge(200, 200, 36, 8, k, Rgb(255, 255, 255), Rgb(100, 100, 100)))[x.round() as usize]
        };
        for (k, end) in [(0, 120.0), (ONE / 60, 125.0), (ONE / 10, 150.0), (ONE / 2, 270.0), (ONE * 9 / 10, 390.0), (ONE, 420.0)] {
            for deg in (120..=420).step_by(5).map(f64::from).filter(|d| (d - end).abs() > 9.0) {
                assert_eq!(at(k, deg), if deg < end { 255 } else { 100 }, "{k} at {deg}");
            }
            assert_eq!(at(k, 90.0), 0);
        }
        assert_eq!((at(0, 120.0), at(0, 150.0)), (255, 100));
    }

    #[test]
    fn a_box_is_the_same_pixels() {
        let draw = |from, to| {
            let mut px = [Rgb(0, 0, 0); W];
            let mut r = Row { y: 210, px: &mut px, from, to, lo: to, hi: from };
            r.round(90, 150, 200, 100, 30, Rgb(40, 50, 60));
            r.gauge(200, 200, 36, 8, ONE / 3, Rgb(255, 0, 0), Rgb(0, 255, 0));
            r.stroke(1600, 3300, 4000, 3500, 80, Rgb(9, 9, 200), ONE);
            px
        };
        let (all, part) = (draw(0, SIZE), draw(150, 220));
        assert!(all[150..220] == part[150..220] && part[..150].iter().chain(&part[220..]).all(|p| *p == Rgb(0, 0, 0)));
    }

    #[test]
    fn shapes_cover_their_pixels() {
        let mut px = [Rgb(0, 0, 0); W];
        let on = Rgb(255, 255, 255);
        let mut row = Row { y: 100, px: &mut px, from: 0, to: SIZE, lo: SIZE, hi: 0 };
        row.disc(1600, 1600, 160, on, ONE);
        assert_eq!((row.lo, row.hi), (90, 111));
        assert_eq!((px[100], px[92], px[80]), (on, on, Rgb(0, 0, 0)));
        // the upper half of a ring round the centre: nothing below it
        let mut row = Row { y: C + 40, px: &mut px, from: 0, to: SIZE, lo: SIZE, hi: 0 };
        row.arc(16 * C, 16 * C, 1600, 32, 32768, 32767, on, ONE);
        assert_eq!((row.lo, row.hi), (SIZE, 0));
        let mut row = Row { y: C - 60, px: &mut px, from: 0, to: SIZE, lo: SIZE, hi: 0 };
        row.arc(16 * C, 16 * C, 1600, 32, 32768, 32767, on, ONE);
        assert!(row.lo <= C - 80 && row.hi >= C + 80);
    }
}
