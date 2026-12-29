// Native cmf-look screen: satellite count at the top, 3-dot equilateral-triangle
// ease-in-out spinner while connecting, and live 5-decimal-place lat/lon dot-matrix readout.

use crate::bitmaps;
use crate::format::{format_coord, format_sats, spinner_positions, GpsState};
use cmf_look::{self as look, dots, Align, Batch, LvError, Obj, Readout};
use cmf_wp2_app::lv::Flag;

// 5x7 round dot-matrix digits (pitch 6 -> 42 px tall, "-180.00000" is 354 px wide).
pub const RO_PITCH: i32 = 6;
pub const RO_W: i32 = 360;
pub const RO_H: i32 = dots::height(RO_PITCH);
pub const RO_PIXELS: usize = dots::room((RO_W * RO_H) as usize);

const SATS_Y: i16 = 56;
const LAT_LBL_Y: i16 = 124;
const LAT_Y: i16 = 168;
const LON_LBL_Y: i16 = 244;
const LON_Y: i16 = 288;

pub struct View {
    sats: Obj,
    dots: [Obj; 3],
    err_lbl: Obj,
    lat_lbl: Obj,
    lat_ro: Readout,
    lon_lbl: Obj,
    lon_ro: Readout,
    shown_sats: Option<u8>,
    shown_mode: Option<u8>, // 0 = connecting spinner, 1 = gps error, 2 = locked fix
    shown_dots: Option<[(i16, i16); 3]>,
    shown_lat: Option<i32>,
    shown_lon: Option<i32>,
}

impl View {
    pub fn new(
        b: &mut Batch,
        state: &GpsState,
        lat_px: &'static mut [u16],
        lon_px: &'static mut [u16],
    ) -> Result<View, LvError> {
        look::theme(b)?;
        let root = look::layer(b)?;
        let sats = look::caption(b, root, "0 satellites")?;
        b.align(sats, Align::TopMid, 0, SATS_Y)?;

        let init_pos = spinner_positions(state.anim_ms);
        let d0 = b.image(root)?;
        b.set_image(d0, bitmaps::DOT.px, bitmaps::DOT.w, bitmaps::DOT.h)?;
        b.align(d0, Align::Center, init_pos[0].0, init_pos[0].1)?;
        let d1 = b.image(root)?;
        b.set_image(d1, bitmaps::DOT.px, bitmaps::DOT.w, bitmaps::DOT.h)?;
        b.align(d1, Align::Center, init_pos[1].0, init_pos[1].1)?;
        let d2 = b.image(root)?;
        b.set_image(d2, bitmaps::DOT.px, bitmaps::DOT.w, bitmaps::DOT.h)?;
        b.align(d2, Align::Center, init_pos[2].0, init_pos[2].1)?;

        let err_lbl = look::big_text(b, root, "GPS unavailable", 380)?;
        b.align(err_lbl, Align::Center, 0, 12)?;
        b.flags(err_lbl, &[Flag::Hidden], &[])?;

        let lat_lbl = look::caption(b, root, "LAT")?;
        b.align(lat_lbl, Align::TopMid, 0, LAT_LBL_Y)?;
        b.flags(lat_lbl, &[Flag::Hidden], &[])?;

        let lat_ro = Readout::new(b, root, lat_px, RO_W)?;
        b.flags(lat_ro.img, &[Flag::Hidden], &[])?;

        let lon_lbl = look::caption(b, root, "LON")?;
        b.align(lon_lbl, Align::TopMid, 0, LON_LBL_Y)?;
        b.flags(lon_lbl, &[Flag::Hidden], &[])?;

        let lon_ro = Readout::new(b, root, lon_px, RO_W)?;
        b.flags(lon_ro.img, &[Flag::Hidden], &[])?;

        let mut v = View {
            sats,
            dots: [d0, d1, d2],
            err_lbl,
            lat_lbl,
            lat_ro,
            lon_lbl,
            lon_ro,
            shown_sats: None,
            shown_mode: None,
            shown_dots: Some(init_pos),
            shown_lat: None,
            shown_lon: None,
        };
        v.update(b, state)?;
        Ok(v)
    }

    pub fn invalidate(&mut self) {
        self.shown_sats = None;
        self.shown_mode = None;
        self.shown_dots = None;
        self.shown_lat = None;
        self.shown_lon = None;
    }

