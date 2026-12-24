//! The stock look (`cmf-look`): a list with the main action on top and a card per value, as the stock Settings
//! list; a tap on a value opens it in a picker the crown turns, as the stock alarm's, with the values a step above
//! and below it fading out and a check to go back. A rest shows its countdown on the same screen, as the stock timer
//! shows one: big dot digits, and an X on the pill that skips it.

use crate::line::Line;
use crate::model::{Field, Model};
use cmf_look::{self as look, Button, Clock, Fill, Glyph, PICK_ABOVE_Y, PICK_BELOW_Y, PICK_Y, Readout, dots};
use cmf_wp2_app::lv::*;

pub const FIELDS: [Field; 4] = [Field::Weight, Field::Reps, Field::Sets, Field::Rest];

/// The picker's rows: the widest text is the rest's "10:00".
pub const BIG_W: i32 = 200;
pub const SMALL_W: i32 = 144;
pub const BIG_PX: usize = dots::room((BIG_W * dots::height(dots::PITCH)) as usize);
pub const SMALL_PX: usize = dots::room((SMALL_W * dots::height(dots::SMALL)) as usize);
/// Tops of the picker's rows, as the stock alarm picker has them.

pub fn name(f: Field) -> &'static str {
    match f {
        Field::Weight => "Weight",
        Field::Reps => "Reps",
        Field::Sets => "Sets",
        Field::Rest => "Rest",
    }
}

/// The picker's caption: what the number is.
fn caption(f: Field) -> &'static str {
    match f {
        Field::Weight => "Pounds",
        f => name(f),
    }
}

/// "1:30" for seconds.
pub fn clock(seconds: u32, out: &mut Line<8>) {
    out.num(seconds / 60).push(":");
    if seconds % 60 < 10 {
        out.push("0");
    }
    out.num(seconds % 60);
}

/// What `f` reads now: the rest left while one runs.
fn number(m: &Model, f: Field, now: u32) -> u32 {
    match f {
        Field::Weight => m.weight.into(),
        Field::Reps => m.reps.into(),
        Field::Sets => m.sets.into(),
        Field::Rest if m.resting() => m.left(now),
        Field::Rest => m.rest.into(),
    }
}

/// `f`'s value as the picker shows it: digits, or the rest as a clock.
pub fn digits(f: Field, n: u32, out: &mut Line<8>) {
    if f == Field::Rest { clock(n, out) } else { out.num(n); }
}

/// `f`'s value on its card.
pub fn value(m: &Model, f: Field, now: u32, out: &mut Line<8>) {
    digits(f, number(m, f, now), out);
    if f == Field::Weight {
        out.push(" lb");
    }
}

/// The values one crown step down and up from `f`'s, as the crown would leave them; `None` past an end.
pub fn around(m: &Model, f: Field, now: u32) -> [Option<u32>; 2] {
    [-1, 1].map(|step| {
        let mut n = m.clone();
        n.pick(f);
        (n.turn(step, now) && (f != Field::Rest || !m.resting() || n.resting())).then(|| number(&n, f, now))
    })
}

pub struct Screen {
    pub list: Obj,
    pub action: Obj,
    action_name: Obj,
    pub rows: [Obj; 4],
    values: [Obj; 4],
    pub picker: Obj,
    caption: Obj,
    picked: Readout,
    above: Readout,
    below: Readout,
    pub done: Button,
    accent: i32,
}

/// Pixels the picker's readouts draw into: one big row and two small ones.
pub struct Pixels {
    pub big: &'static mut [u16],
    pub above: &'static mut [u16],
    pub below: &'static mut [u16],
}

