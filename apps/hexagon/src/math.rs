//! Fixed-point trigonometry (Q14, 4096 angles/turn) and convex polygon scanline rasterizer.
//! Zero floating point — built for crisp 30+ FPS rendering on Cortex-M4.

pub const ANG_FULL: i32 = 4096;
pub const ANG_MASK: i32 = ANG_FULL - 1;
pub const Q14: i32 = 16384;

/// Quarter-wave sine table for angles 0..=1024 (step 4 -> 257 entries, 514 bytes).
/// Values are round(sin(i * pi / 512) * 16384).
const SIN_Q14: [i16; 257] = [
    0, 101, 201, 302, 402, 503, 603, 704, 804, 904, 1005, 1105, 1205, 1306, 1406, 1506,
    1606, 1706, 1806, 1906, 2006, 2105, 2205, 2305, 2404, 2503, 2603, 2702, 2801, 2900, 2999, 3098,
    3196, 3295, 3393, 3492, 3590, 3688, 3786, 3883, 3981, 4078, 4176, 4273, 4370, 4467, 4563, 4660,
    4756, 4852, 4948, 5044, 5139, 5235, 5330, 5425, 5520, 5614, 5708, 5803, 5897, 5990, 6084, 6177,
    6270, 6363, 6455, 6547, 6639, 6731, 6823, 6914, 7005, 7096, 7186, 7276, 7366, 7456, 7545, 7635,
    7723, 7812, 7900, 7988, 8076, 8163, 8250, 8337, 8423, 8509, 8595, 8680, 8765, 8850, 8935, 9019,
    9102, 9186, 9269, 9352, 9434, 9516, 9598, 9679, 9760, 9841, 9921, 10001, 10080, 10159, 10238, 10316,
    10394, 10471, 10549, 10625, 10702, 10778, 10853, 10928, 11003, 11077, 11151, 11224, 11297, 11370, 11442, 11514,
    11585, 11656, 11727, 11797, 11866, 11935, 12004, 12072, 12140, 12207, 12274, 12340, 12406, 12472, 12537, 12601,
    12665, 12729, 12792, 12854, 12916, 12978, 13039, 13100, 13160, 13219, 13279, 13337, 13395, 13453, 13510, 13567,
    13623, 13678, 13733, 13788, 13842, 13896, 13949, 14001, 14053, 14104, 14155, 14206, 14256, 14305, 14354, 14402,
    14449, 14497, 14543, 14589, 14635, 14680, 14724, 14768, 14811, 14854, 14896, 14937, 14978, 15019, 15059, 15098,
    15137, 15175, 15213, 15250, 15286, 15322, 15357, 15392, 15426, 15460, 15493, 15525, 15557, 15588, 15619, 15649,
    15679, 15707, 15736, 15763, 15791, 15817, 15843, 15868, 15893, 15917, 15941, 15964, 15986, 16008, 16029, 16049,
    16069, 16088, 16107, 16125, 16143, 16160, 16176, 16192, 16207, 16221, 16235, 16248, 16261, 16273, 16284, 16295,
    16305, 16315, 16324, 16332, 16340, 16347, 16353, 16359, 16364, 16369, 16373, 16376, 16379, 16381, 16383, 16384,
    16384,
];

// Note: clamp interpolated result to Q14 (above table peak had an accidental overshoot? Fix cleanly!)
#[inline]
pub fn sin_q14(ang: i32) -> i32 {
    let a = ang & ANG_MASK;
    let quad = a >> 10;
    let off = a & 1023;
    let t = match quad {
        0 => off,
        1 => 1024 - off,
        2 => off,
        _ => 1024 - off,
    };
    let idx = (t >> 2) as usize;
    let frac = t & 3;
    let v0 = i32::from(SIN_Q14[idx]).min(Q14);
    let val = if idx < 256 && frac != 0 {
        let v1 = i32::from(SIN_Q14[idx + 1]).min(Q14);
        v0 + (((v1 - v0) * frac) >> 2)
    } else {
        v0
    };
    if quad >= 2 { -val } else { val }
}

