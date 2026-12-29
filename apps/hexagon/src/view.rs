//! High-contrast OLED strip renderer for Hexagon (466 x 16 scanline strip buffer).

use crate::game::{Game, State, CX, CY, RANK_NAMES, R_CORE, R_PLAYER, SCREEN};
use crate::math::{fill_convex, project, sector_ang, ANG_FULL};

pub const STRIP_H: usize = 16;
const WHITE: u16 = 0xFFFF;
const BLACK: u16 = 0x0000;

#[derive(Clone, Copy)]
struct Palette {
    bg_dark: u16,
    bg_light: u16,
    wall: u16,
    core_fill: u16,
}

const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    (((r as u16) & 0xF8) << 8) | (((g as u16) & 0xFC) << 3) | ((b as u16) >> 3)
}

const PALETTES: [Palette; 6] = [
    // 0: Neon Cyan (Start)
    Palette { bg_dark: rgb565(5, 12, 24), bg_light: rgb565(13, 34, 61), wall: rgb565(0, 240, 255), core_fill: rgb565(3, 19, 30) },
    // 1: Electric Magenta (POINT 10s)
    Palette { bg_dark: rgb565(20, 4, 26), bg_light: rgb565(42, 10, 54), wall: rgb565(255, 46, 151), core_fill: rgb565(24, 3, 30) },
    // 2: Solar Amber (LINE 20s)
    Palette { bg_dark: rgb565(24, 13, 2), bg_light: rgb565(48, 27, 6), wall: rgb565(255, 184, 0), core_fill: rgb565(26, 14, 2) },
    // 3: Acid Lime (TRIANGLE 30s)
    Palette { bg_dark: rgb565(6, 20, 4), bg_light: rgb565(14, 42, 10), wall: rgb565(108, 255, 36), core_fill: rgb565(5, 19, 3) },
    // 4: Overdrive Crimson (SQUARE 45s)
    Palette { bg_dark: rgb565(26, 4, 6), bg_light: rgb565(52, 9, 14), wall: rgb565(255, 43, 58), core_fill: rgb565(25, 3, 4) },
    // 5: Hyper White-Hot (HEXAGON 60s+)
    Palette { bg_dark: rgb565(10, 12, 18), bg_light: rgb565(28, 32, 46), wall: rgb565(255, 255, 255), core_fill: rgb565(12, 14, 22) },
];

fn palette_for(g: &Game) -> Palette {
    if matches!(g.state, State::Dying(_)) {
        return Palette {
            bg_dark: rgb565(45, 8, 12),
            bg_light: rgb565(75, 16, 20),
            wall: WHITE,
            core_fill: rgb565(20, 0, 0),
        };
    }
    if g.rank >= 5 {
        // Hyper strobe between white, cyan, and magenta every beat.
        let pick = ((g.frame / 13) % 3) as usize;
        return match pick {
            0 => PALETTES[5],
            1 => Palette { wall: rgb565(0, 245, 255), ..PALETTES[5] },
            _ => Palette { wall: rgb565(255, 64, 220), ..PALETTES[5] },
        };
    }
    PALETTES[(g.rank as usize).min(5)]
}

/// Crisp 5x7 uppercase bitmap font (each row is 5 bits, MSB on the left).
fn glyph(ch: u8) -> [u8; 7] {
    match ch {
        b'0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        b'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        b'3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        b'4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        b'5' => [0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110],
        b'6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        b'7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        b'8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        b'9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        b'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        b'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        b'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        b'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        b'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        b'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        b'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        b'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        b'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        b'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        b'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        b'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        b'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        b'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        b'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        b'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        b'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        b'.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        b'!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        _ => [0; 7],
    }
}

fn fill_rect_strip(x: i32, y: i32, rw: i32, rh: i32, color: u16, y0: i32, h: i32, strip: &mut [u16]) {
    let sy0 = y.max(y0);
    let sy1 = (y + rh).min(y0 + h);
    let sx0 = x.max(0);
    let sx1 = (x + rw).min(SCREEN);
    if sy0 >= sy1 || sx0 >= sx1 {
        return;
    }
    for py in sy0..sy1 {
        let row = ((py - y0) * SCREEN) as usize;
        strip[row + sx0 as usize..row + sx1 as usize].fill(color);
    }
}

