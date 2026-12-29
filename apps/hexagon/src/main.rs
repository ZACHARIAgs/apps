#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]

#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod game;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod math;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod view;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::game::{decode_best, encode_best, Game, State, StepEvent, FRAME_MS, SCREEN};
    use crate::view::{render_strip, STRIP_H};
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME, TOUCH_DOWN, TOUCH_UP};
    use cmf_wp2_ui::haptic::{Motor, Pattern, TICK};
    use core::ptr::addr_of_mut;

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    const CATCH_UP: u32 = 2;
    const RETRY_MS: u32 = 450;

    const RANK_BUZZ: Pattern = Pattern::new(&[(380, 28), (0, 45), (480, 34), (0, 0)]);
    const CRASH_BUZZ: Pattern = Pattern::new(&[(600, 75), (0, 40), (350, 45), (0, 0)]);

    // Off the 8 KiB stack: 466 * 16 * 2 B = 14,912 B.
    static mut STRIP: [u16; SCREEN as usize * STRIP_H] = [0; SCREEN as usize * STRIP_H];

    fn due(now: u32, at: u32) -> bool {
        (now.wrapping_sub(at) as i32) >= 0
    }

    fn seed(api: &Api) -> u32 {
        let t = api.time().map_or(0, |t| (t.minute as u32 * 60 + t.second as u32) * 1000 + t.millis as u32);
        api.now().wrapping_mul(2_654_435_761) ^ t
    }

    fn render_frame(api: &Api, g: &Game) {
        let strip = unsafe { &mut *addr_of_mut!(STRIP) };
        let mut y0 = 0i32;
        while y0 < SCREEN {
            let h = (SCREEN - y0).min(STRIP_H as i32);
            render_strip(g, y0, h, strip);
            api.pixels(&strip[..(SCREEN * h) as usize], 0, y0 as i16, SCREEN as u16, h as u16);
            y0 += h;
        }
        api.show();
    }

    fn paused(api: &Api) -> bool {
        loop {
            match api.event(u32::MAX).map(|e| e.kind) {
                Some(RESUME) => return true,
                Some(BUTTON) => return false,
                _ => {}
            }
        }
    }

    fn main(api: &'static Api) -> i32 {
        let mut motor = Motor::new(api);
        let mut blob = [0u8; 16];
        let n = api.load(&mut blob);
        let best = if n > 0 { decode_best(&blob[..n as usize]) } else { 0 };
        let mut g = Game::new(seed(api), best);

        render_frame(api, &g);
        let mut next = api.now().wrapping_add(FRAME_MS);
        let mut over_at = 0u32;

        loop {
            motor.update();
            let now = api.now();
            let left = (next.wrapping_sub(now) as i32).max(0) as u32;
            let wait = motor.wait().map_or(left, |m| m.min(left));

            if let Some(e) = api.event(wait) {
                match e.kind {
                    BUTTON => {
                        api.keep_screen_on(false);
                        return 0;
                    }
                    PAUSE => {
                        motor.off();
                        api.keep_screen_on(false);
                        if !paused(api) {
                            return 0;
                        }
                        render_frame(api, &g);
                        next = api.now().wrapping_add(FRAME_MS);
                    }
                    CROWN => {
                        let now = api.now();
                        match g.state {
                            State::Title => {
                                g.start();
                                api.keep_screen_on(true);
                                motor.play(TICK);
                                next = now.wrapping_add(FRAME_MS);
                            }
                            State::Over if due(now, over_at.wrapping_add(RETRY_MS)) => {
                                g.start();
                                api.keep_screen_on(true);
                                motor.play(TICK);
                                next = now.wrapping_add(FRAME_MS);
                            }
                            State::Playing => {
                                g.crown(e.delta);
                            }
                            _ => {}
                        }
                    }
                    TOUCH_DOWN => {
                        let now = api.now();
                        match g.state {
                            State::Title => {
                                g.start();
                                api.keep_screen_on(true);
                                motor.play(TICK);
                                next = now.wrapping_add(FRAME_MS);
                            }
                            State::Over if due(now, over_at.wrapping_add(RETRY_MS)) => {
                                g.start();
                                api.keep_screen_on(true);
                                motor.play(TICK);
                                next = now.wrapping_add(FRAME_MS);
                            }
                            State::Playing => {
                                g.set_touch(if (e.x as i32) < SCREEN / 2 { -1 } else { 1 });
                            }
                            _ => {}
                        }
                    }
                    TOUCH_UP => {
                        g.set_touch(0);
                    }
                    _ => {}
                }
                continue;
            }

            let now = api.now();
            if !due(now, next) {
                continue;
            }
            let mut ran = 0;
            while due(now, next) && ran < CATCH_UP {
                match g.step() {
                    StepEvent::PassedWave => {
                        motor.play(TICK);
                    }
                    StepEvent::RankUp(_) => {
                        motor.play(RANK_BUZZ);
                    }
                    StepEvent::Crashed => {
                        motor.play(CRASH_BUZZ);
                        api.keep_screen_on(false);
                        over_at = now;
                        if g.new_best {
                            let enc = encode_best(g.best_cs);
                            let _ = api.save(&enc);
                        }
                        break;
                    }
                    StepEvent::None => {}
                }
                next = next.wrapping_add(FRAME_MS);
                ran += 1;
            }
            if due(now, next) {
                next = now.wrapping_add(FRAME_MS);
            }
            render_frame(api, &g);
        }
    }
}
