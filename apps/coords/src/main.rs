#![cfg_attr(target_os = "none", no_main, no_std)]

#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod bitmaps_gen {
    include!("bitmaps.gen.rs");
}
#[cfg_attr(not(target_os = "none"), allow(dead_code))]
use bitmaps_gen::bitmaps;
#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod format;
#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod view;

#[cfg(not(target_os = "none"))]
fn main() {}

cmf_look::glyph_slots!(0);

#[cfg(target_os = "none")]
mod device {
    use crate::format::{GpsState, ANIM_FRAME_MS};
    use crate::view::{View, RO_PIXELS};
    use cmf_look::{self as look, dots, Batch};
    use cmf_wp2_app::{Api, BUTTON, GPS, PAUSE, RESUME};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    const TICK_MS: u32 = 1000;

    static mut LAT_PX: dots::Pixels<RO_PIXELS> = dots::Pixels::new();
    static mut LON_PX: dots::Pixels<RO_PIXELS> = dots::Pixels::new();

    fn refresh_fix(api: &Api, state: &mut GpsState) {
        if !state.gps_ok {
            return;
        }
        if let Some(f) = api.gps_fix() {
            state.sats = f.sats;
            state.fix = f.fix;
            if f.fix > 0 {
                state.lat_e7 = f.lat_e7;
                state.lon_e7 = f.lon_e7;
            }
        }
    }

    fn quit(api: &Api) -> i32 {
        let _ = api.gps(false);
        api.keep_screen_on(false);
        0
    }

    fn main(api: &'static Api) -> i32 {
        let Some(lv) = api.lv() else { return -95 };
        let Some(mut b) = Batch::new() else { return -1 };
        let _ = api.status_bar(false);
        api.keep_screen_on(true);

        if look::font(&mut b).and_then(|_| b.submit(&lv)).is_err() {
            return quit(api);
        }

        let mut state = GpsState { gps_ok: api.gps(true) == 0, ..GpsState::default() };
        let lat_px = unsafe { &mut (*core::ptr::addr_of_mut!(LAT_PX)).0 };
        let lon_px = unsafe { &mut (*core::ptr::addr_of_mut!(LON_PX)).0 };

        let Ok(mut view) = View::new(&mut b, &state, lat_px, lon_px) else {
            return quit(api);
        };
        if b.submit(&lv).is_err() {
            return quit(api);
        }

        let mut anim_start = api.now();
        let mut next_gps = api.now().wrapping_add(TICK_MS);
        loop {
            let now = api.now();
            let animating = state.gps_ok && state.fix == 0;
            let step_ms = if animating { ANIM_FRAME_MS } else { TICK_MS };
            let wait = if animating {
                ANIM_FRAME_MS
            } else {
                (next_gps.wrapping_sub(now) as i32).clamp(0, step_ms as i32) as u32
            };
            match api.event(wait) {
                Some(ev) if ev.kind == BUTTON => return quit(api),
                Some(ev) if ev.kind == PAUSE => {
                    api.keep_screen_on(false);
                    loop {
                        match api.event(u32::MAX).map(|e| e.kind) {
                            Some(RESUME) => break,
                            Some(BUTTON) => return quit(api),
                            _ => {}
                        }
                    }
                    api.keep_screen_on(true);
                    let resume_now = api.now();
                    anim_start = resume_now;
                    state.anim_ms = 0;
                    view.invalidate();
                    refresh_fix(api, &mut state);
                    if view.update(&mut b, &state).is_err() || b.submit(&lv).is_err() {
                        b.clear();
                    }
                    next_gps = resume_now.wrapping_add(TICK_MS);
                }
                Some(ev) if ev.kind == RESUME => {
                    let resume_now = api.now();
                    anim_start = resume_now;
                    state.anim_ms = 0;
                    view.invalidate();
                    refresh_fix(api, &mut state);
                    if view.update(&mut b, &state).is_err() || b.submit(&lv).is_err() {
                        b.clear();
                    }
                    next_gps = resume_now.wrapping_add(TICK_MS);
                }
                Some(ev) if ev.kind == GPS => {
                    let ev_now = api.now();
                    state.sats = ev.y.max(0) as u8;
                    state.fix = ev.x.max(0) as u8;
                    state.anim_ms = ev_now.wrapping_sub(anim_start);
                    refresh_fix(api, &mut state);
                    if view.update(&mut b, &state).is_err() || b.submit(&lv).is_err() {
                        b.clear();
                    }
                    next_gps = ev_now.wrapping_add(TICK_MS);
                }
                Some(_) => {}
                None => {
                    let tick_now = api.now();
                    if (tick_now.wrapping_sub(next_gps) as i32) >= 0 {
                        refresh_fix(api, &mut state);
                        next_gps = tick_now.wrapping_add(TICK_MS);
                    }
                    if state.gps_ok && state.fix == 0 {
                        state.anim_ms = tick_now.wrapping_sub(anim_start);
                    }
                    let _ = view.update(&mut b, &state);
                    if !b.bytes().is_empty() && b.submit(&lv).is_err() {
                        b.clear();
                    }
                }
            }
        }
    }
}
