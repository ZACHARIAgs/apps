//! The start of a native app: a list with a title, a value, a switch, and a reset that asks first. Every part comes
//! from `cmf-look`; docs/components.md lists the rest.
#![cfg_attr(target_os = "none", no_main, no_std)]

#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod model;
#[cfg_attr(not(target_os = "none"), allow(dead_code))]
mod view;

#[cfg(not(target_os = "none"))]
fn main() {}

// one per different button glyph the app shows: the confirm's X and check
cmf_look::glyph_slots!(2);

#[cfg(target_os = "none")]
mod device {
    use crate::{model::Model, view::View};
    use cmf_look::{self as look, Batch, Confirm, Taps};
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    fn main(api: &'static Api) -> i32 {
        let Some(lv) = api.lv() else { return -95 };
        let Some(mut b) = Batch::new() else { return -1 };
        if look::font(&mut b).and_then(|_| b.submit(&lv)).is_err() {
            return 1;
        }
        let mut blob = [0u8; 8];
        let n = api.load(&mut blob).clamp(0, 8) as usize;
        let mut m = Model::load(&blob[..n]);
        let accent = look::accent(api);
        let Ok(view) = View::new(&mut b, &m, accent) else { return 2 };
        if b.submit(&lv).is_err() {
            return 3;
        }
        let mut taps = Taps::new();
        let mut asking: Option<Confirm> = None;
        loop {
            let Some(e) = api.event(u32::MAX) else { continue };
            if matches!(e.kind, BUTTON | PAUSE) {
                taps.cancel();
            }
            if e.kind == BUTTON {
                return 0;
            }
            if e.kind == CROWN {
                // a list scrolls by itself and sends none: the loader took the crown as the app opened, give it back
                if asking.is_none() && b.knob(view.list).and_then(|_| b.submit(&lv)).is_err() {
                    b.clear();
                }
                continue;
            }
            if e.kind != RESUME {
                let Some(o) = taps.event(&e, api.now()) else { continue };
                if let Some(c) = asking {
                    if o != c.yes.obj && o != c.no.obj {
                        continue;
                    }
                    if o == c.yes.obj {
                        m = Model::default();
                    }
                    let _ = view.close(&mut b, c);
                    asking = None;
                    taps.screen_changed(api.now());
                } else if o == view.reset {
                    asking = look::confirm(&mut b, "Reset the count?", accent).ok();
                    taps.screen_changed(api.now());
                } else if o == view.count {
                    m.add();
                } else if o == view.by_ten {
                    m.by_ten = !m.by_ten;
                }
                api.save(&m.save());
            }
            // a refused batch leaves the screen as it was; the next change draws it again
            if view.update(&mut b, &m).is_err() || b.submit(&lv).is_err() {
                b.clear();
            }
        }
    }
}