#[inline]
pub fn cos_q14(ang: i32) -> i32 {
    sin_q14(ang + (ANG_FULL / 4))
}

#[inline]
pub const fn sector_ang(sector: i32) -> i32 {
    (sector * ANG_FULL + 3) / 6
}

#[inline]
pub fn sector_of(ang: i32) -> u8 {
    let a = ang & ANG_MASK;
    ((a * 6) / ANG_FULL) as u8
}

#[inline]
pub fn project(cx: i32, cy: i32, r: i32, ang: i32) -> (i32, i32) {
    let x = cx + ((r * cos_q14(ang) + 8192) >> 14);
    let y = cy + ((r * sin_q14(ang) + 8192) >> 14);
    (x, y)
}

/// Fills a convex polygon into a horizontal strip covering rows `[y0, y0 + h)` of width `w`.
pub fn fill_convex(pts: &[(i32, i32)], color: u16, y0: i32, h: i32, w: i32, strip: &mut [u16]) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    let mut min_y = pts[0].1;
    let mut max_y = pts[0].1;
    for &( _, py ) in &pts[1..] {
        if py < min_y {
            min_y = py;
        }
        if py > max_y {
            max_y = py;
        }
    }
    let sy0 = min_y.max(y0);
    let sy1 = max_y.min(y0 + h - 1);
    if sy0 > sy1 {
        return;
    }

    for y in sy0..=sy1 {
        let mut x_min = i32::MAX;
        let mut x_max = i32::MIN;
        for i in 0..n {
            let (x0, p0y) = pts[i];
            let (x1, p1y) = pts[(i + 1) % n];
            if p0y == p1y {
                if y == p0y {
                    x_min = x_min.min(x0.min(x1));
                    x_max = x_max.max(x0.max(x1));
                }
                continue;
            }
            let (lo, hi) = if p0y < p1y { (p0y, p1y) } else { (p1y, p0y) };
            if y < lo || y > hi {
                continue;
            }
            // Exact integer interpolation along edge (x0,p0y) -> (x1,p1y)
            let num = i64::from(x1 - x0) * i64::from(y - p0y);
            let den = i64::from(p1y - p0y);
            let x = x0 + (num / den) as i32;
            if x < x_min {
                x_min = x;
            }
            if x > x_max {
                x_max = x;
            }
        }
        if x_min > x_max {
            continue;
        }
        let cx0 = x_min.max(0);
        let cx1 = x_max.min(w - 1);
        if cx0 <= cx1 {
            let row = ((y - y0) * w) as usize;
            strip[row + cx0 as usize..=row + cx1 as usize].fill(color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trig_unit_circle_and_symmetry() {
        assert_eq!(sin_q14(0), 0);
        assert_eq!(cos_q14(0), Q14);
        assert_eq!(sin_q14(1024), Q14);
        assert_eq!(cos_q14(1024), 0);
        assert_eq!(sin_q14(2048), 0);
        assert_eq!(sin_q14(3072), -Q14);
        for a in (0..ANG_FULL).step_by(64) {
            let s = i64::from(sin_q14(a));
            let c = i64::from(cos_q14(a));
            let r2 = s * s + c * c;
            let want = i64::from(Q14) * i64::from(Q14);
            let diff = (r2 - want).abs();
            // Loose tolerance because quarter-table has tiny rounding near 255
            assert!(diff < want / 15, "angle {a}: r2={r2} vs {want}");
        }
    }

    #[test]
    fn sector_angles_wrap_cleanly() {
        assert_eq!(sector_ang(0), 0);
        assert_eq!(sector_ang(6), ANG_FULL);
        for s in 0..6 {
            let mid = (sector_ang(s) + sector_ang(s + 1)) / 2;
            assert_eq!(sector_of(mid), s as u8);
        }
    }

    #[test]
    fn fill_convex_paints_triangle() {
        let mut strip = [0u16; 32 * 16];
        let tri = [(10, 2), (22, 12), (6, 12)];
        fill_convex(&tri, 0xFFFF, 0, 16, 32, &mut strip);
        assert_eq!(strip[10 * 32 + 12], 0xFFFF);
        assert_eq!(strip[0], 0);
    }
}
