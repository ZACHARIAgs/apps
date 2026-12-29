/// Full circle in fixed-point angle units (`0` = 12 o'clock, increasing clockwise).
pub const FULL_TURN: u32 = 65_536;
pub const QUARTER_TURN: u32 = FULL_TURN / 4;

// 65-entry quarter-wave sine table scaled by 16384 (Q14).
const SIN_Q14: [i16; 65] = [
    0, 402, 804, 1205, 1606, 2006, 2404, 2801, 3196, 3590, 3981, 4370, 4756, 5139, 5520, 5897,
    6270, 6639, 7005, 7366, 7723, 8076, 8423, 8765, 9102, 9434, 9760, 10080, 10394, 10702, 11003,
    11297, 11585, 11866, 12140, 12406, 12665, 12916, 13160, 13395, 13623, 13842, 14053, 14256,
    14449, 14635, 14811, 14978, 15137, 15286, 15426, 15557, 15679, 15791, 15893, 15986, 16069,
    16143, 16207, 16261, 16305, 16340, 16364, 16379, 16384,
];

/// Returns `sin(angle)` in Q14 fixed point (`[-16384, 16384]`).
pub fn sin_q14(angle: u32) -> i32 {
    let a = angle & (FULL_TURN - 1);
    let quad = a >> 14;
    let in_quad = a & 0x3FFF;
    let q = match quad {
        0 => in_quad,
        1 => QUARTER_TURN - in_quad,
        2 => in_quad,
        _ => QUARTER_TURN - in_quad,
    };
    let idx = (q >> 8) as usize;
    let val = if idx >= 64 {
        SIN_Q14[64] as i32
    } else {
        let frac = (q & 0xFF) as i32;
        let s0 = SIN_Q14[idx] as i32;
        let s1 = SIN_Q14[idx + 1] as i32;
        s0 + (((s1 - s0) * frac) >> 8)
    };
    if quad >= 2 { -val } else { val }
}

/// Returns `cos(angle)` in Q14 fixed point (`[-16384, 16384]`).
pub fn cos_q14(angle: u32) -> i32 {
    sin_q14(angle.wrapping_add(QUARTER_TURN))
}

#[inline]
fn round_div_16384(v: i32) -> i32 {
    if v >= 0 { (v + 8192) >> 14 } else { -((-v + 8192) >> 14) }
}

/// Point at radius `r` and clockwise `clock_angle` (`0` = 12 o'clock / straight up).
pub fn ray_point(cx: i32, cy: i32, r: i32, clock_angle: u32) -> (i32, i32) {
    let dx = round_div_16384(r * sin_q14(clock_angle));
    let dy = round_div_16384(r * cos_q14(clock_angle));
    (cx + dx, cy - dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardinal_values() {
        assert_eq!(sin_q14(0), 0);
        assert_eq!(cos_q14(0), 16384);
        assert_eq!(sin_q14(QUARTER_TURN), 16384);
        assert_eq!(cos_q14(QUARTER_TURN), 0);
        assert_eq!(sin_q14(QUARTER_TURN * 2), 0);
        assert_eq!(cos_q14(QUARTER_TURN * 2), -16384);
        assert_eq!(sin_q14(QUARTER_TURN * 3), -16384);
        assert_eq!(cos_q14(QUARTER_TURN * 3), 0);
    }

    #[test]
    fn symmetry_and_octants() {
        let s45 = sin_q14(FULL_TURN / 8);
        let c45 = cos_q14(FULL_TURN / 8);
        assert!((s45 - 11585).abs() <= 2);
        assert_eq!(s45, c45);
        for step in 0..64u32 {
            let a = step * 1024;
            assert_eq!(sin_q14(a), -sin_q14(FULL_TURN - a));
            assert_eq!(cos_q14(a), cos_q14(FULL_TURN - a));
        }
    }

    #[test]
    fn ray_point_clockwise_from_top() {
        assert_eq!(ray_point(233, 240, 200, 0), (233, 40));
        assert_eq!(ray_point(233, 240, 200, QUARTER_TURN), (433, 240));
        assert_eq!(ray_point(233, 240, 200, QUARTER_TURN * 2), (233, 440));
        assert_eq!(ray_point(233, 240, 200, QUARTER_TURN * 3), (33, 240));
    }

    #[test]
    fn lut_matches_trig_within_tolerance() {
        for deg in 0..360u32 {
            let a = (deg * FULL_TURN) / 360;
            let rad = (a as f64) * core::f64::consts::TAU / (FULL_TURN as f64);
            let want_s = (rad.sin() * 16384.0).round() as i32;
            let want_c = (rad.cos() * 16384.0).round() as i32;
            assert!((sin_q14(a) - want_s).abs() <= 6, "sin mismatch at {deg}°");
            assert!((cos_q14(a) - want_c).abs() <= 6, "cos mismatch at {deg}°");
        }
    }
}
