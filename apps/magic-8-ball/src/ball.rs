// Pure no_std answers, PRNG, accelerometer shake detector, and triangle geometry.
// Shared by the device build and host unit tests (`cargo test -p magic-8-ball`).

pub const SCREEN: i16 = 466;
pub const CX: i16 = SCREEN / 2;

// Pointing-down triangle inside the deep-blue liquid window (cy = 232, r = 166).
pub const WIN_CY: i16 = 232;
pub const WIN_R: i16 = 166;
pub const TRI_TOP: i16 = 156;
pub const TRI_BOT: i16 = 366;
pub const TRI_HW: i16 = 136;

pub const ANSWERS: [&[&str]; 20] = [
    &["IT IS", "CERTAIN"],
    &["IT IS", "DECIDEDLY", "SO"],
    &["WITHOUT", "A DOUBT"],
    &["YES", "DEFINITELY"],
    &["YOU MAY", "RELY ON", "IT"],
    &["AS I SEE", "IT, YES"],
    &["MOST", "LIKELY"],
    &["OUTLOOK", "GOOD"],
    &["YES"],
    &["SIGNS POINT", "TO YES"],
    &["REPLY HAZY", "TRY AGAIN"],
    &["ASK AGAIN", "LATER"],
    &["BETTER NOT", "TELL YOU", "NOW"],
    &["CANNOT", "PREDICT", "NOW"],
    &["CONCENTRATE", "AND ASK", "AGAIN"],
    &["DON'T COUNT", "ON IT"],
    &["MY REPLY", "IS NO"],
    &["MY SOURCES", "SAY NO"],
    &["OUTLOOK NOT", "SO GOOD"],
    &["VERY", "DOUBTFUL"],
];

/// Simple zero-alloc xorshift32 PRNG mixed with clock and accelerometer entropy.
pub struct Rng {
    state: u32,
}

impl Rng {
    pub const fn new(seed: u32) -> Self {
        Rng { state: if seed == 0 { 0x8B42_19A7 } else { seed } }
    }

    pub fn mix(&mut self, value: u32) {
        self.state ^= value.wrapping_mul(0x9E37_79B9).rotate_left(7);
        if self.state == 0 {
            self.state = 0x8B42_19A7;
        }
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    pub fn pick_answer(&mut self, last: Option<usize>) -> usize {
        let n = ANSWERS.len();
        let raw = (self.next_u32() as usize) % n;
        if last == Some(raw) {
            (raw + 1 + (self.next_u32() as usize % (n - 1))) % n
        } else {
            raw
        }
    }
}

/// Detects a deliberate wrist shake: two acceleration/jerk peaks within 450 ms, with an 800 ms cooldown.
pub struct ShakeDetector {
    prev: Option<[i16; 3]>,
    first_peak_ms: Option<u32>,
    cooldown_until: u32,
    cooling: bool,
}

impl ShakeDetector {
    pub const fn new() -> Self {
        ShakeDetector {
            prev: None,
            first_peak_ms: None,
            cooldown_until: 0,
            cooling: false,
        }
    }

    pub fn reset(&mut self) {
        self.prev = None;
        self.first_peak_ms = None;
    }

