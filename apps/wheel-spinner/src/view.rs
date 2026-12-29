use crate::math::{ray_point, FULL_TURN};

pub const STRIP_H: usize = 32;
pub const CX: i32 = 233;
pub const CY: i32 = 240;
pub const WHEEL_R: i32 = 200;
const TRI_R: i32 = 320;
pub const HUB_R: i32 = 20;
pub const HUB_RING_R: i32 = 22;

// Tight wheel dirty-region bounds (even width for aligned copies).
pub const WHEEL_X: i32 = 32;
pub const WHEEL_W: i32 = 402; // x = 32..434, covers CX - WHEEL_R (33) .. CX + WHEEL_R (433)
pub const WHEEL_Y: i32 = 40;
pub const WHEEL_H: i32 = 402; // y = 40..442, covers CY - WHEEL_R (40) .. CY + WHEEL_R (440)
pub const POINTER_Y: i32 = 12;
pub const POINTER_TOP_H: i32 = WHEEL_Y - POINTER_Y; // 28 rows above wheel

pub const BLACK: u16 = 0x0000;
pub const WHITE: u16 = 0xFFFF;
pub const GREY_MID: u16 = 0x39E8; // #3C3F47
pub const GREY_DARK: u16 = 0x1904; // #1E2024
pub const HUB_FILL: u16 = 0x0861; // #0A0B0D
pub const HUB_RING: u16 = 0x3187; // #30333A

const POINTER_WHITE: [(i32, i32); 3] = [(217, 14), (249, 14), (233, 48)];
const POINTER_OUTLINE: [(i32, i32); 3] = [(214, 12), (252, 12), (233, 52)];

