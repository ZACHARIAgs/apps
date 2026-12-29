// Pure no_std coordinate formatting (rounded to 5 decimal places) and GPS display state.
// Shared by the device build and host unit tests (`cargo test -p coords`).

pub const ANIM_FRAME_MS: u32 = 33;
pub const STEP_MS: u32 = 960;
const MOVE_MS: u32 = 800;

/// Equilateral triangle vertices (dx, dy) relative to screen center (circumradius 40 px, center y +14).
pub const POS_12: (i16, i16) = (0, -26);
pub const POS_4: (i16, i16) = (35, 34);
pub const POS_8: (i16, i16) = (-35, 34);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GpsState {
    pub sats: u8,
    pub fix: u8,
    pub lat_e7: i32,
    pub lon_e7: i32,
    pub anim_ms: u32,
    pub gps_ok: bool,
}

impl Default for GpsState {
    fn default() -> Self {
        GpsState { sats: 0, fix: 0, lat_e7: 0, lon_e7: 0, anim_ms: 0, gps_ok: true }
    }
}

/// Formats a signed `1e-7`-degree coordinate rounded half-away-from-zero to exactly 5 decimal places.
/// Never emits more than 5 decimal places and suppresses `-0.00000`.
pub fn format_coord(e7: i32, buf: &mut [u8; 16]) -> &str {
    let neg = e7 < 0;
    let abs_e7 = e7.unsigned_abs() as u64;
    let rounded_e5 = (abs_e7 + 50) / 100;
    let whole = rounded_e5 / 100_000;
    let frac = rounded_e5 % 100_000;

    let mut pos = 0usize;
    if neg && rounded_e5 != 0 {
        buf[pos] = b'-';
        pos += 1;
    }

    let mut digits = [0u8; 10];
    let mut n = 0usize;
    let mut w = whole;
    loop {
        digits[n] = b'0' + (w % 10) as u8;
        n += 1;
        w /= 10;
        if w == 0 {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        buf[pos] = digits[n];
        pos += 1;
    }

    buf[pos] = b'.';
    pos += 1;

    let mut f = frac;
    for i in (0..5).rev() {
        buf[pos + i] = b'0' + (f % 10) as u8;
        f /= 10;
    }
    pos += 5;

    core::str::from_utf8(&buf[..pos]).unwrap_or("0.00000")
}

/// Formats the satellite count label shown at the top of the screen.
pub fn format_sats(sats: u8, buf: &mut [u8; 20]) -> &str {
    let mut pos = 0usize;
    let mut digits = [0u8; 3];
    let mut n = 0usize;
    let mut v = sats;
    loop {
        digits[n] = b'0' + (v % 10);
        n += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        buf[pos] = digits[n];
        pos += 1;
    }
    let suffix: &[u8] = if sats == 1 { b" satellite" } else { b" satellites" };
    buf[pos..pos + suffix.len()].copy_from_slice(suffix);
    pos += suffix.len();
    core::str::from_utf8(&buf[..pos]).unwrap_or("0 satellites")
}

/// Cubic ease-in-out curve mapping `0..MOVE_MS` -> `0..=1024`, holding `1024` during the settle pause.
pub fn ease_in_out_q10(phase_ms: u32) -> i32 {
    if phase_ms >= MOVE_MS {
        return 1024;
    }
    let u = ((phase_ms as u64) * 1024) / (MOVE_MS as u64);
    let q = if u <= 512 {
        (4 * u * u * u) / (1024 * 1024)
    } else {
        let v = 1024 - u;
        1024 - (4 * v * v * v) / (1024 * 1024)
    };
    q as i32
}

fn lerp_i16(a: i16, b: i16, e_q10: i32) -> i16 {
    let d = (b - a) as i32;
    let half = if d >= 0 { 512 } else { -512 };
    a + ((d * e_q10 + half) / 1024) as i16
}

/// Positions of the 3 dots gliding along straight lines between clock positions:
/// `12 -> 8` (top to left), `8 -> 4` (left to right), `4 -> 12` (right to top).
pub fn spinner_positions(elapsed_ms: u32) -> [(i16, i16); 3] {
    let e = ease_in_out_q10(elapsed_ms % STEP_MS);
    [
        (lerp_i16(POS_12.0, POS_8.0, e), lerp_i16(POS_12.1, POS_8.1, e)),
        (lerp_i16(POS_8.0, POS_4.0, e), lerp_i16(POS_8.1, POS_4.1, e)),
        (lerp_i16(POS_4.0, POS_12.0, e), lerp_i16(POS_4.1, POS_12.1, e)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;

    fn c(e7: i32) -> &'static str {
        let mut b = [0u8; 16];
        std::boxed::Box::leak(std::string::String::from(format_coord(e7, &mut b)).into_boxed_str())
    }

    #[test]
    fn rounds_coords_to_exact_five_decimals() {
        assert_eq!(c(377_749_299), "37.77493");
        assert_eq!(c(-1_224_194_155), "-122.41942");
        assert_eq!(c(0), "0.00000");
        assert_eq!(c(-49), "0.00000");
        assert_eq!(c(-50), "-0.00001");
        assert_eq!(c(49), "0.00000");
        assert_eq!(c(50), "0.00001");
        assert_eq!(c(1_800_000_000), "180.00000");
        assert_eq!(c(-1_800_000_000), "-180.00000");
        assert_eq!(c(900_000_000), "90.00000");
        assert_eq!(c(-900_000_000), "-90.00000");
        assert_eq!(c(1_234_567_890), "123.45679");
        // Check decimal count is always <= 5 (in fact always exactly 5).
        for sample in [0, 1, -1, 123456, -987654321, 1_799_999_999] {
            let s = c(sample);
            let frac = s.split_once('.').unwrap().1;
            assert_eq!(frac.len(), 5, "{s}");
        }
    }

    #[test]
    fn formats_satellite_counts() {
        let mut b = [0u8; 20];
        assert_eq!(format_sats(0, &mut b), "0 satellites");
        assert_eq!(format_sats(1, &mut b), "1 satellite");
        assert_eq!(format_sats(12, &mut b), "12 satellites");
        assert_eq!(format_sats(99, &mut b), "99 satellites");
    }

    #[test]
    fn spinner_moves_straight_with_ease_in_out_and_no_overlap() {
        assert_eq!(spinner_positions(0), [POS_12, POS_8, POS_4]);
        assert_eq!(spinner_positions(MOVE_MS), [POS_8, POS_4, POS_12]);
        assert_eq!(spinner_positions(STEP_MS - 1), [POS_8, POS_4, POS_12]);
        assert_eq!(spinner_positions(STEP_MS), [POS_12, POS_8, POS_4]);

        assert_eq!(ease_in_out_q10(0), 0);
        assert_eq!(ease_in_out_q10(MOVE_MS / 2), 512);
        assert_eq!(ease_in_out_q10(MOVE_MS), 1024);

        // Monotonic and slower at endpoints than midpoint.
        let mut prev = -1;
        for ms in (0..=MOVE_MS).step_by(20) {
            let cur = ease_in_out_q10(ms);
            assert!(cur >= prev);
            prev = cur;
        }
        let start_step = ease_in_out_q10(100) - ease_in_out_q10(0);
        let mid_step = ease_in_out_q10(MOVE_MS / 2 + 50) - ease_in_out_q10(MOVE_MS / 2 - 50);
        let end_step = ease_in_out_q10(MOVE_MS) - ease_in_out_q10(MOVE_MS - 100);
        assert!(start_step < mid_step);
        assert!(end_step < mid_step);
        assert!((start_step - end_step).abs() <= 2);

        // Minimum center-to-center distance >= 34 px (24 px dots always keep >= 10 px gap).
        let mut min_d2 = i32::MAX;
        for ms in (0..STEP_MS).step_by(10) {
            let p = spinner_positions(ms);
            for (i, j) in [(0, 1), (1, 2), (0, 2)] {
                let dx = (p[i].0 - p[j].0) as i32;
                let dy = (p[i].1 - p[j].1) as i32;
                let d2 = dx * dx + dy * dy;
                if d2 < min_d2 {
                    min_d2 = d2;
                }
            }
            // Dot 1 moves strictly along the horizontal chord y == POS_8.1.
            assert_eq!(p[1].1, POS_8.1);
            // Dot 0 stays strictly on the straight chord POS_12 -> POS_8 (within 1 px rounding).
            let cross0 = ((p[0].0 - POS_12.0) as i32) * ((POS_8.1 - POS_12.1) as i32)
                - ((p[0].1 - POS_12.1) as i32) * ((POS_8.0 - POS_12.0) as i32);
            assert!(cross0.abs() <= 60, "dot 0 drifted off chord: {cross0}");
            // Dot 2 stays strictly on the straight chord POS_4 -> POS_12 (within 1 px rounding).
            let cross2 = ((p[2].0 - POS_4.0) as i32) * ((POS_12.1 - POS_4.1) as i32)
                - ((p[2].1 - POS_4.1) as i32) * ((POS_12.0 - POS_4.0) as i32);
            assert!(cross2.abs() <= 60, "dot 2 drifted off chord: {cross2}");
        }
        assert!(min_d2 >= 34 * 34, "dots too close: d2={min_d2}");
    }
}