    pub fn feed(&mut self, accel: [i16; 3], now_ms: u32) -> bool {
        let (ax, ay, az) = (accel[0] as i64, accel[1] as i64, accel[2] as i64);
        let mag_sq = ax * ax + ay * ay + az * az;
        let jerk = match self.prev {
            Some([px, py, pz]) => {
                (ax - px as i64).abs() + (ay - py as i64).abs() + (az - pz as i64).abs()
            }
            None => 0,
        };
        self.prev = Some(accel);

        if self.cooling {
            if (now_ms.wrapping_sub(self.cooldown_until) as i32) < 0 {
                return false;
            }
            self.cooling = false;
        }

        // > ~1.7 g total acceleration (1700^2 = 2_890_000) or sharp jerk > 1.3 g between samples.
        let peak = mag_sq > 2_890_000 || jerk > 1300;
        if !peak {
            if let Some(t0) = self.first_peak_ms {
                if now_ms.wrapping_sub(t0) > 450 {
                    self.first_peak_ms = None;
                }
            }
            return false;
        }

        match self.first_peak_ms {
            Some(t0) if now_ms.wrapping_sub(t0) <= 450 && now_ms != t0 => {
                self.first_peak_ms = None;
                self.cooldown_until = now_ms.wrapping_add(800);
                self.cooling = true;
                true
            }
            _ => {
                self.first_peak_ms = Some(now_ms);
                false
            }
        }
    }
}

/// Half-width at screen row `y` for the pointing-down triangle shifted vertically by `oy`.
pub fn tri_half_width(y: i16, oy: i16) -> Option<i16> {
    let top = TRI_TOP + oy;
    let bot = TRI_BOT + oy;
    if y < top || y > bot {
        return None;
    }
    let h = (bot - top) as i32;
    let hw = (TRI_HW as i32 * (bot - y) as i32) / h;
    Some(hw as i16)
}

/// Top Y coordinate for answer line `idx` out of `count` (1, 2, or 3 lines), placed in the wide upper region.
pub fn answer_line_y(count: usize, idx: usize) -> i16 {
    match count {
        1 => 196,
        2 => if idx == 0 { 182 } else { 210 },
        _ => match idx {
            0 => 172,
            1 => 196,
            _ => 220,
        },
    }
}

/// True when touch lift stays near touch down (so a back swipe is never treated as a tap).
pub fn tap_ok(down: (i16, i16), up: (i16, i16)) -> bool {
    let dx = (up.0 as i32 - down.0 as i32).abs();
    let dy = (up.1 as i32 - down.1 as i32).abs();
    dx + dy <= 28
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_twenty_answers_fit_inside_triangle() {
        assert_eq!(ANSWERS.len(), 20);
        for (i, lines) in ANSWERS.iter().enumerate() {
            assert!((1..=3).contains(&lines.len()), "answer {i} line count");
            for (li, text) in lines.iter().enumerate() {
                let y_top = answer_line_y(lines.len(), li);
                let y_bot = y_top + 16;
                let text_hw = (text.len() as i16) * 8;
                let hw_top = tri_half_width(y_top, 0).expect("top inside triangle");
                let hw_bot = tri_half_width(y_bot, 0).expect("bottom inside triangle");
                assert!(
                    text_hw <= hw_top && text_hw <= hw_bot,
                    "answer {i} line {li} ({text:?}) half-width {text_hw} exceeds triangle ({hw_top}, {hw_bot})"
                );
            }
        }
    }

    #[test]
    fn triangle_corners_fit_inside_window_circle() {
        let r_sq = (WIN_R as i32) * (WIN_R as i32);
        let dx = TRI_HW as i32;
        let dy_top = (TRI_TOP - WIN_CY) as i32;
        let dy_bot = (TRI_BOT - WIN_CY) as i32;
        assert!(dx * dx + dy_top * dy_top < r_sq);
        assert!(dy_bot * dy_bot < r_sq);
    }

    #[test]
    fn rng_never_repeats_and_covers_all_answers() {
        let mut rng = Rng::new(12345);
        let mut seen = [false; 20];
        let mut last = None;
        for _ in 0..400 {
            let pick = rng.pick_answer(last);
            assert!(pick < ANSWERS.len());
            assert_ne!(last, Some(pick));
            seen[pick] = true;
            last = Some(pick);
        }
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn shake_detector_filters_noise_and_enforces_cooldown() {
        let mut sd = ShakeDetector::new();
        // Stationary at 1 g.
        assert!(!sd.feed([0, 0, 1000], 0));
        assert!(!sd.feed([10, -5, 995], 40));
        // Single gentle bump doesn't trigger.
        assert!(!sd.feed([0, 0, 1900], 100));
        assert!(!sd.feed([0, 0, 1000], 700)); // > 450 ms later, first peak expired
        // Two peaks within 450 ms trigger.
        assert!(!sd.feed([1800, 0, 1000], 1000));
        assert!(sd.feed([-1800, 0, 1000], 1120));
        // Cooldown ignores immediate follow-up shakes for 800 ms.
        assert!(!sd.feed([2000, 0, 1000], 1200));
        assert!(!sd.feed([-2000, 0, 1000], 1300));
        // After cooldown, shakes work again.
        assert!(!sd.feed([2000, 0, 1000], 2000));
        assert!(sd.feed([-2000, 0, 1000], 2100));
    }

    #[test]
    fn tap_ok_distinguishes_taps_from_swipes() {
        assert!(tap_ok((200, 200), (208, 206)));
        assert!(!tap_ok((40, 233), (200, 233)));
    }
}
