//! Core Super Hexagon simulation engine — pure no_std fixed-point logic.

use crate::math::{sector_ang, sector_of, ANG_FULL, ANG_MASK};

pub const SCREEN: i32 = 466;
pub const CX: i32 = SCREEN / 2;
pub const CY: i32 = SCREEN / 2;

pub const R_CORE: i32 = 46;
pub const R_PLAYER: i32 = 64;
pub const R_SPAWN: i32 = 268;
pub const WALL_THICK: i32 = 22;

pub const MAX_WALLS: usize = 48;
pub const FRAME_MS: u32 = 33;
pub const CACHE_MAGIC: [u8; 4] = *b"HX01";

/// Sub-pixel scale for wall radius (Q4: 16 units per pixel).
pub const FP: i32 = 16;

/// Rank milestones in centiseconds (10s, 20s, 30s, 45s, 60s).
pub const RANK_CS: [u32; 5] = [1000, 2000, 3000, 4500, 6000];
pub const RANK_NAMES: [&str; 6] = ["START", "POINT", "LINE", "TRIANGLE", "SQUARE", "HEXAGON"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Title,
    Playing,
    Dying(u8),
    Over,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepEvent {
    None,
    PassedWave,
    RankUp(u8),
    Crashed,
}

#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub sector: u8,
    /// Radius in Q4 sub-pixels (r * 16).
    pub r_fp: i32,
    pub thick: i32,
    pub wave_id: u16,
}

impl Wall {
    pub const EMPTY: Self = Self { sector: 0, r_fp: 0, thick: 0, wave_id: 0 };

    #[inline]
    pub fn r_px(self) -> i32 {
        self.r_fp >> 4
    }
}

pub struct Game {
    pub state: State,
    pub frame: u32,
    pub elapsed_ms: u32,
    pub best_cs: u32,
    pub new_best: bool,

    pub world_ang: i32,
    pub world_vel: i32,
    pub player_ang: i32,
    pub player_vel: i32,
    pub touch_dir: i8,

    pub walls: [Wall; MAX_WALLS],
    pub wall_count: usize,

    pub rng: u32,
    pub spawn_cd: i32,
    pub pattern_left: u8,
    pub pattern_kind: u8,
    pub pattern_sector: u8,
    pub pattern_dir: i8,
    pub wave_seq: u16,
    pub last_passed_wave: u16,

    pub rank: u8,
    pub rank_flash: u8,
    pub beat_phase: u8,
    pub flip_cd: i32,
    pub speed_dir: i8,
}

impl Game {
    pub fn new(seed: u32, best_cs: u32) -> Self {
        let mut g = Self {
            state: State::Title,
            frame: 0,
            elapsed_ms: 0,
            best_cs,
            new_best: false,
            world_ang: 0,
            world_vel: 18,
            player_ang: sector_ang(4) + (ANG_FULL / 12), // top-center facing up
            player_vel: 0,
            touch_dir: 0,
            walls: [Wall::EMPTY; MAX_WALLS],
            wall_count: 0,
            rng: seed.max(0x9E37_79B9),
            spawn_cd: 0,
            pattern_left: 0,
            pattern_kind: 0,
            pattern_sector: 0,
            pattern_dir: 1,
            wave_seq: 1,
            last_passed_wave: 0,
            rank: 0,
            rank_flash: 0,
            beat_phase: 0,
            flip_cd: 210,
            speed_dir: 1,
        };
        // Seed a couple decorative rings on the title screen.
        g.push_wave_mask(0b011111, R_SPAWN - 55, WALL_THICK);
        g.push_wave_mask(0b111011, R_SPAWN - 140, WALL_THICK);
        g
    }

    pub fn start(&mut self) {
        self.state = State::Playing;
        self.elapsed_ms = 0;
        self.new_best = false;
        self.wall_count = 0;
        self.player_vel = 0;
        self.touch_dir = 0;
        self.world_vel = 11;
        self.speed_dir = 1;
        self.rank = 0;
        self.rank_flash = 0;
        self.flip_cd = 240;
        self.pattern_left = 0;
        self.spawn_cd = 36;
        self.wave_seq = 1;
        self.last_passed_wave = 0;
        // Put the player cleanly at the top center relative to world.
        self.player_ang = (sector_ang(4) + ANG_FULL / 12 - self.world_ang) & ANG_MASK;
        self.spawn_next_wave();
    }

