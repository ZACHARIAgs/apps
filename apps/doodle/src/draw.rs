// Pure integer geometry, quadratic Bezier smoothing, palette, and indicator backing logic.
// Shared by the device build and host unit tests (`cargo test -p doodle`).

pub const SCREEN: i16 = 466;
pub const BLACK: u16 = 0x0000;
pub const WHITE: u16 = 0xFFFF;
const ERASER_RING: u16 = 0x4208;

// White (default), orange, red, yellow, green, cyan, blue, purple, pink, black (eraser).
pub const COLORS: [u16; 10] = [
    0xFFFF, 0xFD20, 0xF800, 0xFFE0, 0x07E0, 0x07FF, 0x3C5F, 0x99DF, 0xF99B, 0x0000,
];

// Dynamically hiding color swatch next to the 2 o'clock crown (center 394, 140).
pub const IND_W: usize = 44;
pub const IND_H: usize = 44;
pub const IND_X: i16 = 372;
pub const IND_Y: i16 = 118;

// Half-widths of a round brush disc (radius 3, 7 px diameter) for rows dy = -3..=3.
const DISC_HW: [i16; 7] = [1, 2, 3, 3, 3, 2, 1];

pub fn turn_color(idx: usize, delta: i16) -> usize {
    let n = COLORS.len() as i32;
    (idx as i32 + delta as i32).rem_euclid(n) as usize
}

/// Mirrors the portion of the canvas underneath the top-right color indicator so it can hide cleanly.
pub struct Backing {
    pub px: [u16; IND_W * IND_H],
}

impl Backing {
    pub const fn new() -> Self {
        Backing { px: [BLACK; IND_W * IND_H] }
    }

    pub fn record_span(&mut self, x: i16, y: i16, w: u16, color: u16) {
        if w == 0 || y < IND_Y || y >= IND_Y + IND_H as i16 {
            return;
        }
        let x0 = x.max(IND_X);
        let x1 = x.saturating_add(w.min(i16::MAX as u16) as i16).min(IND_X + IND_W as i16);
        if x0 >= x1 {
            return;
        }
        let row = (y - IND_Y) as usize * IND_W;
        let c0 = (x0 - IND_X) as usize;
        let c1 = (x1 - IND_X) as usize;
        for cell in &mut self.px[row + c0..row + c1] {
            *cell = color;
        }
    }

    pub fn render_indicator(&self, color: u16, out: &mut [u16; IND_W * IND_H]) {
        out.copy_from_slice(&self.px);
        for ly in 0..IND_H {
            let dy = ly as i32 - (IND_H as i32 / 2);
            for lx in 0..IND_W {
                let dx = lx as i32 - (IND_W as i32 / 2);
                let d2 = dx * dx + dy * dy;
                let idx = ly * IND_W + lx;
                if d2 <= 15 * 15 {
                    out[idx] = if color == BLACK && d2 > 11 * 11 { ERASER_RING } else { color };
                } else if d2 <= 18 * 18 {
                    out[idx] = WHITE;
                } else if d2 <= 20 * 20 {
                    out[idx] = BLACK;
                }
            }
        }
    }
}

/// Emits up to 7 clipped horizontal spans `(x0, y, width)` forming a round brush disc at `(cx, cy)`.
pub fn stamp_disc<F: FnMut(i16, i16, u16)>(cx: i16, cy: i16, emit: &mut F) {
    for (i, &hw) in DISC_HW.iter().enumerate() {
        let y = cy.saturating_add(i as i16 - 3);
        if y < 0 || y >= SCREEN {
            continue;
        }
        let x0 = cx.saturating_sub(hw).max(0);
        let x1 = cx.saturating_add(hw).min(SCREEN - 1);
        if x0 <= x1 {
            emit(x0, y, (x1 - x0 + 1) as u16);
        }
    }
}