fn draw_text_centered(text: &str, cy: i32, scale: i32, color: u16, shadow: bool, y0: i32, h: i32, strip: &mut [u16]) {
    let n = text.len() as i32;
    if n == 0 {
        return;
    }
    let ch_w = 5 * scale;
    let pitch = 6 * scale;
    let total_w = n * pitch - scale;
    let x_start = CX - total_w / 2;
    let y_start = cy - (7 * scale) / 2;
    if y_start + 7 * scale + scale <= y0 || y_start >= y0 + h {
        return;
    }
    for (i, b) in text.bytes().enumerate() {
        let g = glyph(b);
        let gx = x_start + i as i32 * pitch;
        if shadow {
            for (r, &bits) in g.iter().enumerate() {
                for c in 0..5 {
                    if (bits >> (4 - c)) & 1 != 0 {
                        fill_rect_strip(gx + c * scale + 2, y_start + r as i32 * scale + 2, scale, scale, BLACK, y0, h, strip);
                    }
                }
            }
        }
        for (r, &bits) in g.iter().enumerate() {
            for c in 0..5 {
                if (bits >> (4 - c)) & 1 != 0 {
                    fill_rect_strip(gx + c * scale, y_start + r as i32 * scale, scale, scale, color, y0, h, strip);
                }
            }
        }
        let _ = ch_w;
    }
}

/// Formats centiseconds as `"SS.CC"` (or `"SSS.C"` above 99s) into `out`.
fn fmt_time<'a>(cs: u32, tenths_only: bool, out: &'a mut [u8; 10]) -> &'a str {
    let secs = cs / 100;
    let mut n = 0usize;
    let mut digits = [0u8; 4];
    let mut k = 0usize;
    let mut v = secs.min(9999);
    if v == 0 {
        digits[0] = b'0';
        k = 1;
    } else {
        while v > 0 && k < 4 {
            digits[k] = b'0' + (v % 10) as u8;
            v /= 10;
            k += 1;
        }
    }
    for i in (0..k).rev() {
        out[n] = digits[i];
        n += 1;
    }
    out[n] = b'.';
    n += 1;
    if tenths_only {
        out[n] = b'0' + ((cs / 10) % 10) as u8;
        n += 1;
    } else {
        out[n] = b'0' + ((cs / 10) % 10) as u8;
        n += 1;
        out[n] = b'0' + (cs % 10) as u8;
        n += 1;
    }
    core::str::from_utf8(&out[..n]).unwrap_or("0.0")
}

