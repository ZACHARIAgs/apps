#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]

#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod ball;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::ball::{
        answer_line_y, tap_ok, tri_half_width, Rng, ShakeDetector, ANSWERS, CX, SCREEN, TRI_BOT,
        TRI_TOP, WIN_CY, WIN_R,
    };
    use cmf_wp2_app::{Api, BUTTON, MOTION, PAUSE, RESUME, TOUCH_DOWN, TOUCH_UP};
    use cmf_wp2_ui::haptic::{Motor, Pattern};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    const BLACK: u16 = 0x0000;
    const WHITE: u16 = 0xFFFF;
    const HINT_IDLE: u16 = 0x8410;
    const HINT_ANSWER: u16 = 0x4A69;
    const RIM_DARK: u16 = 0x18E3;
    const GLOSS: u16 = 0x3186;
    const WIN_BEVEL: u16 = 0x10C6;
    const WIN_DARK: u16 = 0x0024;
    const TRI_FILL: u16 = 0x1195;
    const TRI_EDGE: u16 = 0x3A9D;

    const SHAKE_BUZZ: Pattern = Pattern::new(&[(320, 25), (0, 65), (480, 35), (0, 0)]);
    const REVEAL_BUZZ: Pattern = Pattern::new(&[(350, 22), (0, 0)]);

    const ROLL_MS: u32 = 90;
    const ROLL_OFFSETS: [(i16, i16, u16); 5] = [
        (-10, 8, 0x08A9),
        (9, -6, 0x090C),
        (-6, -4, 0x0950),
        (4, 3, 0x1173),
        (0, 0, TRI_FILL),
    ];

    fn isqrt(n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        let mut x = n;
        let mut y = (x + 1) / 2;
        while y < x {
            x = y;
            y = (x + n / x) / 2;
        }
        x
    }

    fn fill_circle(api: &Api, cx: i16, cy: i16, r: i16, color: u16) {
        let r2 = r as i32 * r as i32;
        for dy in -r..=r {
            let y = cy + dy;
            if y < 0 || y >= SCREEN {
                continue;
            }
            let hw = isqrt(r2 - dy as i32 * dy as i32) as i16;
            let x0 = (cx - hw).max(0);
            let x1 = (cx + hw).min(SCREEN - 1);
            if x0 <= x1 {
                api.rect(x0, y, (x1 - x0 + 1) as u16, 1, color);
            }
        }
    }

    fn draw_ring(api: &Api, cx: i16, cy: i16, r_out: i16, r_in: i16, color: u16) {
        let ro2 = r_out as i32 * r_out as i32;
        let ri2 = r_in as i32 * r_in as i32;
        for dy in -r_out..=r_out {
            let y = cy + dy;
            if y < 0 || y >= SCREEN {
                continue;
            }
            let dy2 = dy as i32 * dy as i32;
            let hw_o = isqrt(ro2 - dy2) as i16;
            if dy2 >= ri2 {
                let x0 = (cx - hw_o).max(0);
                let x1 = (cx + hw_o).min(SCREEN - 1);
                if x0 <= x1 {
                    api.rect(x0, y, (x1 - x0 + 1) as u16, 1, color);
                }
            } else {
                let hw_i = isqrt(ri2 - dy2) as i16;
                let lx0 = (cx - hw_o).max(0);
                let lx1 = (cx - hw_i - 1).min(SCREEN - 1);
                if lx0 <= lx1 {
                    api.rect(lx0, y, (lx1 - lx0 + 1) as u16, 1, color);
                }
                let rx0 = (cx + hw_i + 1).max(0);
                let rx1 = (cx + hw_o).min(SCREEN - 1);
                if rx0 <= rx1 {
                    api.rect(rx0, y, (rx1 - rx0 + 1) as u16, 1, color);
                }
            }
        }
    }

    fn draw_gloss(api: &Api) {
        // Subtle billiard-ball specular highlight arc in the upper-left quadrant.
        let r_out = 216i32;
        let r_in = 204i32;
        for dy in -216i16..-90i16 {
            let y = CX + dy;
            let dy2 = dy as i32 * dy as i32;
            let hw_o = isqrt(r_out * r_out - dy2) as i16;
            let hw_i = if dy2 >= r_in * r_in { 0 } else { isqrt(r_in * r_in - dy2) as i16 };
            let x0 = (CX - hw_o).max(76);
            let x1 = (CX - hw_i).min(176);
            if x0 <= x1 {
                api.rect(x0, y, (x1 - x0 + 1) as u16, 1, GLOSS);
            }
        }
    }

    fn draw_triangle(api: &Api, ox: i16, oy: i16, fill: u16, edge: u16) {
        let top = TRI_TOP + oy;
        let bot = TRI_BOT + oy;
        for y in top..=bot {
            if y < 0 || y >= SCREEN {
                continue;
            }
            let Some(hw) = tri_half_width(y, oy) else { continue };
            let cx = CX + ox;
            let x0 = (cx - hw).max(0);
            let x1 = (cx + hw).min(SCREEN - 1);
            if x0 > x1 {
                continue;
            }
            let w = (x1 - x0 + 1) as u16;
            if y < top + 4 || w <= 10 {
                api.rect(x0, y, w, 1, edge);
            } else {
                api.rect(x0, y, 4, 1, edge);
                api.rect(x0 + 4, y, w - 8, 1, fill);
                api.rect(x1 - 3, y, 4, 1, edge);
            }
        }
    }

    fn draw_centered_text(api: &Api, y: i16, text: &str, color: u16) {
        let x = CX - (text.len() as i16) * 8;
        api.text(x, y, text, color);
    }

    fn draw_idle(api: &Api) {
        api.rect(0, 0, api.width, api.height, BLACK);
        draw_ring(api, CX, CX, 229, 224, RIM_DARK);
        draw_gloss(api);
        fill_circle(api, CX, 214, 100, WHITE);
        // Bold geometric "8" centered in the white billiard circle.
        draw_ring(api, CX, 185, 29, 14, BLACK);
        draw_ring(api, CX, 241, 35, 18, BLACK);
        draw_centered_text(api, 356, "TAP OR SHAKE", HINT_IDLE);
        api.show();
    }

    fn draw_window(api: &Api) {
        api.rect(0, 0, api.width, api.height, BLACK);
        draw_ring(api, CX, CX, 229, 224, RIM_DARK);
        fill_circle(api, CX, WIN_CY, WIN_R + 6, WIN_BEVEL);
        fill_circle(api, CX, WIN_CY, WIN_R, WIN_DARK);
    }

    fn draw_roll_frame(api: &Api, frame: usize) {
        let (ox, oy, fill) = ROLL_OFFSETS[frame];
        draw_window(api);
        draw_triangle(api, ox, oy, fill, TRI_EDGE);
        api.show();
    }

    fn draw_answer(api: &Api, index: usize) {
        draw_window(api);
        draw_triangle(api, 0, 0, TRI_FILL, TRI_EDGE);
        let lines = ANSWERS[index];
        for (i, &line) in lines.iter().enumerate() {
            draw_centered_text(api, answer_line_y(lines.len(), i), line, WHITE);
        }
        draw_centered_text(api, 408, "TAP OR SHAKE", HINT_ANSWER);
        api.show();
    }

    enum State {
        Idle,
        Rolling { frame: usize, next_ms: u32, answer: usize },
        Answer { index: usize },
    }

    fn redraw(api: &Api, state: &State) {
        match *state {
            State::Idle => draw_idle(api),
            State::Rolling { frame, .. } => draw_roll_frame(api, frame),
            State::Answer { index } => draw_answer(api, index),
        }
    }

    fn start_roll(
        api: &Api,
        motor: &mut Motor,
        rng: &mut Rng,
        last: &mut Option<usize>,
        state: &mut State,
    ) {
        rng.mix(api.now());
        let answer = rng.pick_answer(*last);
        *last = Some(answer);
        *state = State::Rolling {
            frame: 0,
            next_ms: api.now().wrapping_add(ROLL_MS),
            answer,
        };
        motor.play(SHAKE_BUZZ);
        draw_roll_frame(api, 0);
    }

    fn next_wait(api: &Api, motor: &Motor, state: &State) -> u32 {
        let anim = match *state {
            State::Rolling { next_ms, .. } => (next_ms.wrapping_sub(api.now()) as i32).max(0) as u32,
            _ => u32::MAX,
        };
        motor.wait().map_or(anim, |m| m.min(anim))
    }

    fn quit(api: &Api, motor: &mut Motor) -> i32 {
        motor.off();
        let _ = api.accelerometer(false);
        0
    }

    fn main(api: &'static Api) -> i32 {
        api.status_bar(false);
        let _ = api.accelerometer(true);

        let mut seed = api.now() ^ 0xA5A5_5A5A;
        if let Some(t) = api.time() {
            seed ^= (t.second as u32) << 24 ^ (t.minute as u32) << 16 ^ (t.millis as u32);
        }
        let mut rng = Rng::new(seed);
        let mut shake = ShakeDetector::new();
        let mut motor = Motor::new(api);
        let mut last_answer: Option<usize> = None;
        let mut touch_start: Option<(i16, i16)> = None;
        let mut state = State::Idle;

        draw_idle(api);

        loop {
            motor.update();
            let now = api.now();
            if let State::Rolling { frame, next_ms, answer } = state {
                if (now.wrapping_sub(next_ms) as i32) >= 0 {
                    if frame + 1 < ROLL_OFFSETS.len() {
                        state = State::Rolling {
                            frame: frame + 1,
                            next_ms: now.wrapping_add(ROLL_MS),
                            answer,
                        };
                        draw_roll_frame(api, frame + 1);
                    } else {
                        state = State::Answer { index: answer };
                        motor.play(REVEAL_BUZZ);
                        draw_answer(api, answer);
                    }
                }
            }

            let Some(ev) = api.event(next_wait(api, &motor, &state)) else {
                continue;
            };
            match ev.kind {
                BUTTON => return quit(api, &mut motor),
                PAUSE => {
                    touch_start = None;
                    shake.reset();
                    motor.off();
                    loop {
                        match api.event(u32::MAX).map(|e| e.kind) {
                            Some(RESUME) => break,
                            Some(BUTTON) => return quit(api, &mut motor),
                            _ => {}
                        }
                    }
                    redraw(api, &state);
                }
                RESUME => redraw(api, &state),
                TOUCH_DOWN => touch_start = Some((ev.x, ev.y)),
                TOUCH_UP => {
                    if let Some(down) = touch_start.take() {
                        if tap_ok(down, (ev.x, ev.y)) {
                            rng.mix((ev.x as u32) << 16 ^ ev.y as u32);
                            start_roll(api, &mut motor, &mut rng, &mut last_answer, &mut state);
                        }
                    }
                }
                MOTION => {
                    if let Some(batch) = api.motion() {
                        let t = api.now();
                        for s in batch.samples() {
                            rng.mix((s.accel[0] as u32) ^ ((s.accel[1] as u32) << 8) ^ ((s.accel[2] as u32) << 16));
                            if shake.feed(s.accel, t) {
                                start_roll(api, &mut motor, &mut rng, &mut last_answer, &mut state);
                                break;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
