//! Weight, reps, sets and the rest between sets. The crown turns the field picked last; "Set done" counts a set and
//! starts the rest countdown, which ends with a buzz.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Weight,
    Reps,
    Sets,
    Rest,
}

pub const WEIGHT_STEP: i32 = 5;
pub const WEIGHT_MAX: i32 = 995;
pub const REPS_MAX: i32 = 99;
pub const SETS_MAX: i32 = 99;
pub const REST_STEP: i32 = 15;
pub const REST_MIN: i32 = 15;
pub const REST_MAX: i32 = 600;

/// How long after the last set the app still counts it as the same workout: the set count and a running rest are
/// kept across leaving and coming back within this, and start over after it.
pub const WORKOUT_MS: u32 = 30 * 60 * 1000;

/// The saved blob: magic, weight (2 B), reps, rest in seconds (2 B), then the workout: sets, whether a rest runs, when
/// it ends (4 B) and when the workout last changed (4 B), both in `now` ms. "G1" blobs, without the workout, still load.
const MAGIC: &[u8; 2] = b"G2";
const OLD_MAGIC: &[u8; 2] = b"G1";
pub const BLOB_MAX: usize = 17;

/// What a tap on the button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// A set counted, the rest runs.
    SetDone,
    /// The rest stopped early.
    Skipped,
}

#[derive(Clone)]
pub struct Model {
    pub weight: u16,
    pub reps: u8,
    pub sets: u8,
    /// Seconds of rest after each set.
    pub rest: u16,
    pub field: Field,
    /// When the running rest ends, in `now` ms; `None` while not resting.
    ends: Option<u32>,
    /// When the set count or the rest last changed, in `now` ms.
    touched: u32,
}

impl Model {
    pub const fn new() -> Model {
        Model { weight: 45, reps: 10, sets: 0, rest: 90, field: Field::Weight, ends: None, touched: 0 }
    }

    pub fn resting(&self) -> bool {
        self.ends.is_some()
    }

    /// Whole seconds of rest left at `now`, rounded up; 0 when not resting.
    pub fn left(&self, now: u32) -> u32 {
        self.ends.map_or(0, |end| {
            let ms = end.wrapping_sub(now) as i32;
            if ms <= 0 { 0 } else { (ms as u32).div_ceil(1000) }
        })
    }

    /// Ms until the shown seconds change, for the event wait; `None` when not resting.
    pub fn wait(&self, now: u32) -> Option<u32> {
        let end = self.ends?;
        let ms = end.wrapping_sub(now) as i32;
        Some(if ms <= 0 { 0 } else { (ms as u32 - 1) % 1000 + 1 })
    }

    /// `true` once when the rest has run out at `now`: it stops, and the watch buzzes.
    pub fn finished(&mut self, now: u32) -> bool {
        if self.ends.is_some() && self.left(now) == 0 {
            self.ends = None;
            true
        } else {
            false
        }
    }

    pub fn press(&mut self, now: u32) -> Press {
        self.touched = now;
        if self.resting() {
            self.ends = None;
            Press::Skipped
        } else {
            self.sets = (i32::from(self.sets) + 1).min(SETS_MAX) as u8;
            self.ends = Some(now.wrapping_add(u32::from(self.rest) * 1000));
            Press::SetDone
        }
    }

    pub fn pick(&mut self, field: Field) {
        self.field = field;
    }

    /// The crown on the picked field at `now`; `true` if a saved value changed. While a rest runs, Rest moves this
    /// rest's end by 15 s a detent and leaves the rest length as it is; turned to zero, the rest ends without a buzz.
    pub fn turn(&mut self, steps: i32, now: u32) -> bool {
        match self.field {
            Field::Weight => {
                let w = (i32::from(self.weight) + steps * WEIGHT_STEP).clamp(0, WEIGHT_MAX) as u16;
                core::mem::replace(&mut self.weight, w) != w
            }
            Field::Reps => {
                let r = (i32::from(self.reps) + steps).clamp(1, REPS_MAX) as u8;
                core::mem::replace(&mut self.reps, r) != r
            }
            Field::Sets => {
                let n = (i32::from(self.sets) + steps).clamp(0, SETS_MAX) as u8;
                self.touched = now;
                core::mem::replace(&mut self.sets, n) != n
            }
            Field::Rest if !self.resting() => {
                let r = (i32::from(self.rest) + steps * REST_STEP).clamp(REST_MIN, REST_MAX) as u16;
                core::mem::replace(&mut self.rest, r) != r
            }
            Field::Rest => {
                let Some(end) = self.ends else { return false };
                let left = (end.wrapping_sub(now) as i32).max(0);
                let left = (left + steps * REST_STEP * 1000).clamp(0, REST_MAX * 1000);
                self.ends = (left > 0).then(|| now.wrapping_add(left as u32));
                self.touched = now;
                true
            }
        }
    }