    pub fn update(&mut self, b: &mut Batch, state: &GpsState) -> Result<(), LvError> {
        if self.shown_sats != Some(state.sats) {
            let mut buf = [0u8; 20];
            b.text(self.sats, format_sats(state.sats, &mut buf))?;
            self.shown_sats = Some(state.sats);
        }

        let mode = if !state.gps_ok {
            1
        } else if state.fix == 0 {
            0
        } else {
            2
        };

        if mode == 0 {
            if self.shown_mode != Some(0) {
                b.flags(self.lat_lbl, &[Flag::Hidden], &[])?;
                b.flags(self.lat_ro.img, &[Flag::Hidden], &[])?;
                b.flags(self.lon_lbl, &[Flag::Hidden], &[])?;
                b.flags(self.lon_ro.img, &[Flag::Hidden], &[])?;
                b.flags(self.err_lbl, &[Flag::Hidden], &[])?;
                for &d in &self.dots {
                    b.flags(d, &[], &[Flag::Hidden])?;
                }
                self.shown_mode = Some(0);
                self.shown_lat = None;
                self.shown_lon = None;
            }
            let pos = spinner_positions(state.anim_ms);
            if self.shown_dots != Some(pos) {
                let prev = self.shown_dots;
                for i in 0..3 {
                    if prev.map_or(true, |p| p[i] != pos[i]) {
                        b.align(self.dots[i], Align::Center, pos[i].0, pos[i].1)?;
                    }
                }
                self.shown_dots = Some(pos);
            }
            return Ok(());
        }

        if mode == 1 {
            if self.shown_mode != Some(1) {
                b.flags(self.lat_lbl, &[Flag::Hidden], &[])?;
                b.flags(self.lat_ro.img, &[Flag::Hidden], &[])?;
                b.flags(self.lon_lbl, &[Flag::Hidden], &[])?;
                b.flags(self.lon_ro.img, &[Flag::Hidden], &[])?;
                for &d in &self.dots {
                    b.flags(d, &[Flag::Hidden], &[])?;
                }
                b.flags(self.err_lbl, &[], &[Flag::Hidden])?;
                self.shown_mode = Some(1);
                self.shown_lat = None;
                self.shown_lon = None;
            }
            return Ok(());
        }

        if self.shown_mode != Some(2) {
            for &d in &self.dots {
                b.flags(d, &[Flag::Hidden], &[])?;
            }
            b.flags(self.err_lbl, &[Flag::Hidden], &[])?;
            b.flags(self.lat_lbl, &[], &[Flag::Hidden])?;
            b.flags(self.lon_lbl, &[], &[Flag::Hidden])?;
            self.shown_mode = Some(2);
        }

        let mut buf = [0u8; 16];
        if self.shown_lat != Some(state.lat_e7) {
            let text = format_coord(state.lat_e7, &mut buf);
            self.lat_ro.show(b, text, RO_PITCH, look::WHITE, None)?;
            b.align(self.lat_ro.img, Align::TopMid, 0, LAT_Y)?;
            self.shown_lat = Some(state.lat_e7);
        }
        if self.shown_lon != Some(state.lon_e7) {
            let text = format_coord(state.lon_e7, &mut buf);
            self.lon_ro.show(b, text, RO_PITCH, look::WHITE, None)?;
            b.align(self.lon_ro.img, Align::TopMid, 0, LON_Y)?;
            self.shown_lon = Some(state.lon_e7);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::boxed::Box;
    use std::vec;
    use wp2_core::lvcmd::{self, Table};

    #[test]
    fn widest_coord_fits_inside_readout_and_circle() {
        assert!(dots::width("-180.00000", RO_PITCH) <= RO_W);
        // Check bottom corner of longitude readout stays inside the 233 px bezel.
        let dx = RO_W / 2;
        let dy = (LON_Y as i32 + RO_H) - 233;
        assert!(dx * dx + dy * dy < 233 * 233);
    }

    #[test]
    fn every_batch_passes_the_loaders_checker() {
        let mut b = Batch::with_buf(Box::leak(Box::new([0; 2048])));
        let mut t = Table::new();
        let mut submit = |b: &mut Batch| {
            assert_eq!(lvcmd::validate(b.bytes(), &t, 0b1111), Ok(()));
            for r in lvcmd::records(b.bytes()) {
                lvcmd::apply(&mut t, &r.unwrap());
            }
            b.clear();
        };

        let lat_px = Box::leak(vec![0u16; RO_PIXELS].into_boxed_slice());
        let lon_px = Box::leak(vec![0u16; RO_PIXELS].into_boxed_slice());

        let mut st = GpsState::default();
        let mut v = View::new(&mut b, &st, lat_px, lon_px).unwrap();
        submit(&mut b);

        // Connecting animation ticks mid-slide with satellite count climbing.
        st.sats = 3;
        st.anim_ms = 400;
        v.update(&mut b, &st).unwrap();
        submit(&mut b);

        // Lock acquired: switch to live 5-decimal dot-matrix coordinates.
        st.sats = 9;
        st.fix = 1;
        st.lat_e7 = 377_749_299;
        st.lon_e7 = -1_224_194_155;
        v.update(&mut b, &st).unwrap();
        submit(&mut b);

        // 1 Hz update with slightly moved coordinates.
        st.lat_e7 = 377_749_412;
        st.lon_e7 = -1_224_194_010;
        v.update(&mut b, &st).unwrap();
        submit(&mut b);

        // Loss of fix returns to spinner screen.
        st.fix = 0;
        st.sats = 1;
        st.anim_ms = 200;
        v.update(&mut b, &st).unwrap();
        submit(&mut b);

        // GPS unavailable error state.
        st.gps_ok = false;
        v.update(&mut b, &st).unwrap();
        submit(&mut b);
    }
}
