//! Watch Replies X for the CMF Watch Pro 2: shows the phone's notifications with the watch's own stock components
//! (`cmf-look`) and sends quick replies back. The phone app chooses the language and the six quick replies; the
//! watch shows text in the letters its stock font has (Latin and Cyrillic).

#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]

#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod model;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod proto;
#[cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code))]
mod view;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

// the confirm screen's X and check
cmf_look::glyph_slots!(2);

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::model::{Change, Model, Screen, QUICK_N};
    use crate::proto;
    use crate::view::{self, Hit, View};
    use cmf_look::{self as look, Batch, Confirm, Lv, Taps, ROOT};
    use cmf_wp2_app::{Api, Event, BUTTON, CROWN, LV, MSG_MAX, PAUSE, RESUME};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    /// Stock vibration motor PWM frequency.
    const HZ: u16 = 31;
    /// No frame from the phone for this long: the link is shown as offline.
    const CONN_MS: u32 = 7_000;
    const PING_MS: u32 = 2_500;
    const PING_OFF_MS: u32 = 1_200;

    static mut MODEL: Model = Model::new();

    fn due(now: u32, at: u32) -> bool {
        now.wrapping_sub(at) < 0x8000_0000
    }

    struct App {
        api: &'static Api,
        lv: Lv,
        b: Batch,
        m: &'static mut Model,
        view: Option<View>,
        confirm: Option<Confirm>,
        taps: Taps,
        accent: i32,
        paused: bool,
        rx_seen: bool,
        last_rx: u32,
        ping_at: u32,
        buzz_until: Option<u32>,
        dirty: bool,
    }

    impl App {
        fn save(&self) {
            let _ = self.api.save(&self.m.save());
        }

        /// Rebuilds the current screen from the model: the old page goes, the new one comes in batches.
        fn redraw(&mut self) {
            if let Some(c) = self.confirm.take() {
                if self.b.del(c.root).is_err() {
                    self.b.clear();
                    return;
                }
            }
            if let Some(v) = self.view.take() {
                if self.b.del(v.root).is_err() {
                    self.b.clear();
                    return;
                }
            }
            let lv = self.lv;
            let mut flush = |b: &mut Batch| b.submit(&lv);
            let r = view::build(&mut self.b, &mut flush, &*self.m, self.accent);
            self.dirty = false;
            match r {
                Ok(v) => self.view = Some(v),
                Err(_) => {
                    self.b.clear();
                    self.view = None;
                }
            }
        }

        /// Opens the confirm sheet over the Settings list.
        fn open_confirm(&mut self) {
            let lv = self.lv;
            let r = look::confirm(&mut self.b, "Clear history?", self.accent).and_then(|c| {
                self.b.submit(&lv)?;
                Ok(c)
            });
            match r {
                Ok(c) => self.confirm = Some(c),
                Err(_) => self.b.clear(),
            }
        }

        /// Takes the confirm sheet away and gives the crown back to the list.
        fn close_confirm(&mut self) {
            let Some(c) = self.confirm.take() else { return };
            let lv = self.lv;
            let list = self.view.as_ref().map_or(ROOT, |v| v.list);
            if self.b.del(c.root).and_then(|_| self.b.knob(list)).and_then(|_| self.b.submit(&lv)).is_err() {
                self.b.clear();
            }
        }

        /// Sends quick reply `i` for the current message.
        fn reply(&mut self, i: usize) {
            if !self.m.has_msg || i >= QUICK_N {
                return;
            }
            let mut tb = [0u8; 48];
            let text = self.m.quick_text(i);
            let n = text.len().min(44);
            tb[..n].copy_from_slice(&text.as_bytes()[..n]);
            let text = core::str::from_utf8(&tb[..n]).unwrap_or("");
            if text.is_empty() {
                return;
            }
            let id = self.m.cur.id;
            let ok = proto::for_each_reply_frame(text, id, |f| self.api.send(f) >= 0);
            self.m.last_reply = if ok { 3 } else { 2 };
            self.dirty = true;
        }

        fn tap(&mut self, e: &Event, now: u32) {
            let Some(o) = self.taps.event(e, now) else { return };
            if let Some(c) = self.confirm {
                if o == c.yes.obj {
                    self.m.clear_history();
                    self.close_confirm();
                    self.taps.screen_changed(now);
                    self.dirty = true;
                } else if o == c.no.obj {
                    self.close_confirm();
                    self.taps.screen_changed(now);
                }
                return;
            }
            let Some(h) = self.view.as_ref().and_then(|v| v.hit(o)) else { return };
            match h {
                Hit::Quick(i) => self.reply(i),
                Hit::Latest => {
                    self.m.screen = Screen::Message;
                    self.dirty = true;
                }
                Hit::History => {
                    self.m.screen = Screen::History;
                    self.dirty = true;
                }
                Hit::Settings => {
                    self.m.screen = Screen::Settings;
                    self.dirty = true;
                }
                Hit::Back => {
                    self.m.screen = Screen::Home;
                    self.dirty = true;
                }
                Hit::Hist(back) => {
                    if self.m.open_hist(back) {
                        self.dirty = true;
                    }
                }
                Hit::Vibrate => {
                    self.m.vib = !self.m.vib;
                    self.save();
                    self.dirty = true;
                }
                Hit::Clear => {
                    self.open_confirm();
                    self.taps.screen_changed(now);
                }
            }
        }

        fn frame(&mut self, ch: Change, now: u32) {
            match ch {
                Change::NewMessage(fresh) => {
                    if self.m.vib {
                        self.api.vibrate(520, HZ);
                        self.buzz_until = Some(now.wrapping_add(70));
                    }
                    // a new message on the main screen opens it, as an alert
                    if fresh && self.m.screen == Screen::Home {
                        self.m.screen = Screen::Message;
                    }
                    self.dirty = true;
                }
                Change::Quick => self.dirty = true,
                Change::Vib => {
                    if !self.m.vib {
                        self.api.vibrate(0, HZ);
                        self.buzz_until = None;
                    }
                    self.save();
                    self.dirty = true;
                }
                Change::Sent(_) => self.dirty = true,
                Change::None => {}
            }
        }

        /// Milliseconds until the next timer (PING, the link going offline, the end of a buzz).
        fn wait(&self, now: u32) -> u32 {
            let mut w = 1000u32;
            let ping = self.ping_at.wrapping_sub(now) as i32;
            w = w.min(if ping > 0 { ping as u32 } else { 1 });
            if self.rx_seen {
                let conn = self.last_rx.wrapping_add(CONN_MS).wrapping_sub(now) as i32;
                w = w.min(if conn > 0 { conn as u32 } else { 1 });
            }
            if let Some(t) = self.buzz_until {
                let d = t.wrapping_sub(now) as i32;
                w = w.min(if d > 0 { d as u32 } else { 1 });
            }
            w.max(1)
        }
    }

    fn main(api: &'static Api) -> i32 {
        let Some(lv) = api.lv() else { return -95 };
        let Some(mut b) = Batch::new() else { return -1 };
        if look::font(&mut b).and_then(|_| b.submit(&lv)).is_err() {
            return 1;
        }
        // SAFETY: the app has one thread and this is the only reference to MODEL.
        let m = unsafe { &mut *core::ptr::addr_of_mut!(MODEL) };
        let mut blob = [0u8; 8];
        let n = api.load(&mut blob).clamp(0, 8) as usize;
        m.load(&blob[..n]);
        let now = api.now();
        let mut app = App {
            api,
            lv,
            b,
            m,
            view: None,
            confirm: None,
            taps: Taps::new(),
            accent: look::accent(api),
            paused: false,
            rx_seen: false,
            last_rx: 0,
            ping_at: now,
            buzz_until: None,
            dirty: true,
        };
        let _ = app.api.send(b"CMD:SYNC");
        loop {
            let now = app.api.now();
            if let Some(t) = app.buzz_until {
                if due(now, t) {
                    app.api.vibrate(0, HZ);
                    app.buzz_until = None;
                }
            }
            let connected = app.rx_seen && !due(now, app.last_rx.wrapping_add(CONN_MS));
            if connected != app.m.connected {
                app.m.connected = connected;
                app.dirty = true;
            }
            if !app.paused && due(now, app.ping_at) {
                let r = app.api.send(b"PING");
                if r == -107 && app.rx_seen {
                    app.rx_seen = false;
                }
                app.ping_at = now.wrapping_add(if app.rx_seen { PING_MS } else { PING_OFF_MS });
            }
            if app.dirty && !app.paused {
                app.redraw();
            }
            let wait = if app.paused { u32::MAX } else { app.wait(now) };
            if let Some(e) = app.api.event(wait) {
                let t = app.api.now();
                match e.kind {
                    BUTTON => {
                        app.taps.cancel();
                        return 0;
                    }
                    PAUSE => {
                        app.taps.cancel();
                        app.paused = true;
                        app.api.vibrate(0, HZ);
                        app.buzz_until = None;
                    }
                    RESUME => {
                        app.paused = false;
                        app.rx_seen = false;
                        app.last_rx = 0;
                        app.ping_at = t;
                        let _ = app.api.send(b"CMD:SYNC");
                        app.dirty = true;
                    }
                    CROWN if !app.paused => {
                        // the list scrolls by itself: the loader took the crown as the app opened, give it back
                        if app.confirm.is_none() {
                            if let Some(list) = app.view.as_ref().map(|v| v.list) {
                                if app.b.knob(list).and_then(|_| app.b.submit(&app.lv)).is_err() {
                                    app.b.clear();
                                }
                            }
                        }
                    }
                    LV if !app.paused => app.tap(&e, t),
                    _ => {}
                }
            }
            if !app.paused {
                let mut buf = [0u8; MSG_MAX];
                while let Some(msg) = app.api.recv(&mut buf) {
                    let now = app.api.now();
                    app.rx_seen = true;
                    app.last_rx = now;
                    let ch = app.m.on_frame(msg);
                    app.frame(ch, now);
                }
            }
        }
    }
}