/// Draws a connected brush stroke between `(x0, y0)` and `(x1, y1)`, stamping every ~2 px.
pub fn draw_line<F: FnMut(i16, i16, u16)>(x0: i16, y0: i16, x1: i16, y1: i16, emit: &mut F) {
    let dx = x1 as i32 - x0 as i32;
    let dy = y1 as i32 - y0 as i32;
    let dist = dx.abs().max(dy.abs());
    if dist == 0 {
        stamp_disc(x0, y0, emit);
        return;
    }
    let mut i = 0;
    while i < dist {
        let x = (x0 as i32 + dx * i / dist) as i16;
        let y = (y0 as i32 + dy * i / dist) as i16;
        stamp_disc(x, y, emit);
        i += 2;
    }
    stamp_disc(x1, y1, emit);
}

/// Draws a quadratic Bezier curve from `a` to `b` with control point `c` using integer math only.
pub fn draw_quad_bezier<F: FnMut(i16, i16, u16)>(
    a: (i16, i16),
    c: (i16, i16),
    b: (i16, i16),
    emit: &mut F,
) {
    let est = (c.0 as i32 - a.0 as i32).abs()
        + (c.1 as i32 - a.1 as i32).abs()
        + (b.0 as i32 - c.0 as i32).abs()
        + (b.1 as i32 - c.1 as i32).abs();
    let steps = (est / 2).clamp(1, 64);
    let mut prev = a;
    for s in 1..=steps {
        let u = steps - s;
        let denom = steps * steps;
        let x = (u * u * a.0 as i32 + 2 * u * s * c.0 as i32 + s * s * b.0 as i32 + denom / 2) / denom;
        let y = (u * u * a.1 as i32 + 2 * u * s * c.1 as i32 + s * s * b.1 as i32 + denom / 2) / denom;
        let cur = (x as i16, y as i16);
        draw_line(prev.0, prev.1, cur.0, cur.1, emit);
        prev = cur;
    }
}

/// Stateful freehand stroke smoother using quadratic Bezier midpoint interpolation.
pub struct Stroke {
    active: bool,
    has_mid: bool,
    p0: (i16, i16),
    p1: (i16, i16),
    last_mid: (i16, i16),
}

impl Stroke {
    pub const fn new() -> Self {
        Stroke {
            active: false,
            has_mid: false,
            p0: (0, 0),
            p1: (0, 0),
            last_mid: (0, 0),
        }
    }

    pub fn down<F: FnMut(i16, i16, u16)>(&mut self, x: i16, y: i16, emit: &mut F) {
        self.active = true;
        self.has_mid = false;
        self.p0 = (x, y);
        self.p1 = (x, y);
        self.last_mid = (x, y);
        stamp_disc(x, y, emit);
    }

    pub fn move_to<F: FnMut(i16, i16, u16)>(&mut self, x: i16, y: i16, emit: &mut F) -> bool {
        if !self.active {
            return false;
        }
        let jitter = (x as i32 - self.p1.0 as i32).abs() + (y as i32 - self.p1.1 as i32).abs();
        if jitter < 2 {
            return false;
        }
        let mid = (
            ((self.p1.0 as i32 + x as i32) / 2) as i16,
            ((self.p1.1 as i32 + y as i32) / 2) as i16,
        );
        if !self.has_mid {
            draw_line(self.p0.0, self.p0.1, mid.0, mid.1, emit);
            self.has_mid = true;
        } else {
            draw_quad_bezier(self.last_mid, self.p1, mid, emit);
        }
        self.last_mid = mid;
        self.p0 = self.p1;
        self.p1 = (x, y);
        true
    }

    pub fn up<F: FnMut(i16, i16, u16)>(&mut self, x: i16, y: i16, emit: &mut F) -> bool {
        if !self.active {
            return false;
        }
        if self.has_mid {
            draw_quad_bezier(self.last_mid, self.p1, (x, y), emit);
        } else {
            draw_line(self.p0.0, self.p0.1, x, y, emit);
        }
        self.active = false;
        self.has_mid = false;
        true
    }

