#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]

mod draw;

#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

#[cfg(any(target_os = "none", wp2_sim))]
mod device {
    use crate::draw::{
        turn_color, Backing, Stroke, BLACK, COLORS, IND_H, IND_W, IND_X, IND_Y,
    };
    use cmf_wp2_app::{Api, BUTTON, CROWN, PAUSE, RESUME, TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP};

    cmf_wp2_app::entry!(main);
    cmf_wp2_app::app_icon!();

    const IND_MS: u32 = 1200;

    // Keep indicator buffers off the 8 KiB app stack.
    static mut BACKING: Backing = Backing::new();
    static mut OVERLAY: [u16; IND_W * IND_H] = [BLACK; IND_W * IND_H];

    fn hide_indicator(api: &Api, backing: &Backing, hide_at: &mut Option<u32>) {
        if hide_at.take().is_some() {
            api.pixels(&backing.px, IND_X, IND_Y, IND_W as u16, IND_H as u16);
            api.show();
        }
    }

    fn show_indicator(
        api: &Api,
        backing: &Backing,
        overlay: &mut [u16; IND_W * IND_H],
        color: u16,
        hide_at: &mut Option<u32>,
    ) {
        backing.render_indicator(color, overlay);
        api.pixels(overlay, IND_X, IND_Y, IND_W as u16, IND_H as u16);
        api.show();
        *hide_at = Some(api.now().wrapping_add(IND_MS));
    }

    fn main(api: &'static Api) -> i32 {
        api.status_bar(false);
        api.own_back(true);
        api.swipe_back(false);
        api.touch_moves(true);

        let backing = unsafe { &mut *core::ptr::addr_of_mut!(BACKING) };
        let overlay = unsafe { &mut *core::ptr::addr_of_mut!(OVERLAY) };
        *backing = Backing::new();

        api.rect(0, 0, api.width, api.height, BLACK);
        api.show();

        let mut stroke = Stroke::new();
        let mut color_idx: usize = 0; // white default
        let mut hide_at: Option<u32> = None;

        loop {
            let wait = hide_at.map_or(u32::MAX, |t| (t.wrapping_sub(api.now()) as i32).max(0) as u32);
            let Some(ev) = api.event(wait) else {
                hide_indicator(api, backing, &mut hide_at);
                continue;
            };
            let color = COLORS[color_idx];
            match ev.kind {
                BUTTON => return 0,
                PAUSE => {
                    stroke.cancel();
                    hide_indicator(api, backing, &mut hide_at);
                    loop {
                        match api.event(u32::MAX).map(|e| e.kind) {
                            Some(RESUME) => break,
                            Some(BUTTON) => return 0,
                            _ => {}
                        }
                    }
                }
                RESUME => {}
                CROWN if ev.delta != 0 => {
                    color_idx = turn_color(color_idx, ev.delta);
                    show_indicator(api, backing, overlay, COLORS[color_idx], &mut hide_at);
                }
                TOUCH_DOWN => {
                    hide_indicator(api, backing, &mut hide_at);
                    let mut emit = |x: i16, y: i16, w: u16| {
                        backing.record_span(x, y, w, color);
                        api.rect(x, y, w, 1, color);
                    };
                    stroke.down(ev.x, ev.y, &mut emit);
                    api.show();
                }
                TOUCH_MOVE => {
                    let mut emit = |x: i16, y: i16, w: u16| {
                        backing.record_span(x, y, w, color);
                        api.rect(x, y, w, 1, color);
                    };
                    if stroke.move_to(ev.x, ev.y, &mut emit) {
                        api.show();
                    }
                }
                TOUCH_UP => {
                    let mut emit = |x: i16, y: i16, w: u16| {
                        backing.record_span(x, y, w, color);
                        api.rect(x, y, w, 1, color);
                    };
                    if stroke.up(ev.x, ev.y, &mut emit) {
                        api.show();
                    }
                }
                _ => {}
            }
        }
    }
}