#[inline]
fn isqrt(n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let mut x = n as u32;
    let mut res = 0u32;
    let mut bit = 1u32 << 30;
    while bit > x {
        bit >>= 2;
    }
    while bit != 0 {
        if x >= res + bit {
            x -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        bit >>= 2;
    }
    res as i32
}

/// Fills a single triangle clipped to window `[x0, x0 + w)` × `[y0, y0 + h)` and per-row circle chord `chords`.
#[allow(clippy::too_many_arguments)]
fn fill_tri_clipped(
    p0: (i32, i32),
    p1: (i32, i32),
    p2: (i32, i32),
    color: u16,
    x0: i32,
    w: i32,
    y0: i32,
    h: i32,
    strip: &mut [u16],
    chords: &[i32],
) {
    let edges = [(p0, p1), (p1, p2), (p2, p0)];
    let min_y = p0.1.min(p1.1).min(p2.1).max(y0);
    let max_y = p0.1.max(p1.1).max(p2.1).min(y0 + h - 1);
    if min_y > max_y {
        return;
    }
    let win_hi = x0 + w - 1;

    for y in min_y..=max_y {
        let local = (y - y0) as usize;
        let dx = chords[local];
        if dx < 0 {
            continue;
        }
        let mut x_lo = i32::MAX;
        let mut x_hi = i32::MIN;
        for &(a, b) in &edges {
            if a.1 == b.1 {
                if y == a.1 {
                    x_lo = x_lo.min(a.0.min(b.0));
                    x_hi = x_hi.max(a.0.max(b.0));
                }
                continue;
            }
            let (lo, hi) = if a.1 < b.1 { (a, b) } else { (b, a) };
            if y < lo.1 || y > hi.1 {
                continue;
            }
            let dy = (hi.1 - lo.1) as i64;
            let num = (y - lo.1) as i64 * (hi.0 - lo.0) as i64;
            let x = lo.0 + (num / dy) as i32;
            x_lo = x_lo.min(x);
            x_hi = x_hi.max(x);
        }
        if x_lo > x_hi {
            continue;
        }
        let c_lo = (CX - dx).max(x0);
        let c_hi = (CX + dx).min(win_hi);
        let start = x_lo.max(c_lo);
        let end = x_hi.min(c_hi);
        if start <= end {
            let row = local * w as usize;
            strip[row + (start - x0) as usize..=row + (end - x0) as usize].fill(color);
        }
    }
}

/// Fills an unclipped triangle inside window `[x0, x0 + w)` × `[y0, y0 + h)` (used for the top pointer).
#[allow(clippy::too_many_arguments)]
fn fill_tri(
    p0: (i32, i32),
    p1: (i32, i32),
    p2: (i32, i32),
    color: u16,
    x0: i32,
    w: i32,
    y0: i32,
    h: i32,
    strip: &mut [u16],
) {
    let edges = [(p0, p1), (p1, p2), (p2, p0)];
    let min_y = p0.1.min(p1.1).min(p2.1).max(y0);
    let max_y = p0.1.max(p1.1).max(p2.1).min(y0 + h - 1);
    if min_y > max_y {
        return;
    }
    let win_hi = x0 + w - 1;

    for y in min_y..=max_y {
        let mut x_lo = i32::MAX;
        let mut x_hi = i32::MIN;
        for &(a, b) in &edges {
            if a.1 == b.1 {
                if y == a.1 {
                    x_lo = x_lo.min(a.0.min(b.0));
                    x_hi = x_hi.max(a.0.max(b.0));
                }
                continue;
            }
            let (lo, hi) = if a.1 < b.1 { (a, b) } else { (b, a) };
            if y < lo.1 || y > hi.1 {
                continue;
            }
            let dy = (hi.1 - lo.1) as i64;
            let num = (y - lo.1) as i64 * (hi.0 - lo.0) as i64;
            let x = lo.0 + (num / dy) as i32;
            x_lo = x_lo.min(x);
            x_hi = x_hi.max(x);
        }
        let start = x_lo.max(x0);
        let end = x_hi.min(win_hi);
        if start <= end {
            let row = (y - y0) as usize * w as usize;
            strip[row + (start - x0) as usize..=row + (end - x0) as usize].fill(color);
        }
    }
}

/// Draws a crisp ~2 px thick radial seam using exact row spans clipped to the strip, window, and wheel circle.
#[allow(clippy::too_many_arguments)]
fn draw_divider(
    p0: (i32, i32),
    p1: (i32, i32),
    x0: i32,
    w: i32,
    y0: i32,
    h: i32,
    strip: &mut [u16],
    chords: &[i32],
) {
    let min_x = p0.0.min(p1.0);
    let max_x = p0.0.max(p1.0);
    let vx = p1.0 - p0.0;
    let vy = p1.1 - p0.1;
    let win_hi = x0 + w - 1;

    if vy == 0 {
        let min_y = (p0.1 - 1).max(y0);
        let max_y = (p0.1 + 1).min(y0 + h - 1);
        for y in min_y..=max_y {
            let local = (y - y0) as usize;
            let dx_chord = chords[local];
            if dx_chord < 0 {
                continue;
            }
            let xs = min_x.max(CX - dx_chord).max(x0);
            let xe = max_x.min(CX + dx_chord).min(win_hi);
            if xs <= xe {
                let row = local * w as usize;
                strip[row + (xs - x0) as usize..=row + (xe - x0) as usize].fill(BLACK);
            }
        }
        return;
    }

    let min_y = p0.1.min(p1.1).saturating_sub(1).max(y0);
    let max_y = p0.1.max(p1.1).saturating_add(1).min(y0 + h - 1);
    if min_y > max_y {
        return;
    }
    let abs_vy = vy.abs();
    let len = isqrt(vx * vx + vy * vy);
    let hw_q8 = (len * 256) / abs_vy;
    let clamp_lo = min_x - 1;
    let clamp_hi = max_x + 1;

    for y in min_y..=max_y {
        let local = (y - y0) as usize;
        let dx_chord = chords[local];
        if dx_chord < 0 {
            continue;
        }
        let xc_q8 = (p0.0 << 8) + (((y - p0.1) as i64 * (vx as i64) * 256) / vy as i64) as i32;
        let xs = ((xc_q8 - hw_q8 + 255) >> 8).max(clamp_lo).max(CX - dx_chord).max(x0);
        let xe = ((xc_q8 + hw_q8) >> 8).min(clamp_hi).min(CX + dx_chord).min(win_hi);
        if xs <= xe {
            let row = local * w as usize;
            strip[row + (xs - x0) as usize..=row + (xe - x0) as usize].fill(BLACK);
        }
    }
}

fn draw_hub(x0: i32, w: i32, y0: i32, h: i32, strip: &mut [u16]) {
    let min_y = (CY - HUB_RING_R).max(y0);
    let max_y = (CY + HUB_RING_R).min(y0 + h - 1);
    if min_y > max_y {
        return;
    }
    let win_hi = x0 + w - 1;
    let outer2 = HUB_RING_R * HUB_RING_R;
    let inner2 = HUB_R * HUB_R;
    for y in min_y..=max_y {
        let dy = y - CY;
        let dy2 = dy * dy;
        let dx_outer = isqrt(outer2 - dy2);
        let row = (y - y0) as usize * w as usize;
        let xs = (CX - dx_outer).max(x0);
        let xe = (CX + dx_outer).min(win_hi);
        if xs <= xe {
            strip[row + (xs - x0) as usize..=row + (xe - x0) as usize].fill(HUB_RING);
        }
        if dy2 <= inner2 {
            let dx_inner = isqrt(inner2 - dy2);
            let ixs = (CX - dx_inner).max(x0);
            let ixe = (CX + dx_inner).min(win_hi);
            if ixs <= ixe {
                strip[row + (ixs - x0) as usize..=row + (ixe - x0) as usize].fill(HUB_FILL);
            }
        }
    }
}

/// Renders horizontal strip `[x0, x0 + w)` × `[y0, y0 + h)` into `strip[..w * h]`.
#[allow(clippy::too_many_arguments)]
pub fn render_strip(odds: u32, angle: u32, accent: u16, x0: i32, w: i32, y0: i32, h: i32, strip: &mut [u16]) {
    let count = w as usize * h as usize;
    strip[..count].fill(BLACK);

    let r2 = WHEEL_R * WHEEL_R;
    let mut chords = [-1i32; STRIP_H];
    let mut any_wheel = false;
    for i in 0..h {
        let dy = (y0 + i) - CY;
        let rem = r2 - dy * dy;
        if rem >= 0 {
            chords[i as usize] = isqrt(rem);
            any_wheel = true;
        }
    }

    if any_wheel {
        let center = (CX, CY);
        let sub = if odds <= 3 { 2 } else { 1 };

        // 1. Fill wedges clipped to circle chord.
        for i in 0..odds {
            let a_start = (i * FULL_TURN) / odds;
            let a_end = if i + 1 == odds { FULL_TURN } else { ((i + 1) * FULL_TURN) / odds };
            let color = if i == 0 {
                accent
            } else if i % 2 == 1 {
                GREY_MID
            } else {
                GREY_DARK
            };
            if sub == 2 {
                let a_mid = (a_start + a_end) / 2;
                let p1 = ray_point(CX, CY, TRI_R, angle.wrapping_add(a_start));
                let pm = ray_point(CX, CY, TRI_R, angle.wrapping_add(a_mid));
                let p2 = ray_point(CX, CY, TRI_R, angle.wrapping_add(a_end));
                fill_tri_clipped(center, p1, pm, color, x0, w, y0, h, strip, &chords);
                fill_tri_clipped(center, pm, p2, color, x0, w, y0, h, strip, &chords);
            } else {
                let p1 = ray_point(CX, CY, TRI_R, angle.wrapping_add(a_start));
                let p2 = ray_point(CX, CY, TRI_R, angle.wrapping_add(a_end));
                fill_tri_clipped(center, p1, p2, color, x0, w, y0, h, strip, &chords);
            }
        }

        // 2. Crisp 2 px black radial divider seams.
        for i in 0..odds {
            let a = angle.wrapping_add((i * FULL_TURN) / odds);
            let p1 = ray_point(CX, CY, WHEEL_R + 2, a);
            draw_divider(center, p1, x0, w, y0, h, strip, &chords);
        }

        // 3. Center hub cap.
        draw_hub(x0, w, y0, h, strip);
    }

    // 4. White top downward selector triangle with 2 px black outline.
    fill_tri(POINTER_OUTLINE[0], POINTER_OUTLINE[1], POINTER_OUTLINE[2], BLACK, x0, w, y0, h, strip);
    fill_tri(POINTER_WHITE[0], POINTER_WHITE[1], POINTER_WHITE[2], WHITE, x0, w, y0, h, strip);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheel::SCREEN;

    const TEST_ACCENT: u16 = 0xFA23;

    fn render_full(odds: u32, angle: u32, accent: u16) -> Vec<u16> {
        let mut fb = vec![0u16; (SCREEN * SCREEN) as usize];
        let mut strip = [0u16; SCREEN as usize * STRIP_H];
        let mut y0 = 0i32;
        while y0 < SCREEN {
            let h = (SCREEN - y0).min(STRIP_H as i32);
            render_strip(odds, angle, accent, 0, SCREEN, y0, h, &mut strip);
            let off = (y0 * SCREEN) as usize;
            let len = (SCREEN * h) as usize;
            fb[off..off + len].copy_from_slice(&strip[..len]);
            y0 += h;
        }
        fb
    }

    fn px(fb: &[u16], x: i32, y: i32) -> u16 {
        fb[(y * SCREEN + x) as usize]
    }

    #[test]
    fn renders_odds_2_with_clean_halves_and_pointer() {
        let fb = render_full(2, 0, TEST_ACCENT);
        // Corners outside wheel are pure black.
        assert_eq!(px(&fb, 0, 0), BLACK);
        assert_eq!(px(&fb, SCREEN - 1, 0), BLACK);
        assert_eq!(px(&fb, 0, SCREEN - 1), BLACK);
        assert_eq!(px(&fb, SCREEN - 1, SCREEN - 1), BLACK);

        // Center hub fill and ring.
        assert_eq!(px(&fb, CX, CY), HUB_FILL);
        assert_eq!(px(&fb, CX + HUB_R + 1, CY), HUB_RING);

        // White top pointer.
        assert_eq!(px(&fb, 233, 25), WHITE);
        assert_eq!(px(&fb, 233, 47), WHITE);

        // Right half = accent, left half = GREY_MID.
        assert_eq!(px(&fb, CX + 100, CY), TEST_ACCENT);
        assert_eq!(px(&fb, CX - 100, CY), GREY_MID);
    }

    #[test]
    fn no_holes_inside_wheel_for_all_odds() {
        for odds in 2..=10u32 {
            let fb = render_full(odds, 7777, TEST_ACCENT);
            let mut holes = 0usize;
            for y in (CY - WHEEL_R + 4)..(CY + WHEEL_R - 4) {
                for x in (CX - WHEEL_R + 4)..(CX + WHEEL_R - 4) {
                    let dx = x - CX;
                    let dy = y - CY;
                    let r2 = dx * dx + dy * dy;
                    if r2 <= (HUB_RING_R + 3) * (HUB_RING_R + 3) || r2 >= (WHEEL_R - 4) * (WHEEL_R - 4) {
                        continue;
                    }
                    // Skip the top pointer region.
                    if y <= 55 && (x - CX).abs() <= 22 {
                        continue;
                    }
                    if px(&fb, x, y) == BLACK {
                        // A black pixel inside the wheel must be part of a divider seam, not a blank hole.
                        // Verify neighbors on a 3x3 cross contain at least one colored pixel.
                        let any_color = px(&fb, x - 2, y) != BLACK
                            || px(&fb, x + 2, y) != BLACK
                            || px(&fb, x, y - 2) != BLACK
                            || px(&fb, x, y + 2) != BLACK;
                        if !any_color {
                            holes += 1;
                        }
                    }
                }
            }
            assert_eq!(holes, 0, "found {holes} blank hole pixels for odds={odds}");
        }
    }

    #[test]
    fn renders_odds_10_with_all_colors_present() {
        let fb = render_full(10, 0, TEST_ACCENT);
        let mut saw_accent = false;
        let mut saw_mid = false;
        let mut saw_dark = false;
        for &c in &fb {
            if c == TEST_ACCENT {
                saw_accent = true;
            } else if c == GREY_MID {
                saw_mid = true;
            } else if c == GREY_DARK {
                saw_dark = true;
            }
        }
        assert!(saw_accent && saw_mid && saw_dark);
    }

    #[test]
    fn windowed_wheel_render_matches_full_screen() {
        for &(odds, angle) in &[(2, 0), (5, 12345), (10, 54321)] {
            let full = render_full(odds, angle, TEST_ACCENT);
            let mut strip = [0u16; WHEEL_W as usize * STRIP_H];
            let mut y0 = WHEEL_Y;
            while y0 < WHEEL_Y + WHEEL_H {
                let h = (WHEEL_Y + WHEEL_H - y0).min(STRIP_H as i32);
                render_strip(odds, angle, TEST_ACCENT, WHEEL_X, WHEEL_W, y0, h, &mut strip);
                for dy in 0..h {
                    let y = y0 + dy;
                    let src_off = (dy * WHEEL_W) as usize;
                    let dst_off = (y * SCREEN + WHEEL_X) as usize;
                    assert_eq!(
                        &strip[src_off..src_off + WHEEL_W as usize],
                        &full[dst_off..dst_off + WHEEL_W as usize],
                        "mismatch at odds={odds}, angle={angle}, y={y}"
                    );
                }
                y0 += h;
            }
        }
    }
}