/// The list, in one batch.
pub fn list(b: &mut Batch, m: &Model, now: u32, accent: i32) -> Result<(Obj, Obj, Obj, [Obj; 4], [Obj; 4]), LvError> {
    let (page, _bar) = look::list(b)?;
    let (action, action_name) = look::action_row(b, page, "Set done", accent)?;
    let mut rows = [ROOT; 4];
    let mut values = [ROOT; 4];
    for (i, f) in FIELDS.into_iter().enumerate() {
        let mut v = Line::<8>::new();
        value(m, f, now, &mut v);
        let (c, _, val) = look::value_row(b, page, name(f), v.as_str())?;
        rows[i] = c;
        values[i] = val;
    }
    Ok((page, action, action_name, rows, values))
}

/// The picker, hidden, in a batch of its own.
pub fn picker(
    b: &mut Batch,
    big: &'static mut [u16],
    above: &'static mut [u16],
    below: &'static mut [u16],
) -> Result<(Obj, Obj, [Readout; 3], Button), LvError> {
    let layer = look::layer(b)?;
    b.flags(layer, &[Flag::Hidden], &[])?;
    let caption = look::caption(b, layer, "")?;
    let picked = Readout::new(b, layer, big, BIG_W)?;
    let above = Readout::new(b, layer, above, SMALL_W)?;
    let below = Readout::new(b, layer, below, SMALL_W)?;
    let done = look::pill(b, layer, Fill::Grey, Glyph::Confirm)?;
    Ok((layer, caption, [picked, above, below], done))
}

impl Screen {
    pub fn new(
        b: &mut Batch,
        lv: &Lv,
        m: &Model,
        now: u32,
        accent: i32,
        px: Pixels,
        clock: &mut Clock,
    ) -> Result<Screen, LvError> {
        look::theme(b)?;
        // under the list, whose cards cover it as they scroll up
        clock.add(b, ROOT)?;
        let (list, action, action_name, rows, values) = list(b, m, now, accent)?;
        b.submit(lv)?;
        let (picker, caption, [picked, above, below], done) = picker(b, px.big, px.above, px.below)?;
        clock.add(b, picker)?;
        b.submit(lv)?;
        Ok(Screen { list, action, action_name, rows, values, picker, caption, picked, above, below, done, accent })
    }

    /// The field whose card `o` is.
    pub fn row(&self, o: Obj) -> Option<Field> {
        self.rows.iter().position(|r| *r == o).map(|i| FIELDS[i])
    }

    /// Brings the list's values, its action and an open picker up to date with `m`.
    pub fn update(&mut self, b: &mut Batch, m: &Model, now: u32, picking: bool) -> Result<(), LvError> {
        for (i, f) in FIELDS.into_iter().enumerate() {
            let mut v = Line::<8>::new();
            value(m, f, now, &mut v);
            b.text(self.values[i], v.as_str())?;
            let running = f == Field::Rest && m.resting();
            b.style(self.values[i], Prop::TextColor, 0, if running { look::accent_text(self.accent) } else { look::GREY })?;
        }
        b.text(self.action_name, if m.resting() { "Skip rest" } else { "Set done" })?;
        look::set_action(b, self.action, self.action_name, (!m.resting()).then_some(self.accent))?;
        if m.resting() {
            self.rest(b, m, now)?;
        } else if picking {
            self.pick(b, m, now)?;
        }
        let shown = m.resting() || picking;
        b.flags(self.picker, if shown { &[] } else { &[Flag::Hidden] }, if shown { &[Flag::Hidden] } else { &[] })?;
        b.knob(if shown { self.picker } else { self.list })
    }

    /// The rest's countdown, white as the stock timer's, with the X that skips it.
    fn rest(&mut self, b: &mut Batch, m: &Model, now: u32) -> Result<(), LvError> {
        b.text(self.caption, name(Field::Rest))?;
        let mut t = Line::<8>::new();
        clock(m.left(now), &mut t);
        self.picked.show(b, t.as_str(), dots::PITCH, look::WHITE, None)?;
        b.align(self.picked.img, Align::TopMid, 0, PICK_Y)?;
        self.above.show(b, "", dots::SMALL, look::WHITE, Some(true))?;
        self.below.show(b, "", dots::SMALL, look::WHITE, Some(false))?;
        look::set_glyph(b, &mut self.done, Glyph::Cancel)
    }

