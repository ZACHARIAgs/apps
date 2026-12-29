use crate::math::FULL_TURN;

pub const SCREEN: i32 = 466;
pub const MIN_ODDS: u32 = 2;
pub const MAX_ODDS: u32 = 10;
pub const FRAME_MS: u32 = 33;
pub const MIN_SPIN_MS: u32 = 3400;
pub const MAX_SPIN_MS: u32 = 4600;
pub const CROWN_STEP_MS: u32 = 90;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpinTick {
    pub entered_accent: bool,
    pub finished: bool,
}

pub struct Wheel {
    odds: u32,
    angle: u32,
    spinning: bool,
    spin_start: u32,
    spin_ms: u32,
    start_angle: u32,
    spin_delta: u32,
    last_crown_at: u32,
    last_crown_dir: i8,
    crown_armed: bool,
    rng: u32,
}

impl Wheel {
    pub fn new(seed: u32) -> Self {
        Self {
            odds: MIN_ODDS,
            angle: 0,
            spinning: false,
            spin_start: 0,
            spin_ms: MIN_SPIN_MS,
            start_angle: 0,
            spin_delta: 0,
            last_crown_at: 0,
            last_crown_dir: 0,
            crown_armed: false,
            rng: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    pub fn odds(&self) -> u32 {
        self.odds
    }

    pub fn is_spinning(&self) -> bool {
        self.spinning
    }

    pub fn display_angle(&self) -> u32 {
        self.angle & (FULL_TURN - 1)
    }

    pub fn wedge_width(&self) -> u32 {
        FULL_TURN / self.odds
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    /// Adjusts the odds (`2..=10`) by one step for a crown turn.
    /// Returns `true` only when `odds` actually changed (so the caller triggers a haptic tick and redraw).
    pub fn adjust_odds(&mut self, delta: i32, now: u32) -> bool {
        if self.spinning || delta == 0 {
            return false;
        }
        let dir: i8 = if delta > 0 { 1 } else { -1 };
        if self.crown_armed
            && dir == self.last_crown_dir
            && (now.wrapping_sub(self.last_crown_at) as i32) < CROWN_STEP_MS as i32
        {
            return false;
        }
        let next = (self.odds as i32 + dir as i32).clamp(MIN_ODDS as i32, MAX_ODDS as i32) as u32;
        if next == self.odds {
            return false;
        }
        self.odds = next;
        self.last_crown_at = now;
        self.last_crown_dir = dir;
        self.crown_armed = true;
        true
    }

    /// Begins a clockwise spin with 2–4 full rotations and a uniformly random landing offset.
    /// Duration scales proportionally from `MIN_SPIN_MS` (2 turns) to `MAX_SPIN_MS` (4 turns).
    /// Returns `false` if already spinning.
    pub fn start_spin(&mut self, now: u32, tx: i32, ty: i32) -> bool {
        if self.spinning {
            return false;
        }
        let mix = now
            .wrapping_mul(2_246_822_519)
            ^ ((tx as u32).wrapping_mul(326_648_9917))
            ^ ((ty as u32).wrapping_mul(668_265_263));
        self.rng ^= mix;
        if self.rng == 0 {
            self.rng = 0xA3C5_9AC3;
        }
        let turns = 2 + (self.next_rand() % 2); // 2 or 3 full turns
        let offset = self.next_rand() & (FULL_TURN - 1);
        self.start_angle = self.angle & (FULL_TURN - 1);
        self.angle = self.start_angle;
        self.spin_delta = turns * FULL_TURN + offset;
        self.spin_ms = MIN_SPIN_MS
            + (((self.spin_delta - 2 * FULL_TURN) as u64 * (MAX_SPIN_MS - MIN_SPIN_MS) as u64)
                / (2 * FULL_TURN) as u64) as u32;
        self.spin_start = now;
        self.spinning = true;
        true
    }

    /// Advances the spin animation using cubic ease-out deceleration.
    pub fn step(&mut self, now: u32) -> SpinTick {
        if !self.spinning {
            return SpinTick::default();
        }
        let elapsed = (now.wrapping_sub(self.spin_start) as i32).max(0) as u32;
        let finished = elapsed >= self.spin_ms;
        let moved = if finished {
            self.spin_delta
        } else {
            // Cubic ease-out: 1 - (1 - t)^3 using Q20 pure u64 integer math.
            const ONE: u64 = 1 << 20;
            let t_q = ((elapsed as u64 * ONE) / self.spin_ms as u64).min(ONE);
            let inv = ONE - t_q;
            let inv2 = (inv * inv) >> 20;
            let inv3 = (inv2 * inv) >> 20;
            let ease = ONE - inv3;
            ((self.spin_delta as u64 * ease) >> 20) as u32
        };
        let prev = self.angle;
        let next = self.start_angle + moved;
        let w = self.wedge_width();
        let entered_accent = (next + w) / FULL_TURN > (prev + w) / FULL_TURN;
        self.angle = next;

        if finished {
            self.angle &= FULL_TURN - 1;
            self.spinning = false;
        }
        SpinTick { entered_accent, finished }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_one_in_two() {
        let w = Wheel::new(42);
        assert_eq!(w.odds(), 2);
        assert!(!w.is_spinning());
        assert_eq!(w.display_angle(), 0);
        assert_eq!(w.wedge_width(), FULL_TURN / 2);
    }

    #[test]
    fn crown_debounce_and_clamp() {
        let mut w = Wheel::new(1);
        // Clamped at lower bound -> no change, no tick.
        assert!(!w.adjust_odds(-1, 100));
        assert_eq!(w.odds(), 2);

        // First step up works immediately.
        assert!(w.adjust_odds(1, 100));
        assert_eq!(w.odds(), 3);

        // Same direction inside debounce window is ignored.
        assert!(!w.adjust_odds(1, 150));
        assert_eq!(w.odds(), 3);

        // Opposite direction bypasses debounce.
        assert!(w.adjust_odds(-1, 160));
        assert_eq!(w.odds(), 2);

        // Walk up to MAX_ODDS with proper spacing.
        let mut t = 300;
        for expected in 3..=MAX_ODDS {
            assert!(w.adjust_odds(1, t));
            assert_eq!(w.odds(), expected);
            t += CROWN_STEP_MS;
        }
        // Clamped at upper bound -> no change, no tick.
        assert!(!w.adjust_odds(1, t + 1000));
        assert_eq!(w.odds(), MAX_ODDS);
    }

    #[test]
    fn locked_while_spinning() {
        let mut w = Wheel::new(7);
        assert!(w.start_spin(1000, 120, 200));
        assert!(w.is_spinning());
        assert!(!w.adjust_odds(1, 1200));
        assert!(!w.start_spin(1200, 120, 200));
        assert_eq!(w.odds(), 2);
    }

    #[test]
    fn cubic_deceleration_and_exact_accent_ticks() {
        let mut w = Wheel::new(12345);
        assert!(w.adjust_odds(1, 0)); // 3
        assert!(w.adjust_odds(1, 100)); // 4
        assert!(w.start_spin(200, 233, 240));
        assert!(w.spin_delta >= 2 * FULL_TURN && w.spin_delta < 4 * FULL_TURN);
        assert!((MIN_SPIN_MS..=MAX_SPIN_MS).contains(&w.spin_ms));
        assert!(w.spin_ms <= 5000);

        let expected_end = (w.start_angle + w.spin_delta) & (FULL_TURN - 1);
        let width = w.wedge_width();
        let expected_ticks =
            (w.start_angle + w.spin_delta + width) / FULL_TURN - (w.start_angle + width) / FULL_TURN;

        let mut prev_angle = w.angle;
        let mut prev_speed = u32::MAX;
        let mut ticks = 0u32;
        let mut now = 200u32;
        let mut done = false;
        while !done {
            now += FRAME_MS;
            let ev = w.step(now);
            if ev.entered_accent {
                ticks += 1;
            }
            if ev.finished {
                done = true;
            } else {
                let speed = w.angle - prev_angle;
                assert!(speed <= prev_speed.saturating_add(2), "must decelerate monotonically");
                prev_speed = speed;
                prev_angle = w.angle;
            }
        }
        assert!(!w.is_spinning());
        assert_eq!(w.display_angle(), expected_end);
        assert_eq!(ticks, expected_ticks);
        assert!((2..=5).contains(&ticks));
    }

    #[test]
    fn ticks_only_when_entering_accent_wedge() {
        let mut w = Wheel::new(99);
        // Set odds to 10 (wedge width = 6553).
        let mut t = 0u32;
        while w.odds() < 10 {
            assert!(w.adjust_odds(1, t));
            t += CROWN_STEP_MS;
        }
        w.angle = 0;
        w.start_angle = 0;
        w.spin_delta = FULL_TURN; // exactly one full rotation
        w.spin_ms = MIN_SPIN_MS;
        w.spin_start = 1000;
        w.spinning = true;

        let mut tick_angles = [0u32; 4];
        let mut count = 0usize;
        let mut now = 1000u32;
        for _ in 0..400 {
            now += 10;
            let ev = w.step(now);
            if ev.entered_accent {
                tick_angles[count] = w.display_angle();
                count += 1;
            }
            if ev.finished {
                break;
            }
        }
        assert_eq!(count, 1);
        // Must trigger right after crossing FULL_TURN - width (~58983).
        let entry = FULL_TURN - w.wedge_width();
        assert!(tick_angles[0] >= entry && tick_angles[0] < FULL_TURN);
    }

    #[test]
    fn start_inside_accent_does_not_double_tick() {
        let mut w = Wheel::new(55);
        // Start just inside accent wedge (angle = FULL_TURN - 200, width = 32768).
        w.angle = FULL_TURN - 200;
        w.start_angle = FULL_TURN - 200;
        w.spin_delta = 2 * FULL_TURN + 1000;
        w.spin_ms = MIN_SPIN_MS;
        w.spin_start = 0;
        w.spinning = true;

        let mut ticks = 0u32;
        let mut now = 0u32;
        loop {
            now += FRAME_MS;
            let ev = w.step(now);
            if ev.entered_accent {
                ticks += 1;
            }
            if ev.finished {
                break;
            }
        }
        assert_eq!(ticks, 2);
    }
}