/// Renders rows `[y0, y0 + h)` of the full 466x466 frame into `strip`.
pub fn render_strip(g: &Game, y0: i32, h: i32, strip: &mut [u16]) {
    let pal = palette_for(g);
    let len = (SCREEN * h) as usize;
    strip[..len].fill(pal.bg_dark);

    let wa = g.world_ang;

    // 1. Alternating rotating background wedges (classic 6-sector tunnel).
    for s in [0, 2, 4] {
        let a0 = wa + sector_ang(s);
        let a1 = wa + sector_ang(s + 1);
        let p0 = (CX, CY);
        let p1 = project(CX, CY, 340, a0);
        let p2 = project(CX, CY, 340, a1);
        fill_convex(&[p0, p1, p2], pal.bg_light, y0, h, SCREEN, strip);
    }

    // 2. Closing trapezoid walls.
    let pulse = g.beat_pulse();
    for i in 0..g.wall_count {
        let w = g.walls[i];
        let r0 = w.r_px().max(R_CORE - 2);
        let r1 = (w.r_px() + w.thick).min(300);
        if r1 <= r0 {
            continue;
        }
        let a0 = wa + sector_ang(i32::from(w.sector));
        let a1 = wa + sector_ang(i32::from(w.sector) + 1);
        let pts = [
            project(CX, CY, r0, a0),
            project(CX, CY, r1, a0),
            project(CX, CY, r1, a1),
            project(CX, CY, r0, a1),
        ];
        fill_convex(&pts, pal.wall, y0, h, SCREEN, strip);
    }

    // 3. Center pulsing hexagon border + dark OLED core.
    let mut outer = [(0, 0); 6];
    let mut inner = [(0, 0); 6];
    let r_out = R_CORE + pulse;
    let r_in = R_CORE - 6 + pulse;
    for s in 0..6 {
        let a = wa + sector_ang(s);
        outer[s as usize] = project(CX, CY, r_out, a);
        inner[s as usize] = project(CX, CY, r_in, a);
    }
    fill_convex(&outer, pal.wall, y0, h, SCREEN, strip);
    fill_convex(&inner, pal.core_fill, y0, h, SCREEN, strip);

    // 4. Orbiting player arrow (dark halo + crisp white triangle).
    let pa = wa + g.player_ang;
    let halo = [
        project(CX, CY, R_PLAYER + 14 + pulse / 2, pa),
        project(CX, CY, R_PLAYER - 4 + pulse / 2, pa - 122),
        project(CX, CY, R_PLAYER - 4 + pulse / 2, pa + 122),
    ];
    fill_convex(&halo, BLACK, y0, h, SCREEN, strip);
    let ship = [
        project(CX, CY, R_PLAYER + 11 + pulse / 2, pa),
        project(CX, CY, R_PLAYER - 2 + pulse / 2, pa - 92),
        project(CX, CY, R_PLAYER - 2 + pulse / 2, pa + 92),
    ];
    fill_convex(&ship, WHITE, y0, h, SCREEN, strip);

    // 5. Crisp centered HUD overlays.
    match g.state {
        State::Playing => {
            let mut tb = [0u8; 10];
            let s = fmt_time(g.elapsed_cs(), true, &mut tb);
            draw_text_centered(s, CY, 2, WHITE, false, y0, h, strip);
            if g.rank_flash > 0 && (g.rank_flash / 4) % 2 == 0 {
                let name = RANK_NAMES[(g.rank as usize).min(5)];
                draw_text_centered(name, 78, 3, pal.wall, true, y0, h, strip);
            }
        }
        State::Title => {
            draw_text_centered("HEXAGON", 92, 5, WHITE, true, y0, h, strip);
            if g.best_cs > 0 {
                let mut tb = [0u8; 10];
                let t = fmt_time(g.best_cs, false, &mut tb);
                let mut label = [b' '; 16];
                let pre = b"BEST ";
                label[..pre.len()].copy_from_slice(pre);
                label[pre.len()..pre.len() + t.len()].copy_from_slice(t.as_bytes());
                let s = core::str::from_utf8(&label[..pre.len() + t.len()]).unwrap_or("");
                draw_text_centered(s, 336, 3, pal.wall, true, y0, h, strip);
            }
            if (g.frame / 14) % 2 == 0 {
                draw_text_centered("TAP OR TURN", 386, 2, WHITE, true, y0, h, strip);
            }
        }
        State::Dying(_) => {}
        State::Over => {
            fill_rect_strip(88, 128, 290, 210, pal.core_fill, y0, h, strip);
            // Crisp top/bottom border stripes on plaque
            fill_rect_strip(88, 128, 290, 5, pal.wall, y0, h, strip);
            fill_rect_strip(88, 333, 290, 5, pal.wall, y0, h, strip);

            let head = if g.new_best { "NEW BEST!" } else { "GAME OVER" };
            draw_text_centered(head, 166, 3, if g.new_best { pal.wall } else { WHITE }, true, y0, h, strip);

            let mut tb = [0u8; 10];
            let t = fmt_time(g.elapsed_cs(), false, &mut tb);
            let mut sb = [b' '; 12];
            sb[..t.len()].copy_from_slice(t.as_bytes());
            sb[t.len()] = b'S';
            let score_s = core::str::from_utf8(&sb[..t.len() + 1]).unwrap_or("0.00S");
            draw_text_centered(score_s, 224, 5, WHITE, true, y0, h, strip);

            if g.rank > 0 {
                draw_text_centered(RANK_NAMES[(g.rank as usize).min(5)], 274, 2, pal.wall, false, y0, h, strip);
            }
            draw_text_centered("TAP OR TURN", 308, 2, WHITE, false, y0, h, strip);
            let _ = ANG_FULL;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_states_without_panicking() {
        let mut strip = [0u16; SCREEN as usize * STRIP_H];
        let mut g = Game::new(99, 1234);
        render_strip(&g, 0, STRIP_H as i32, &mut strip);
        render_strip(&g, 224, STRIP_H as i32, &mut strip);
        assert!(strip.iter().any(|&p| p != 0));

        g.start();
        for _ in 0..25 {
            g.step();
        }
        render_strip(&g, 224, STRIP_H as i32, &mut strip);
        assert!(strip.iter().any(|&p| p == WHITE));

        g.state = State::Over;
        g.new_best = true;
        render_strip(&g, 208, STRIP_H as i32, &mut strip);
        assert!(strip.iter().any(|&p| p == WHITE));
    }
}
