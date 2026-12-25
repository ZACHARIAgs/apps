#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]

#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod line;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod model;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod view;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

// the kit's button glyphs: the pill's check and X on grey
cmf_look::glyph_slots!(2);

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::model::{BLOB_MAX, Field, Model, Press};
    use crate::view::{BIG_PX, Pixels, SMALL_PX, Screen};
    use cmf_look::{self as look, Clock, Taps, dots};
    use cmf_wp2_app::lv::{Batch, Lv};
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME};
    use cmf_wp2_ui::haptic::{ALERT, Motor, TICK};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    /// Outside a rest the screen stays on this long after the last turn or tap; during a rest it stays on.
    const AWAKE_MS: u32 = 20_000;

    static mut BIG: dots::Pixels<BIG_PX> = dots::Pixels::new();
    static mut ABOVE: dots::Pixels<SMALL_PX> = dots::Pixels::new();
    static mut BELOW: dots::Pixels<SMALL_PX> = dots::Pixels::new();

    struct App {
        api: &'static Api,
        lv: Lv,
        b: Batch,
        s: Screen,
        clock: Clock,
        m: Model,
        motor: Motor,
        /// The picker is open on `m.field`.
        picking: bool,
        /// Since when the screen is kept on, outside a rest; `None` once it may go off.
        awake_from: Option<u32>,
    }

    impl App {
        fn draw(&mut self) {
            let now = self.api.now();
            // a refused batch leaves the screen as it was; the next change draws it again
            let shown = self.s.update(&mut self.b, &self.m, now, self.picking);
            if shown.and_then(|_| self.clock.tick(&mut self.b, self.api)).is_ok() {
                let _ = self.b.submit(&self.lv);
            }
            self.b.clear();
        }

        fn wake(&mut self) {
            self.api.keep_screen_on(true);
            self.awake_from = Some(self.api.now());
        }

        fn save(&self) {
            let mut blob = [0u8; BLOB_MAX];
            let n = self.m.save(&mut blob);
            self.api.save(&blob[..n]);
        }

        /// The rest ran out: buzz, show it, keep the screen on a while to see it.
        fn check_rest(&mut self) {
            if self.m.finished(self.api.now()) {
                self.motor.play(ALERT);
                self.wake();
                self.draw();
            }
        }

        fn wait(&self) -> u32 {
            let now = self.api.now();
            let awake = self.awake_from.map_or(u32::MAX, |from| AWAKE_MS.saturating_sub(now.wrapping_sub(from)));
            let clock = self.clock.wait(self.api).unwrap_or(u32::MAX);
            awake.min(self.m.wait(now).unwrap_or(u32::MAX)).min(self.motor.wait().unwrap_or(u32::MAX)).min(clock)
        }

        /// No event came: a second of the rest went by, the minute changed, or the screen may go off.
        fn idle(&mut self) {
            if self.m.resting() {
                self.draw();
            } else if self.clock.tick(&mut self.b, self.api).is_ok_and(|changed| changed) {
                let _ = self.b.submit(&self.lv);
            }
            self.b.clear();
            self.check_rest();
            if let Some(from) = self.awake_from {
                if !self.m.resting() && self.api.now().wrapping_sub(from) >= AWAKE_MS {
                    self.api.keep_screen_on(false);
                    self.awake_from = None;
                }
            }
        }

        fn open(&mut self, on: bool) {
            self.picking = on;
            let now = self.api.now();
            let r = if on { self.s.open(&mut self.b, &self.m, now) } else { self.s.close(&mut self.b) };
            if r.is_ok() {
                let _ = self.b.submit(&self.lv);
            }
            self.b.clear();
        }
    }

    fn main(api: &'static Api) -> i32 {
        let Some(lv) = api.lv() else { return -95 };
        let Some(mut b) = Batch::new() else { return -1 };
        if look::font(&mut b).and_then(|_| b.submit(&lv)).is_err() {
            return 1;
        }
        let mut m = Model::new();
        let mut blob = [0u8; BLOB_MAX];
        let n = api.load(&mut blob);
        if n > 0 {
            m.load(&blob[..n as usize], api.now());
        }
        // SAFETY: each buffer is handed out once, here, to the readout that draws into it
        let px = unsafe {
            Pixels {
                big: &mut (*core::ptr::addr_of_mut!(BIG)).0,
                above: &mut (*core::ptr::addr_of_mut!(ABOVE)).0,
                below: &mut (*core::ptr::addr_of_mut!(BELOW)).0,
            }
        };
        let mut clock = Clock::new(api);
        let Ok(s) = Screen::new(&mut b, &lv, &m, api.now(), look::accent(api), px, &mut clock) else { return 2 };
        b.clear();
        let mut app = App { api, lv, b, s, clock, m, motor: Motor::new(api), picking: false, awake_from: None };
        app.wake();
        app.draw();
        let mut paused = false;
        let mut taps = Taps::new();
        loop {
            app.motor.update();
            let wait = if paused { u32::MAX } else { app.wait() };
            let Some(e) = api.event(wait) else {
                if !paused {
                    app.idle();
                }
                continue;
            };
            match e.kind {
                BUTTON => {
                    taps.cancel();
                    app.motor.off();
                    api.keep_screen_on(false);
                    return 0;
                }
                PAUSE => {
                    taps.cancel();
                    app.motor.off();
                    paused = true;
                }
                RESUME => {
                    paused = false;
                    app.wake();
                    app.draw();
                    app.check_rest();
                }
                CROWN if !paused && (app.picking || app.m.resting()) => {
                    app.wake();
                    // during a rest the crown moves its end, 15 s a detent
                    if app.m.resting() {
                        app.m.pick(Field::Rest);
                    }
                    if app.m.turn(i32::from(e.delta), api.now()) {
                        app.save();
                    }
                    app.draw();
                }
                // the list scrolls by itself: the loader took the crown as the app opened, give it back
                CROWN if !paused => {
                    if app.b.knob(app.s.list).and_then(|_| app.b.submit(&app.lv)).is_err() {
                        app.b.clear();
                    }
                }
                _ if !paused => {
                    let Some(o) = taps.event(&e, api.now()) else { continue };
                    app.wake();
                    if o == app.s.action || (o == app.s.done.obj && app.m.resting()) {
                        if app.m.press(api.now()) == Press::SetDone {
                            app.motor.play(TICK);
                        }
                        app.save();
                        app.draw();
                    } else if o == app.s.done.obj {
                        app.open(false);
                        // a second tap on the check would open the row under it
                        taps.screen_changed(api.now());
                    } else if let Some(f) = app.s.row(o) {
                        app.m.pick(f);
                        app.open(true);
                        // a second tap on the row would land on the picker
                        taps.screen_changed(api.now());
                    }
                }
                _ => {}
            }
        }
    }
}