    pub fn save(&self, out: &mut [u8; BLOB_MAX]) -> usize {
        out[..2].copy_from_slice(MAGIC);
        out[2..4].copy_from_slice(&self.weight.to_le_bytes());
        out[4] = self.reps;
        out[5..7].copy_from_slice(&self.rest.to_le_bytes());
        out[7] = self.sets;
        out[8] = u8::from(self.ends.is_some());
        out[9..13].copy_from_slice(&self.ends.unwrap_or(0).to_le_bytes());
        out[13..17].copy_from_slice(&self.touched.to_le_bytes());
        BLOB_MAX
    }

    /// A saved blob at `now`; out-of-range values are brought into range, anything else leaves the defaults. The set
    /// count comes back within `WORKOUT_MS` of its last change, and a rest only while it still runs: one that ran out
    /// while the app was closed is over, with no buzz.
    pub fn load(&mut self, blob: &[u8], now: u32) {
        let (settings, workout) = match (blob.strip_prefix(MAGIC.as_slice()), blob.strip_prefix(OLD_MAGIC.as_slice())) {
            (Some(b), _) if b.len() == BLOB_MAX - 2 => (&b[..5], Some(&b[5..])),
            (_, Some(b)) if b.len() == 5 => (b, None),
            _ => return,
        };
        let &[w0, w1, reps, r0, r1] = settings else { return };
        self.weight = (i32::from(u16::from_le_bytes([w0, w1])) / WEIGHT_STEP * WEIGHT_STEP).min(WEIGHT_MAX) as u16;
        self.reps = reps.clamp(1, REPS_MAX as u8);
        self.rest = u16::from_le_bytes([r0, r1]).clamp(REST_MIN as u16, REST_MAX as u16);
        let Some(&[sets, resting, e0, e1, e2, e3, t0, t1, t2, t3]) = workout else { return };
        let touched = u32::from_le_bytes([t0, t1, t2, t3]);
        let age = now.wrapping_sub(touched) as i32;
        // a restart of the watch starts its clock over, which shows as a negative or long age
        if !(0..WORKOUT_MS as i32).contains(&age) {
            return;
        }
        self.sets = sets.min(SETS_MAX as u8);
        self.touched = touched;
        let end = u32::from_le_bytes([e0, e1, e2, e3]);
        let left = end.wrapping_sub(now) as i32;
        if resting == 1 && (1..=REST_MAX * 1000).contains(&left) {
            self.ends = Some(end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_counts_and_the_rest_runs_down() {
        let mut m = Model::new();
        assert_eq!(m.press(1000), Press::SetDone);
        assert_eq!(m.sets, 1);
        assert_eq!(m.left(1000), 90);
        assert_eq!(m.left(1001), 90);
        assert_eq!(m.left(2000), 89);
        assert_eq!(m.wait(1001), Some(999));
        assert!(!m.finished(90_999));
        assert_eq!(m.left(90_999), 1);
        assert!(m.finished(91_000));
        assert!(!m.resting());
        assert!(!m.finished(91_001), "the buzz comes once");
        assert_eq!(m.wait(91_001), None);
    }

    #[test]
    fn the_button_skips_a_running_rest() {
        let mut m = Model::new();
        m.press(0);
        assert_eq!(m.press(5000), Press::Skipped);
        assert!(!m.resting());
        assert_eq!(m.sets, 1);
        assert_eq!(m.left(6000), 0);
    }

    #[test]
    fn the_rest_runs_across_the_clock_wrapping() {
        let mut m = Model::new();
        m.press(u32::MAX - 500);
        assert_eq!(m.left(u32::MAX), 90);
        assert_eq!(m.left(89_000), 1);
        assert!(m.finished(89_500));
    }

    #[test]
    fn the_crown_turns_the_picked_field_within_its_range() {
        let mut m = Model::new();
        assert!(m.turn(2, 0));
        assert_eq!(m.weight, 55);
        assert!(m.turn(-20, 0));
        assert_eq!(m.weight, 0);
        assert!(!m.turn(-1, 0));
        m.pick(Field::Reps);
        m.turn(200, 0);
        assert_eq!(m.reps, REPS_MAX as u8);
        m.turn(-200, 0);
        assert_eq!(m.reps, 1);
        m.pick(Field::Sets);
        assert!(m.turn(3, 0), "sets are saved for the workout");
        assert_eq!(m.sets, 3);
        m.turn(-9, 0);
        assert_eq!(m.sets, 0);
        m.pick(Field::Rest);
        assert!(m.turn(2, 0));
        assert_eq!(m.rest, 120);
        m.turn(-100, 0);
        assert_eq!(m.rest, REST_MIN as u16);
        m.turn(100, 0);
        assert_eq!(m.rest, REST_MAX as u16);
    }

    #[test]
    fn the_crown_moves_a_running_rest_and_keeps_the_length() {
        let mut m = Model::new();
        m.pick(Field::Rest);
        m.press(0);
        assert!(m.turn(4, 10_000), "four detents: a minute more");
        assert_eq!(m.rest, 90, "the rest length for the next set holds");
        assert_eq!(m.left(10_000), 140);
        assert!(m.turn(-2, 10_000));
        assert_eq!(m.left(10_000), 110);
        m.turn(100, 10_000);
        assert_eq!(m.left(10_000), REST_MAX as u32);
        // turned to zero, the rest ends with no buzz to come
        m.turn(-100, 20_000);
        assert!(!m.resting());
        assert!(!m.finished(20_000));
        assert_eq!(m.rest, 90);
    }

    #[test]
    fn the_sets_and_a_running_rest_come_back_within_the_workout() {
        let mut m = Model::new();
        m.press(1_000);
        m.press(2_000);
        m.press(3_000);
        assert_eq!(m.sets, 2);
        let mut out = [0u8; BLOB_MAX];
        let n = m.save(&mut out);
        // back 20 s later: two sets, the rest still running
        let mut back = Model::new();
        back.load(&out[..n], 23_000);
        assert_eq!(back.sets, 2);
        assert!(back.resting());
        assert_eq!(back.left(23_000), 70);
        // back after the rest ran out: two sets, no rest and no late buzz
        let mut back = Model::new();
        back.load(&out[..n], 200_000);
        assert_eq!(back.sets, 2);
        assert!(!back.resting());
        assert!(!back.finished(200_000));
        // back after the workout: a new one
        let mut back = Model::new();
        back.load(&out[..n], 3_000 + WORKOUT_MS);
        assert_eq!((back.sets, back.resting()), (0, false));
        // the watch restarted, its clock starts over
        let mut back = Model::new();
        back.load(&out[..n], 500);
        assert_eq!((back.sets, back.resting()), (0, false));
        assert_eq!(back.rest, 90, "the settings come back all the same");
    }

    #[test]
    fn a_rest_across_the_clock_wrapping_comes_back() {
        let mut m = Model::new();
        m.press(u32::MAX - 500);
        let mut out = [0u8; BLOB_MAX];
        let n = m.save(&mut out);
        let mut back = Model::new();
        back.load(&out[..n], 9_500);
        assert_eq!((back.sets, back.left(9_500)), (1, 80));
    }

    #[test]
    fn saves_and_loads_the_settings() {
        let mut m = Model::new();
        m.turn(31, 0);
        m.pick(Field::Reps);
        m.turn(-2, 0);
        m.pick(Field::Rest);
        m.turn(3, 0);
        m.press(0);
        let mut out = [0u8; BLOB_MAX];
        let n = m.save(&mut out);
        let mut back = Model::new();
        back.load(&out[..n], 0);
        assert_eq!((back.weight, back.reps, back.rest, back.sets), (200, 8, 135, 1));
        let mut bad = Model::new();
        bad.load(b"G1\x01", 0);
        bad.load(b"XX\x01\x00\x05\x5a\x00", 0);
        assert_eq!((bad.weight, bad.reps, bad.rest), (45, 10, 90));
        bad.load(b"G1\xff\xff\x00\xff\xff", 0);
        assert_eq!((bad.weight, bad.reps, bad.rest), (WEIGHT_MAX as u16, 1, REST_MAX as u16));
    }
}
