// Pure no_std court geometry (-30 deg crown tilt), physics, CPU AI, and retro 3x5 digits.
// Shared by the device build and host unit tests (`cargo test -p pong`).

pub const SCREEN: i16 = 466;
pub const CX: i32 = 233;
pub const CY: i32 = 233;

// Exact -30 degree basis in Q10 fixed-point (SCALE = 1024):
// +U points toward the 2 o'clock crown (Player side).
// +V points perpendicular toward 5 o'clock (CW crown turn).
const SCALE: i32 = 1024;
const UX: i32 = 887;
const UY: i32 = -512;
const VX: i32 = 512;
const VY: i32 = 887;

// Court dimensions in rotated (u, v) pixels. All four corners (~222 px) fit inside the 233 px bezel.
pub const HALF_U: i32 = 174;
pub const HALF_V: i32 = 138;
pub const RAIL_THICK: i32 = 3;
pub const PADDLE_U: i32 = 156;
pub const PADDLE_HALF_W: i32 = 5;
pub const PADDLE_HALF_H: i32 = 32;
pub const PADDLE_LIMIT: i32 = HALF_V - RAIL_THICK - 1 - PADDLE_HALF_H;
pub const PADDLE_STEP: i32 = 14;
pub const BALL_HALF: i32 = 5;
pub const WIN_SCORE: u8 = 7;

// Sub-pixel shift (1 px = 16 units) for smooth ball trajectories without floats.
const Q: i32 = 16;
const BASE_VEL_U: i32 = 84; // ~5.25 px/tick (~158 px/s at 30 FPS)
const MAX_VEL_U: i32 = 152;
const MAX_VEL_V: i32 = 112;
const CPU_MAX_STEP: i32 = 4;
const SERVE_TICKS: u8 = 18;

pub const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111], // 0
    [0b010, 0b110, 0b010, 0b010, 0b111], // 1
    [0b111, 0b001, 0b111, 0b100, 0b111], // 2
    [0b111, 0b001, 0b111, 0b001, 0b111], // 3
    [0b101, 0b101, 0b111, 0b001, 0b001], // 4
    [0b111, 0b100, 0b111, 0b001, 0b111], // 5
    [0b111, 0b100, 0b111, 0b101, 0b111], // 6
    [0b111, 0b001, 0b001, 0b010, 0b010], // 7
    [0b111, 0b101, 0b111, 0b101, 0b111], // 8
    [0b111, 0b101, 0b111, 0b001, 0b111], // 9
];

pub const LETTER_W: [u8; 5] = [0b101, 0b101, 0b101, 0b111, 0b101];
pub const LETTER_I: [u8; 5] = [0b111, 0b010, 0b010, 0b010, 0b111];
pub const LETTER_N: [u8; 5] = [0b101, 0b111, 0b111, 0b111, 0b101];
pub const LETTER_C: [u8; 5] = [0b111, 0b100, 0b100, 0b100, 0b111];
pub const LETTER_P: [u8; 5] = [0b111, 0b101, 0b111, 0b100, 0b100];
pub const LETTER_U: [u8; 5] = [0b101, 0b101, 0b101, 0b101, 0b111];

pub fn to_screen(u: i32, v: i32) -> (i16, i16) {
    let x = CX + (u * UX + v * VX) / SCALE;
    let y = CY + (u * UY + v * VY) / SCALE;
    (x as i16, y as i16)
}

