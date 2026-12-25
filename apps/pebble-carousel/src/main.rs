#![cfg_attr(
    any(target_os = "none", wp2_sim),
    no_main,
    cfg_attr(target_os = "none", no_std)
)]
#![cfg_attr(
    not(any(target_os = "none", wp2_sim)),
    allow(dead_code, unused_imports)
)]
use cmf_wp2_app::{Api, BUTTON, PAUSE, RESUME, TOUCH_UP, Time};
use face_kit::{AOD, FACE};
#[cfg(any(target_os = "none", wp2_sim))]
cmf_wp2_app::entry!(run);
#[cfg(any(target_os = "none", wp2_sim))]
cmf_wp2_app::app_features!(FACE, cmf_wp2_app::MODEL_WP2);
#[cfg(any(target_os = "none", wp2_sim))]
cmf_wp2_app::app_icon!();
#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}
const WHITE: u16 = 0xffde;
const MASK: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 2, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];
fn digit(a: &Api, d: u8, x: i32, y: i32, w: i32, h: i32, b: i32, color: u16) {
    let n = if b == 0 { 10 } else { 20 };
    for i in 0..n {
        let top = (y - h / 2 + i * h / n).max(if w == 56 { 86 } else { 0 });
        let bottom = (y - h / 2 + (i + 1) * h / n).min(466);
        if bottom <= top {
            continue;
        }
        let q = i * 10 / n;
        let mask = if q == 2 && (d == 2 || d == 7) {
            5
        } else {
            MASK[d as usize][(q / 2) as usize]
        };
        let t = 2 * i + 1 - n;
        let width = w - w * b * (n - t) / (n * 4000);
        let left = x - width / 2 + b * (n * n - t * t) / (n * n * 65);
        let span = |l: i32, r: i32| {
            let start = left + width * l / 100;
            a.rect(
                start as i16,
                top as i16,
                (left + width * r / 100 - start) as u16,
                (bottom - top) as u16,
                color,
            );
        };
        if d == 1 {
            match q {
                0 | 1 => span(14, 64),
                8 | 9 => span(4, 96),
                _ => span(36, 64),
            }
        } else {
            match mask {
                7 => span(if d == 3 && q / 2 == 2 { 24 } else { 0 }, 100),
                5 => {
                    span(0, 28);
                    span(72, 100)
                }
                4 => span(0, 28),
                _ => span(72, 100),
            }
        }
    }
}
fn date(a: &Api, t: Time, shift: i16, color: u16) {
    let mut x = 137 + i32::from(shift);
    for group in [
        &b"SUNMONTUEWEDTHUFRISAT"[(t.weekday % 7 * 3) as usize..][..3],
        &[t.day / 10, t.day % 10],
        &b"JANFEBMARAPRMAYJUNJULAUGSEPOCTNOVDEC"[((t.month.clamp(1, 12) - 1) * 3) as usize..][..3],
    ] {
        for &c in group {
            if c < 10 {
                digit(a, c, x + 9, 51 + i32::from(shift), 18, 25, 0, color)
            } else {
                let rows = match c {
                    b'A' => [31, 17, 31, 17, 17],
                    b'B' => [30, 17, 30, 17, 30],
                    b'C' => [31, 16, 16, 16, 31],
                    b'D' => [30, 17, 17, 17, 30],
                    b'E' => [31, 16, 30, 16, 31],
                    b'F' => [31, 16, 30, 16, 16],
                    b'G' => [31, 16, 23, 17, 31],
                    b'H' => [17, 17, 31, 17, 17],
                    b'I' => [31, 4, 4, 4, 31],
                    b'J' => [31, 1, 1, 17, 31],
                    b'L' => [16, 16, 16, 16, 31],
                    b'M' => [17, 27, 21, 17, 17],
                    b'N' => [17, 25, 21, 19, 17],
                    b'O' => [31, 17, 17, 17, 31],
                    b'P' => [31, 17, 31, 16, 16],
                    b'R' => [31, 17, 31, 20, 18],
                    b'S' => [31, 16, 31, 1, 31],
                    b'T' => [31, 4, 4, 4, 4],
                    b'U' => [17, 17, 17, 17, 31],
                    b'V' => [17, 17, 17, 10, 4],
                    b'W' => [17, 17, 21, 27, 17],
                    b'Y' => [17, 17, 14, 4, 4],
                    _ => [0; 5],
                };
                for (i, row) in rows.iter().enumerate() {
                    for j in 0..5 {
                        if row & (16 >> j) != 0 {
                            a.rect(
                                (x + j * 7 / 2) as i16,
                                39 + shift + i as i16 * 5,
                                5,
                                5,
                                color,
                            )
                        }
                    }
                }
            }
            x += 22;
        }
        x += 8;
    }
}
// Leading and trailing edge positions in thousandths of one reel pitch.
const EDGES: [(i32, i32); 10] = [
    (0, 0),
    (-85, 35),
    (180, -90),
    (730, 290),
    (1140, 850),
    (1060, 1190),
    (955, 985),
    (1025, 978),
    (995, 1012),
    (1000, 1000),
];
fn run(a: &'static Api) -> i32 {
    a.status_bar(false);
    let (mut ambient, mut paused, mut seconds) = (false, false, false);
    let mut last = [255; 4];
    let mut start = a.now();
    let mut moving = [true; 4];
    let mut entering = true;
    let mut previous_day = 0;
    let mut switch_from = None;
    loop {
        let mut delay = 60000;
        if !paused {
            if let Some(t) = a.time() {
                let sec = seconds && !ambient;
                let (l, r) = if sec {
                    (t.minute, t.second)
                } else {
                    (t.hour, t.minute)
                };
                let live = [l / 10, l % 10, r / 10, r % 10];
                // Finish the mode change before applying a tick that arrived mid-roll.
                let digits = if switch_from.is_some() && last != [255; 4] {
                    last
                } else {
                    live
                };
                let l = digits[0] * 10 + digits[1];
                let now = a.now();
                if digits != last {
                    for k in 0..4 {
                        moving[k] =
                            digits[k] != last[k] || (moving[k] && now.wrapping_sub(start) < 500)
                    }
                    if !entering || last == [255; 4] {
                        start = now;
                    }
                    last = digits;
                }
                let frame = (now.wrapping_sub(start).min(1000) * 24 / 1000) as usize;
                let half = if entering {
                    [2, 5, 16, 39, 60, 65, 57, 51, 53, 54][frame.min(9)]
                } else {
                    54
                };
                let shift = (t.minute % 5) as i16 * 2 - 4;
                if ambient {
                    a.rect(0, 0, 466, 466, 0);
                    date(a, t, shift, 0x8c51);
                } else {
                    if (entering && frame == 0) || previous_day != t.day {
                        a.rect(0, 0, 466, 86, 0);
                        date(a, t, 0, WHITE);
                        previous_day = t.day;
                    }
                    if entering {
                        if frame == 0 {
                            a.rect(0, 86, 466, 380, 0);
                        }
                        if half < 65 {
                            a.rect(0, 168, 466, (65 - half) as u16, 0);
                            a.rect(0, 233 + half, 466, (65 - half) as u16, 0);
                        }
                        a.rect(0, 233 - half, 466, (2 * half) as u16, 0xf900);
                    }
                }
                for k in 0..4 {
                    let x = 96 + k as i32 * 91;
                    if ambient {
                        digit(
                            a,
                            digits[k],
                            x + shift as i32,
                            233 + shift as i32,
                            56,
                            76,
                            0,
                            0xb596,
                        );
                        continue;
                    }
                    if !moving[k] && !entering {
                        continue;
                    }
                    let step = frame.saturating_sub(3 - k).min(9);
                    if switch_from.is_some() && step == 0 {
                        continue;
                    }
                    let left = x as i16 - 40;
                    a.rect(left, 86, 80, (147 - half) as u16, 0);
                    a.rect(left, 233 + half, 80, (233 - half) as u16, 0);
                    a.rect(left, 233 - half, 80, (2 * half) as u16, 0xf900);
                    let (f, g) = EDGES[if moving[k] {
                        frame.saturating_sub(3 - k).min(9)
                    } else {
                        9
                    }];
                    // Take the shorter route around a decimal reel, preserving the spring at either end.
                    let travel = switch_from.map_or(1, |old: [u8; 4]| {
                        (digits[k] as i32 - old[k] as i32 + 4).rem_euclid(10) - 4
                    });
                    let progress = if switch_from.is_some() {
                        [0, -25, 80, 300, 620, 890, 1030, 1010, 995, 1000][step]
                    } else {
                        (f + g) / 2
                    };
                    let remaining = travel * (1000 - progress);
                    let nearest = (-remaining + 500).div_euclid(1000);
                    for j in nearest - 3..=nearest + 3 {
                        let off = j * 1000 + remaining;
                        let y = 233 + 108 * off / 1000;
                        if y < 32 || y > 517 {
                            continue;
                        }
                        let radix = match k {
                            0 if !sec => 3,
                            0 | 2 => 6,
                            _ => 10,
                        };
                        let d = if switch_from.is_some() && step < 9 && j * travel < 0 {
                            (digits[k] as i32 + j).rem_euclid(10)
                        } else if k == 1 && !sec {
                            (l as i32 + j + 24) % 24 % 10
                        } else {
                            (digits[k] as i32 + j).rem_euclid(radix)
                        };
                        let b = ((f - g) * 118 / 100).clamp(-340, 380)
                            * (2000 - off.abs()).clamp(0, 1000)
                            / 1000;
                        let v = (255 - off.abs() * 105 / 1000).clamp(12, 255) as u16;
                        let color = if off == 0 {
                            WHITE
                        } else {
                            (v >> 3) << 11 | (v >> 2) << 5 | (v >> 3)
                        };
                        let reveal = if entering {
                            [0, 22, 55, 84, 105, 109, 98, 100][frame.saturating_sub(3 - k).min(7)]
                        } else {
                            100
                        };
                        if reveal > 0 {
                            digit(
                                a,
                                d as u8,
                                x,
                                y,
                                56,
                                (76 + 76 * b / 1000) * reveal / 100,
                                b,
                                color,
                            );
                        }
                    }
                }
                if frame >= 12 || ambient {
                    entering = false;
                    switch_from = None;
                }
                a.show();
                delay = if !ambient && frame < 12 {
                    (((frame as u32 + 1) * 1000).div_ceil(24))
                        .saturating_sub(a.now().wrapping_sub(start))
                        .max(1)
                } else {
                    let period = if digits != live {
                        1
                    } else if sec {
                        1000
                    } else {
                        60000 - u32::from(t.second.min(59)) * 1000
                    };
                    period
                        .saturating_sub(t.millis as u32)
                        .saturating_sub(a.now().wrapping_sub(now))
                        .max(1)
                };
            } else {
                delay = 1000
            }
        }
        if let Some(e) = a.event(delay) {
            match e.kind {
                BUTTON => return 0,
                PAUSE => paused = true,
                RESUME => {
                    switch_from = None;
                    entering = true;
                    paused = false;
                    last = [255; 4]
                }
                AOD => {
                    switch_from = None;
                    ambient = e.delta != 0;
                    entering = !ambient;
                    paused = false;
                    last = [255; 4]
                }
                TOUCH_UP if !ambient && !paused => {
                    switch_from = Some(last);
                    entering = false;
                    seconds = !seconds;
                    last = [255; 4]
                }
                _ => {}
            }
        }
    }
}