    /// Draws the picker for `m.field`.
    fn pick(&mut self, b: &mut Batch, m: &Model, now: u32) -> Result<(), LvError> {
        let f = m.field;
        b.text(self.caption, caption(f))?;
        look::set_glyph(b, &mut self.done, Glyph::Confirm)?;
        let mut t = Line::<8>::new();
        digits(f, number(m, f, now), &mut t);
        self.picked.show(b, t.as_str(), dots::PITCH, look::accent_text(self.accent), None)?;
        b.align(self.picked.img, Align::TopMid, 0, PICK_Y)?;
        // the smaller value above and the bigger below, as the stock alarm picker has them
        let [down, up] = around(m, f, now);
        for (r, n, y, top) in [(&mut self.above, down, PICK_ABOVE_Y, true), (&mut self.below, up, PICK_BELOW_Y, false)] {
            let mut t = Line::<8>::new();
            if let Some(n) = n {
                digits(f, n, &mut t);
            }
            r.show(b, t.as_str(), dots::SMALL, look::accent_text(self.accent), Some(top))?;
            b.align(r.img, Align::TopMid, 0, y)?;
        }
        Ok(())
    }

    /// Opens the picker on `m.field` over the list and gives it the crown.
    pub fn open(&mut self, b: &mut Batch, m: &Model, now: u32) -> Result<(), LvError> {
        self.pick(b, m, now)?;
        b.flags(self.picker, &[], &[Flag::Hidden])?;
        b.knob(self.picker)
    }

    /// Back to the list; the crown scrolls it again.
    pub fn close(&mut self, b: &mut Batch) -> Result<(), LvError> {
        b.flags(self.picker, &[Flag::Hidden], &[])?;
        b.knob(self.list)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::model::{REST_MAX, SETS_MAX, WEIGHT_MAX};
    use std::boxed::Box;
    use wp2_core::lvcmd::{self, Table};

    fn batch() -> Batch {
        Batch::with_buf(Box::leak(Box::new([0; BUF])))
    }

    fn apply(t: &mut Table, records: &[u8]) {
        for r in lvcmd::records(records) {
            lvcmd::apply(t, &r.unwrap());
        }
    }

    fn px(n: usize) -> &'static mut [u16] {
        // 64-byte aligned, as the readouts want: a u16 slice inside a boxed aligned block
        let block: &'static mut dots::Pixels<BIG_PX> = Box::leak(Box::new(dots::Pixels::new()));
        &mut block.0[..n]
    }

    #[test]
    fn each_batch_validates_and_fits() {
        let m = Model::new();
        let mut t = Table::new();
        let mut b = batch();
        look::theme(&mut b).unwrap();
        let (_, _, _, rows, _) = list(&mut b, &m, 0, look::ACCENT).unwrap();
        std::println!("list batch: {} B", b.bytes().len());
        assert_eq!(lvcmd::validate(b.bytes(), &t, 0b1111), Ok(()));
        apply(&mut t, b.bytes());
        assert_eq!(rows.len(), 4);
        let n = b.bytes().len();
        let (layer, ..) = picker(&mut b, px(BIG_PX), px(SMALL_PX), px(SMALL_PX)).unwrap();
        std::println!("picker batch: {} B", b.bytes().len() - n);
        assert_eq!(lvcmd::validate(&b.bytes()[n..], &t, 0b1111), Ok(()));
        assert!(t.class(layer.0).is_none(), "not applied yet");
    }