/// Emits one clipped horizontal span per scanline covering the rotated rectangle `[u0, u1] x [v0, v1]`.
/// Uses the exact inverse orthogonal transform so edges are crisp with zero gaps or overdraw.
pub fn fill_rotated_rect<F: FnMut(i16, i16, u16)>(u0: i32, u1: i32, v0: i32, v1: i32, emit: &mut F) {
    let corners = [
        to_screen(u0, v0),
        to_screen(u1, v0),
        to_screen(u0, v1),
        to_screen(u1, v1),
    ];
    let mut min_x = corners[0].0;
    let mut max_x = corners[0].0;
    let mut min_y = corners[0].1;
    let mut max_y = corners[0].1;
    for &(x, y) in &corners[1..] {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let min_x = (min_x - 1).max(0);
    let max_x = (max_x + 1).min(SCREEN - 1);
    let min_y = (min_y - 1).max(0);
    let max_y = (max_y + 1).min(SCREEN - 1);

    let su0 = u0 * SCALE;
    let su1 = u1 * SCALE;
    let sv0 = v0 * SCALE;
    let sv1 = v1 * SCALE;

    for y in min_y..=max_y {
        let dy = y as i32 - CY;
        let u_base = dy * UY;
        let v_base = dy * VY;
        let mut sx0: Option<i16> = None;
        let mut sx1: i16 = 0;
        for x in min_x..=max_x {
            let dx = x as i32 - CX;
            let u = dx * UX + u_base;
            let v = dx * VX + v_base;
            if u >= su0 && u <= su1 && v >= sv0 && v <= sv1 {
                if sx0.is_none() {
                    sx0 = Some(x);
                }
                sx1 = x;
            }
        }
        if let Some(x0) = sx0 {
            emit(x0, y, (sx1 - x0 + 1) as u16);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepEvent {
    None,
    WallHit,
    PaddleHit,
    Scored,
}

pub struct Game {
    pub player_v: i32,
    pub cpu_v: i32,
    ball_u_q: i32,
    ball_v_q: i32,
    vel_u: i32,
    vel_v: i32,
    pub player_score: u8,
    pub cpu_score: u8,
    pub serve_ticks: u8,
    pub over: bool,
    rng: u32,
}

impl Game {
    pub const fn new(seed: u32) -> Self {
        Game {
            player_v: 0,
            cpu_v: 0,
            ball_u_q: 0,
            ball_v_q: 0,
            vel_u: BASE_VEL_U,
            vel_v: 28,
            player_score: 0,
            cpu_score: 0,
            serve_ticks: SERVE_TICKS,
            over: false,
            rng: if seed == 0 { 0x5A3C_91E7 } else { seed },
        }
    }

    pub fn ball_u(&self) -> i32 {
        self.ball_u_q / Q
    }

    pub fn ball_v(&self) -> i32 {
        self.ball_v_q / Q
    }

    pub fn reset_match(&mut self, seed: u32) {
        self.rng ^= seed.wrapping_mul(0x9E37_79B9);
        if self.rng == 0 {
            self.rng = 0x5A3C_91E7;
        }
        self.player_v = 0;
        self.cpu_v = 0;
        self.player_score = 0;
        self.cpu_score = 0;
        self.over = false;
        self.reset_ball(true);
    }

    pub fn crown(&mut self, delta: i16) {
        self.player_v = (self.player_v - delta as i32 * PADDLE_STEP).clamp(-PADDLE_LIMIT, PADDLE_LIMIT);
    }

    fn next_rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn reset_ball(&mut self, toward_player: bool) {
        self.ball_u_q = 0;
        self.ball_v_q = 0;
        let dir_u = if toward_player { 1 } else { -1 };
        let r = self.next_rand();
        let dir_v = if r & 1 == 0 { 1 } else { -1 };
        let mag_v = 22 + ((r >> 1) % 34) as i32;
        self.vel_u = dir_u * BASE_VEL_U;
        self.vel_v = dir_v * mag_v;
        self.serve_ticks = SERVE_TICKS;
    }

    fn update_cpu(&mut self) {
        let target = if self.vel_u < 0 { self.ball_v() } else { 0 };
        let diff = target - self.cpu_v;
        let step = if diff.abs() <= 5 {
            0
        } else {
            diff.clamp(-CPU_MAX_STEP, CPU_MAX_STEP)
        };
        self.cpu_v = (self.cpu_v + step).clamp(-PADDLE_LIMIT, PADDLE_LIMIT);
    }

    pub fn step(&mut self) -> StepEvent {
        if self.over {
            return StepEvent::None;
        }
        self.update_cpu();
        if self.serve_ticks > 0 {
            self.serve_ticks -= 1;
            return StepEvent::None;
        }

        let prev_u = self.ball_u();
        self.ball_u_q += self.vel_u;
        self.ball_v_q += self.vel_v;
        let mut bu = self.ball_u();
        let mut bv = self.ball_v();
        let mut ev = StepEvent::None;

        // Top and bottom rail bounces.
        let wall_limit = HALF_V - RAIL_THICK - 1 - BALL_HALF;
        if bv < -wall_limit {
            bv = -wall_limit;
            self.ball_v_q = bv * Q;
            self.vel_v = self.vel_v.abs();
            ev = StepEvent::WallHit;
        } else if bv > wall_limit {
            bv = wall_limit;
            self.ball_v_q = bv * Q;
            self.vel_v = -self.vel_v.abs();
            ev = StepEvent::WallHit;
        }

        // Player paddle (crown side, +PADDLE_U).
        let p_face = PADDLE_U - PADDLE_HALF_W - BALL_HALF;
        if self.vel_u > 0 && prev_u <= p_face + 4 && bu >= p_face && bu <= PADDLE_U + PADDLE_HALF_W {
            if (bv - self.player_v).abs() <= PADDLE_HALF_H + BALL_HALF {
                bu = p_face;
                self.ball_u_q = bu * Q;
                let speed = (self.vel_u.abs() + 6).min(MAX_VEL_U);
                self.vel_u = -speed;
                let spin = (bv - self.player_v) * 3;
                self.vel_v = (self.vel_v + spin / 2).clamp(-MAX_VEL_V, MAX_VEL_V);
                return StepEvent::PaddleHit;
            }
        }

        // CPU paddle (opposite side, -PADDLE_U).
        let c_face = -(PADDLE_U - PADDLE_HALF_W - BALL_HALF);
        if self.vel_u < 0 && prev_u >= c_face - 4 && bu <= c_face && bu >= -(PADDLE_U + PADDLE_HALF_W) {
            if (bv - self.cpu_v).abs() <= PADDLE_HALF_H + BALL_HALF {
                bu = c_face;
                self.ball_u_q = bu * Q;
                let speed = (self.vel_u.abs() + 6).min(MAX_VEL_U);
                self.vel_u = speed;
                let spin = (bv - self.cpu_v) * 3;
                self.vel_v = (self.vel_v + spin / 2).clamp(-MAX_VEL_V, MAX_VEL_V);
                return StepEvent::PaddleHit;
            }
        }

        // Scoring.
        if bu > HALF_U + 6 {
            self.cpu_score = self.cpu_score.saturating_add(1);
            if self.cpu_score >= WIN_SCORE {
                self.over = true;
            } else {
                self.reset_ball(true);
            }
            return StepEvent::Scored;
        }
        if bu < -(HALF_U + 6) {
            self.player_score = self.player_score.saturating_add(1);
            if self.player_score >= WIN_SCORE {
                self.over = true;
            } else {
                self.reset_ball(false);
            }
            return StepEvent::Scored;
        }

        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn court_corners_fit_inside_round_bezel() {
        let max_r_sq = (233 - 10) * (233 - 10);
        for &(u, v) in &[(-HALF_U, -HALF_V), (HALF_U, -HALF_V), (-HALF_U, HALF_V), (HALF_U, HALF_V)] {
            let (x, y) = to_screen(u, v);
            let dx = x as i32 - CX;
            let dy = y as i32 - CY;
            assert!(dx * dx + dy * dy <= max_r_sq, "corner ({u}, {v}) -> ({x}, {y}) too close to edge");
        }
        // Score box corners above the top rail stay well inside the round bezel.
        for &(u, v) in &[(-46, -180), (46, -180)] {
            let (x, y) = to_screen(u, v);
            let dx = x as i32 - CX;
            let dy = y as i32 - CY;
            assert!(dx * dx + dy * dy < 200 * 200, "score ({u}, {v}) -> ({x}, {y}) outside margin");
        }
    }

    #[test]
    fn u_axis_points_toward_two_oclock_crown() {
        let (px, py) = to_screen(100, 0);
        assert!(px > CX as i16 && py < CY as i16);
        let (cx, cy) = to_screen(-100, 0);
        assert!(cx < CX as i16 && cy > CY as i16);
    }

    #[test]
    fn rotated_rect_emits_clipped_spans() {
        let mut count = 0usize;
        fill_rotated_rect(-BALL_HALF, BALL_HALF, -BALL_HALF, BALL_HALF, &mut |x, y, w| {
            assert!(x >= 0 && y >= 0 && x + w as i16 <= SCREEN && y < SCREEN && w > 0);
            count += 1;
        });
        assert!(count >= 9);
    }

    #[test]
    fn crown_clamps_player_paddle() {
        let mut g = Game::new(1);
        g.crown(-100);
        assert_eq!(g.player_v, PADDLE_LIMIT);
        g.crown(200);
        assert_eq!(g.player_v, -PADDLE_LIMIT);
    }

    #[test]
    fn ball_bounces_off_player_paddle_and_walls() {
        let mut g = Game::new(42);
        g.serve_ticks = 0;
        g.ball_u_q = (PADDLE_U - PADDLE_HALF_W - BALL_HALF - 2) * Q;
        g.ball_v_q = 10 * Q;
        g.player_v = 0;
        g.vel_u = BASE_VEL_U;
        g.vel_v = 0;
        assert_eq!(g.step(), StepEvent::PaddleHit);
        assert!(g.vel_u < 0);
        assert!(g.vel_v > 0);

        // Top rail bounce.
        g.ball_u_q = 0;
        g.ball_v_q = -(HALF_V - 10) * Q;
        g.vel_v = -80;
        assert_eq!(g.step(), StepEvent::WallHit);
        assert!(g.vel_v > 0);
    }

    #[test]
    fn missing_ball_scores_and_ends_match_at_win_score() {
        let mut g = Game::new(7);
        g.player_v = -PADDLE_LIMIT;
        for expected in 1..=WIN_SCORE {
            g.serve_ticks = 0;
            g.ball_u_q = (HALF_U + 4) * Q;
            g.ball_v_q = PADDLE_LIMIT * Q;
            g.vel_u = BASE_VEL_U;
            g.vel_v = 0;
            assert_eq!(g.step(), StepEvent::Scored);
            assert_eq!(g.cpu_score, expected);
        }
        assert!(g.over);
    }
}