    pub fn cancel(&mut self) {
        self.active = false;
        self.has_mid = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern crate std;
    use std::vec::Vec;

    #[test]
    fn color_wraps_both_ways() {
        assert_eq!(COLORS[0], WHITE);
        assert_eq!(COLORS[COLORS.len() - 1], BLACK);
        assert_eq!(turn_color(0, -1), COLORS.len() - 1);
        assert_eq!(turn_color(COLORS.len() - 1, 1), 0);
        assert_eq!(turn_color(2, 3), 5);
        assert_eq!(turn_color(1, -12), 9);
    }

    #[test]
    fn stamp_disc_clips_at_screen_edges() {
        let mut spans = Vec::new();
        stamp_disc(0, 0, &mut |x, y, w| spans.push((x, y, w)));
        assert!(!spans.is_empty());
        assert!(spans.iter().all(|&(x, y, w)| x >= 0 && y >= 0 && x + w as i16 <= SCREEN && y < SCREEN));

        spans.clear();
        stamp_disc(SCREEN - 1, SCREEN - 1, &mut |x, y, w| spans.push((x, y, w)));
        assert!(!spans.is_empty());
        assert!(spans.iter().all(|&(x, y, w)| x >= 0 && y >= 0 && x + w as i16 <= SCREEN && y < SCREEN));

        spans.clear();
        stamp_disc(-20, -20, &mut |x, y, w| spans.push((x, y, w)));
        assert!(spans.is_empty());
    }

    #[test]
    fn stroke_tap_draws_dot_and_cancel_stops_drawing() {
        let mut s = Stroke::new();
        let mut spans = Vec::new();
        s.down(100, 100, &mut |x, y, w| spans.push((x, y, w)));
        assert_eq!(spans.len(), 7);
        s.cancel();
        assert!(!s.move_to(140, 140, &mut |x, y, w| spans.push((x, y, w))));
        assert!(!s.up(160, 160, &mut |x, y, w| spans.push((x, y, w))));
    }

    #[test]
    fn stroke_smooths_curve_toward_control_point() {
        let mut s = Stroke::new();
        let mut pts = Vec::new();
        let mut record = |x: i16, y: i16, w: u16| {
            for dx in 0..w as i16 {
                pts.push((x + dx, y));
            }
        };
        // L-shaped input: corner at (100, 200) should curve smoothly inward instead of hitting the sharp corner.
        s.down(100, 100, &mut record);
        assert!(s.move_to(100, 200, &mut record));
        assert!(s.move_to(200, 200, &mut record));
        assert!(s.up(220, 200, &mut record));

        // Curve midpoint of (100,150), control (100,200), (150,200) is (112, 187).
        assert!(pts.iter().any(|&(x, y)| (x - 112).abs() <= 2 && (y - 187).abs() <= 2));
        // Must NOT draw a straight chord right through (150, 150).
        assert!(!pts.iter().any(|&(x, y)| (x - 150).abs() <= 2 && (y - 150).abs() <= 2));
        // Must NOT hit the raw sharp corner (100, 200) either.
        assert!(!pts.iter().any(|&(x, y)| x == 100 && y == 200));
    }

    #[test]
    fn backing_preserves_and_restores_indicator_area() {
        let mut b = Backing::new();
        // Paint a diagonal stripe across the indicator region (including corners outside the circle).
        let corner_color = 0x07E0;
        b.record_span(IND_X, IND_Y, 10, corner_color);
        b.record_span(IND_X, IND_Y + 22, IND_W as u16, 0xF800);
        // Outside span must be ignored safely.
        b.record_span(0, 0, 100, WHITE);

        let mut out = [0u16; IND_W * IND_H];
        b.render_indicator(0x07FF, &mut out);
        // Corner (0, 0) is outside radius 20, so backing pixel is preserved untouched.
        assert_eq!(out[0], corner_color);
        // Center pixel shows the active swatch color.
        assert_eq!(out[(IND_H / 2) * IND_W + (IND_W / 2)], 0x07FF);
        // Ring at distance 17 px from center is white.
        assert_eq!(out[(IND_H / 2) * IND_W + (IND_W / 2 + 17)], WHITE);
        // Backing itself still has the underlying red stripe for instant restore.
        assert_eq!(b.px[22 * IND_W + 22], 0xF800);
        // Eraser (black) renders with a subtle inner ring so it stays visible.
        b.render_indicator(BLACK, &mut out);
        assert_eq!(out[(IND_H / 2) * IND_W + (IND_W / 2)], BLACK);
        assert_eq!(out[(IND_H / 2) * IND_W + (IND_W / 2 + 13)], ERASER_RING);
    }
}