    #[test]
    fn every_update_fits_and_validates() {
        let mut t = Table::new();
        let mut b = batch();
        let m = Model::new();
        look::theme(&mut b).unwrap();
        let (list, action, action_name, rows, values) = list(&mut b, &m, 0, look::ACCENT).unwrap();
        apply(&mut t, b.bytes());
        b.clear();
        let (picker, caption, [picked, above, below], done) =
            picker(&mut b, px(BIG_PX), px(SMALL_PX), px(SMALL_PX)).unwrap();
        apply(&mut t, b.bytes());
        b.clear();
        let mut s = Screen { list, action, action_name, rows, values, picker, caption, picked, above, below, done, accent: look::ACCENT };
        let mut resting = Model::new();
        resting.press(0);
        for (m, picking) in [(&m, false), (&m, true), (&resting, false)] {
            s.update(&mut b, m, 1000, picking).unwrap();
            std::println!("update (resting {}, picking {picking}): {} B", m.resting(), b.bytes().len());
            assert_eq!(lvcmd::validate(b.bytes(), &t, 0b1111), Ok(()));
            b.clear();
        }
    }

    #[test]
    fn values_on_the_cards_and_in_the_picker() {
        let mut m = Model::new();
        let mut v = Line::<8>::new();
        value(&m, Field::Weight, 0, &mut v);
        assert_eq!(v.as_str(), "45 lb");
        let mut v = Line::<8>::new();
        value(&m, Field::Rest, 0, &mut v);
        assert_eq!(v.as_str(), "1:30");
        m.press(0);
        let mut v = Line::<8>::new();
        value(&m, Field::Rest, 30_000, &mut v);
        assert_eq!(v.as_str(), "1:00");
        let mut v = Line::<8>::new();
        digits(Field::Weight, 995, &mut v);
        assert_eq!(v.as_str(), "995");
    }

    #[test]
    fn the_widest_values_fit_the_readouts() {
        let mut l = Line::<8>::new();
        clock(REST_MAX as u32, &mut l);
        assert!(dots::width(l.as_str(), dots::PITCH) <= BIG_W);
        assert!(dots::width(l.as_str(), dots::SMALL) <= SMALL_W);
        assert!(dots::width("995", dots::PITCH) <= BIG_W);
        // and stay inside the round screen at their rows: the top row is the narrowest
        let half = |y: i32| ((233 * 233 - (233 - y) * (233 - y)) as f64).sqrt() as i32;
        assert!(dots::width(l.as_str(), dots::SMALL) / 2 < half(i32::from(PICK_ABOVE_Y)));
    }

    #[test]
    fn steps_around_as_the_crown_turns() {
        let mut m = Model::new();
        assert_eq!(around(&m, Field::Weight, 0), [Some(40), Some(50)]);
        m.pick(Field::Weight);
        m.turn(-100, 0);
        assert_eq!(around(&m, Field::Weight, 0), [None, Some(5)]);
        m.turn(1000, 0);
        assert_eq!(around(&m, Field::Weight, 0), [Some(WEIGHT_MAX as u32 - 5), None]);
        assert_eq!(around(&m, Field::Sets, 0), [None, Some(1)]);
        m.sets = SETS_MAX as u8;
        assert_eq!(around(&m, Field::Sets, 0), [Some(SETS_MAX as u32 - 1), None]);
        // a running rest: 15 s either way, and none below once it would end
        let mut m = Model::new();
        m.press(0);
        assert_eq!(around(&m, Field::Rest, 0), [Some(75), Some(105)]);
        assert_eq!(around(&m, Field::Rest, 80_000), [None, Some(25)]);
        // the picker looks: it changes nothing
        assert_eq!(m.left(0), 90);
    }

    #[test]
    fn clocks() {
        let mut l = Line::new();
        clock(90, &mut l);
        assert_eq!(l.as_str(), "1:30");
        let mut l = Line::new();
        clock(600, &mut l);
        assert_eq!(l.as_str(), "10:00");
        let mut l = Line::new();
        clock(5, &mut l);
        assert_eq!(l.as_str(), "0:05");
    }
}