    #[inline]
    pub fn elapsed_cs(&self) -> u32 {
        self.elapsed_ms / 10
    }

    #[inline]
    pub fn beat_pulse(&self) -> i32 {
        // Sharp punch on beat 0..3 tapering back down over 13 frames (~140 BPM).
        match self.beat_phase {
            0 => 5,
            1 => 4,
            2 => 2,
            3 => 1,
            _ => 0,
        }
    }

    pub fn crown(&mut self, delta: i16) {
        if delta == 0 {
            return;
        }
        // ~105 units per detent (~9.2 degrees, ~6.5 ticks per sector) for crisp control.
        let step = i32::from(delta.clamp(-4, 4)) * 105;
        self.move_player(step);
    }

    pub fn set_touch(&mut self, dir: i8) {
        self.touch_dir = dir.clamp(-1, 1);
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    fn current_speed_fp(&self) -> i32 {
        // Escalates smoothly from 2.5 px/frame at 0s up to 5.75 px/frame at 60s+.
        let secs = (self.elapsed_ms / 1000).min(60) as i32;
        40 + (secs * 52) / 60
    }

    fn current_world_speed(&self) -> i32 {
        let secs = (self.elapsed_ms / 1000).min(60) as i32;
        11 + (secs * 23) / 60
    }

    fn wall_blocks_player_radius(w: Wall) -> bool {
        let r = w.r_px();
        r < R_PLAYER - 3 && r + w.thick > R_PLAYER - 10
    }

    fn move_player(&mut self, delta_ang: i32) {
        if delta_ang == 0 {
            return;
        }
        if self.state != State::Playing {
            self.player_ang = (self.player_ang + delta_ang) & ANG_MASK;
            return;
        }
        // Step across at most half a sector per sub-step so fast crown flicks cannot tunnel
        // through a wall currently straddling the player's orbit.
        let step_sign = if delta_ang > 0 { 1 } else { -1 };
        let mut rem = delta_ang.abs();
        let max_sub = 300;
        let margin = 12;
        while rem > 0 {
            let chunk = rem.min(max_sub);
            let old_sec = sector_of(self.player_ang);
            let candidate = (self.player_ang + step_sign * chunk) & ANG_MASK;
            let new_sec = sector_of(candidate);
            if new_sec != old_sec {
                let blocked = self.walls[..self.wall_count]
                    .iter()
                    .any(|&w| w.sector == new_sec && Self::wall_blocks_player_radius(w));
                if blocked {
                    self.player_ang = if step_sign > 0 {
                        (sector_ang(i32::from(old_sec) + 1) - margin) & ANG_MASK
                    } else {
                        (sector_ang(i32::from(old_sec)) + margin) & ANG_MASK
                    };
                    return;
                }
            }
            self.player_ang = candidate;
            rem -= chunk;
        }
    }

    fn push_wall(&mut self, sector: u8, r_px: i32, thick: i32, wave_id: u16) {
        if self.wall_count >= MAX_WALLS {
            return;
        }
        self.walls[self.wall_count] = Wall {
            sector: sector % 6,
            r_fp: r_px * FP,
            thick,
            wave_id,
        };
        self.wall_count += 1;
    }

    fn push_wave_mask(&mut self, mask: u8, r_px: i32, thick: i32) {
        let wid = self.wave_seq;
        self.wave_seq = self.wave_seq.wrapping_add(1).max(1);
        for s in 0..6u8 {
            if (mask >> s) & 1 != 0 {
                self.push_wall(s, r_px, thick, wid);
            }
        }
    }

    fn spawn_next_wave(&mut self) {
        if self.pattern_left == 0 {
            let r = self.next_u32();
            self.pattern_kind = (r % 6) as u8;
            self.pattern_sector = ((r >> 4) % 6) as u8;
            self.pattern_dir = if (r >> 8) & 1 == 0 { 1 } else { -1 };
            self.pattern_left = match self.pattern_kind {
                1 => 4 + ((r >> 12) % 2) as u8, // spiral
                2 => 3 + ((r >> 12) % 2) as u8, // alternating flip
                3 => 3,                          // tri-gate
                _ => 2 + ((r >> 12) % 2) as u8, // C-wall / double / wide sweep
            };
        }

        let gap = self.pattern_sector % 6;
        let (mask, gap_frames) = match self.pattern_kind {
            // 0: Single-gap C-wall
            0 => {
                self.pattern_sector = (gap + 1 + (self.next_u32() % 4) as u8) % 6;
                (0x3Fu8 & !(1 << gap), 52)
            }
            // 1: Spiral staircase (dreamy with the crown!)
            1 => {
                self.pattern_sector = (gap + (6 + self.pattern_dir) as u8) % 6;
                (0x3Fu8 & !(1 << gap), 34)
            }
            // 2: Alternating opposite flip
            2 => {
                self.pattern_sector = (gap + 3) % 6;
                (0x3Fu8 & !(1 << gap), 50)
            }
            // 3: Tri-gate (0,2,4 <-> 1,3,5)
            3 => {
                let m = if self.pattern_left % 2 == 0 { 0b010101 } else { 0b101010 };
                (m, 46)
            }
            // 4: Double opposite gaps
            4 => {
                let opp = (gap + 3) % 6;
                self.pattern_sector = (gap + 2) % 6;
                (0x3Fu8 & !((1 << gap) | (1 << opp)), 44)
            }
            // 5: Double-wide open sweep
            _ => {
                let g2 = (gap + 1) % 6;
                self.pattern_sector = (gap + (6 + self.pattern_dir) as u8) % 6;
                (0x3Fu8 & !((1 << gap) | (1 << g2)), 38)
            }
        };
        self.pattern_left = self.pattern_left.saturating_sub(1);
        self.push_wave_mask(mask, R_SPAWN, WALL_THICK);
        // Scale spacing smoothly with time so early runs have generous breathing room.
        let secs = (self.elapsed_ms / 1000).min(60) as i32;
        let min_gap = 20.max(gap_frames - (secs * 18) / 60);
        self.spawn_cd = min_gap;
    }

    pub fn step(&mut self) -> StepEvent {
        self.frame = self.frame.wrapping_add(1);
        self.beat_phase = (self.beat_phase + 1) % 13;

        match self.state {
            State::Title => {
                self.world_ang = (self.world_ang + 18) & ANG_MASK;
                for i in 0..self.wall_count {
                    self.walls[i].r_fp -= 28;
                    if self.walls[i].r_fp < (R_CORE - 8) * FP {
                        self.walls[i].r_fp = R_SPAWN * FP;
                    }
                }
                StepEvent::None
            }
            State::Over => {
                self.world_ang = (self.world_ang + 10) & ANG_MASK;
                StepEvent::None
            }
            State::Dying(left) => {
                if left <= 1 {
                    self.state = State::Over;
                    StepEvent::None
                } else {
                    self.state = State::Dying(left - 1);
                    StepEvent::None
                }
            }
            State::Playing => {
                self.elapsed_ms = self.elapsed_ms.saturating_add(FRAME_MS);
                if self.rank_flash > 0 {
                    self.rank_flash -= 1;
                }

                // Periodically reverse world rotation after 10 seconds.
                if self.elapsed_ms >= 10_000 {
                    self.flip_cd -= 1;
                    if self.flip_cd <= 0 {
                        self.speed_dir = -self.speed_dir;
                        self.flip_cd = 150 + (self.next_u32() % 140) as i32;
                    }
                }
                let target_wvel = self.current_world_speed() * i32::from(self.speed_dir);
                self.world_vel += (target_wvel - self.world_vel).clamp(-4, 4);
                self.world_ang = (self.world_ang + self.world_vel) & ANG_MASK;

                // Continuous touch steering (smooth hold left/right).
                if self.touch_dir != 0 {
                    self.move_player(i32::from(self.touch_dir) * 125);
                }

                // Advance walls inward.
                let spd = self.current_speed_fp();
                let p_sec = sector_of(self.player_ang);
                let mut event = StepEvent::None;
                let mut i = 0;
                while i < self.wall_count {
                    let w = &mut self.walls[i];
                    w.r_fp -= spd;
                    let r = w.r_px();
                    // Check front collision on player hitbox.
                    if w.sector == p_sec && r <= R_PLAYER + 4 && r + w.thick >= R_PLAYER - 4 {
                        let cs = self.elapsed_cs();
                        if cs > self.best_cs {
                            self.best_cs = cs;
                            self.new_best = true;
                        }
                        self.state = State::Dying(5);
                        return StepEvent::Crashed;
                    }
                    // Notify when a wave passes inside the player's orbit.
                    if w.wave_id != self.last_passed_wave && r + w.thick < R_PLAYER - 6 {
                        self.last_passed_wave = w.wave_id;
                        event = StepEvent::PassedWave;
                    }
                    if r + w.thick < R_CORE - 4 {
                        self.wall_count -= 1;
                        self.walls[i] = self.walls[self.wall_count];
                    } else {
                        i += 1;
                    }
                }

                // Rank milestone checks.
                let cs = self.elapsed_cs();
                let new_rank = RANK_CS.iter().filter(|&&t| cs >= t).count() as u8;
                if new_rank > self.rank {
                    self.rank = new_rank;
                    self.rank_flash = 45;
                    event = StepEvent::RankUp(new_rank);
                }

                self.spawn_cd -= 1;
                if self.spawn_cd <= 0 {
                    self.spawn_next_wave();
                }

                event
            }
        }
    }
}

pub fn encode_best(best_cs: u32) -> [u8; 8] {
    let mut out = [0u8; 8];
    out[..4].copy_from_slice(&CACHE_MAGIC);
    out[4..8].copy_from_slice(&best_cs.to_le_bytes());
    out
}

pub fn decode_best(blob: &[u8]) -> u32 {
    if blob.len() < 8 || blob[..4] != CACHE_MAGIC {
        return 0;
    }
    u32::from_le_bytes([blob[4], blob[5], blob[6], blob[7]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_time_cache_round_trips() {
        let enc = encode_best(4567);
        assert_eq!(decode_best(&enc), 4567);
        assert_eq!(decode_best(b"NOPE1234"), 0);
    }

    #[test]
    fn waves_always_leave_an_open_gap() {
        let mut g = Game::new(12345, 0);
        g.start();
        for _ in 0..40 {
            g.wall_count = 0;
            g.spawn_next_wave();
            let mut mask = 0u8;
            for w in &g.walls[..g.wall_count] {
                mask |= 1 << w.sector;
            }
            assert_ne!(mask, 0x3F, "wave blocked all 6 sectors!");
        }
    }

    #[test]
    fn front_collision_crashes_and_side_slide_forgives() {
        let mut g = Game::new(42, 0);
        g.start();
        g.wall_count = 0;
        let p_sec = sector_of(g.player_ang);
        let neighbor = (p_sec + 1) % 6;
        // Wall straddling R_PLAYER in neighbor sector: turning toward it clamps safely.
        g.push_wall(neighbor, R_PLAYER - 6, WALL_THICK, 9);
        g.move_player(900);
        assert_eq!(sector_of(g.player_ang), p_sec);
        assert_eq!(g.state, State::Playing);

        // Wall directly in front crashes on next step.
        g.wall_count = 0;
        g.push_wall(p_sec, R_PLAYER + 2, WALL_THICK, 10);
        g.spawn_cd = 999;
        assert_eq!(g.step(), StepEvent::Crashed);
        assert_eq!(g.state, State::Dying(5));
    }

    #[test]
    fn ranks_advance_at_milestones() {
        let mut g = Game::new(7, 0);
        g.start();
        g.wall_count = 0;
        g.spawn_cd = 9999;
        g.elapsed_ms = 9990;
        assert_eq!(g.step(), StepEvent::RankUp(1));
        assert_eq!(g.rank, 1);
    }
}
