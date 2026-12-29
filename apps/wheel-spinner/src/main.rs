#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]

#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod math;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod view;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod wheel;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::view::{render_strip, POINTER_TOP_H, POINTER_Y, STRIP_H, WHEEL_H, WHEEL_W, WHEEL_X, WHEEL_Y};
    use crate::wheel::{Wheel, FRAME_MS, SCREEN};
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME, TOUCH_DOWN, TOUCH_UP};
    use cmf_wp2_ui::haptic::{Motor, TICK};
    use core::ptr::addr_of_mut;

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    const TAP_SLOP: i32 = 30;

    // Off the 8 KiB stack: 402 * 32 * 2 B = 25,728 B.
    static mut STRIP: [u16; WHEEL_W as usize * STRIP_H] = [0; WHEEL_W as usize * STRIP_H];

    fn due(now: u32, at: u32) -> bool {
        (now.wrapping_sub(at) as i32) >= 0
    }

    fn seed(api: &Api) -> u32 {
        let t = api
            .time()
            .map_or(0, |t| (t.minute as u32 * 60 + t.second as u32) * 1000 + t.millis as u32);
        api.now().wrapping_mul(2_654_435_761) ^ t
    }

    fn render_wheel(api: &Api, wheel: &Wheel, accent: u16) {
        let strip = unsafe { &mut *addr_of_mut!(STRIP) };
        let odds = wheel.odds();
        let angle = wheel.display_angle();
        let mut y0 = WHEEL_Y;
        while y0 < WHEEL_Y + WHEEL_H {
            let h = (WHEEL_Y + WHEEL_H - y0).min(STRIP_H as i32);
            render_strip(odds, angle, accent, WHEEL_X, WHEEL_W, y0, h, strip);
            api.pixels(&strip[..(WHEEL_W * h) as usize], WHEEL_X as i16, y0 as i16, WHEEL_W as u16, h as u16);
            y0 += h;
        }
        api.show();
    }

    fn render_full(api: &Api, wheel: &Wheel, accent: u16) {
        api.rect(0, 0, SCREEN as u16, SCREEN as u16, 0);
        let strip = unsafe { &mut *addr_of_mut!(STRIP) };
        render_strip(
            wheel.odds(),
            wheel.display_angle(),
            accent,
            WHEEL_X,
            WHEEL_W,
            POINTER_Y,
            POINTER_TOP_H,
            strip,
        );
        api.pixels(
            &strip[..(WHEEL_W * POINTER_TOP_H) as usize],
            WHEEL_X as i16,
            POINTER_Y as i16,
            WHEEL_W as u16,
            POINTER_TOP_H as u16,
        );
        render_wheel(api, wheel, accent);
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
        let mut accent = cmf_look::accent(api) as u16;
        let mut wheel = Wheel::new(seed(api));
        let mut down_pos: Option<(i32, i32)> = None;

        render_full(api, &wheel, accent);
        let mut next = api.now();

        loop {
            motor.update();
            let now = api.now();
            let wait = if wheel.is_spinning() {
                let left = (next.wrapping_sub(now) as i32).max(0) as u32;
                motor.wait().map_or(left, |m| m.min(left))
            } else {
                motor.wait().unwrap_or(u32::MAX)
            };

            if let Some(e) = api.event(wait) {
                match e.kind {
                    BUTTON => {
                        api.keep_screen_on(false);
                        return 0;
                    }
                    PAUSE => {
                        motor.off();
                        api.keep_screen_on(false);
                        down_pos = None;
                        if !paused(api) {
                            return 0;
                        }
                        accent = cmf_look::accent(api) as u16;
                        render_full(api, &wheel, accent);
                        if wheel.is_spinning() {
                            next = api.now().wrapping_add(FRAME_MS);
                        }
                    }
                    CROWN => {
                        let now = api.now();
                        if wheel.adjust_odds(e.delta.into(), now) {
                            motor.play(TICK);
                            render_wheel(api, &wheel, accent);
                        }
                    }
                    TOUCH_DOWN => {
                        down_pos = Some((e.x as i32, e.y as i32));
                    }
                    TOUCH_UP => {
                        if let Some((dx, dy)) = down_pos.take() {
                            let tx = e.x as i32;
                            let ty = e.y as i32;
                            if (tx - dx).abs() < TAP_SLOP && (ty - dy).abs() < TAP_SLOP {
                                let now = api.now();
                                if wheel.start_spin(now, tx, ty) {
                                    api.keep_screen_on(true);
                                    next = now.wrapping_add(FRAME_MS);
                                }
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }

            if !wheel.is_spinning() {
                continue;
            }
            let now = api.now();
            if !due(now, next) {
                continue;
            }
            let tick = wheel.step(now);
            if tick.entered_accent {
                motor.play(TICK);
            }
            render_wheel(api, &wheel, accent);
            if tick.finished {
                api.keep_screen_on(false);
            } else {
                next = now.wrapping_add(FRAME_MS);
            }
        }
    }
}
