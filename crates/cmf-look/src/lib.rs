//! The CMF Watch 3 Pro's stock look for LVGL apps, measured off the stock firmware in the emulator (jx402_08
//! 1.0.1.77): the Settings list (pill cards, a name, a grey value under it, a switch), the round buttons of the
//! timer and the confirm screen, the picker's pill, the dot-digit readout, the empty state of Alarm.
//!
//! Built on `cmf_wp2_app::stock` (the system font, the stock accent, the round scroll bar, page dots): what that
//! module has, this one uses. Cards take their size and colors from `docs/ui-style.md` (the Storage look). Both
//! watches get this look. `docs/components.md` lists every component and when to use it. Screens keep the top 96 px clear for the time, as the
//! stock ones do: the Watch Pro 2's loader draws it over every app, and on the Watch 3 Pro, whose loader draws none,
//! a [`Clock`] does. The accent is the user's watch-wide one ([`accent`]).
//!
//! Taps: every control here sends PRESSED and CLICKED; feed every event to a [`Taps`]. LVGL sends CLICKED at the
//! lift; a finger that moves past LVGL's scroll limit (10 px) scrolls the screen and sends none, and the back swipe
//! takes the finger without one. BUTTON and PAUSE call [`Taps::cancel`]; a confirm, picker, popup or sheet that closes
//! calls [`Taps::screen_changed`], and so does a tap that opens one.
#![no_std]

#[cfg(feature = "canvas")]
pub mod canvas;
pub mod dots;
pub mod glyph;
mod parts;

use cmf_wp2_app::lv::*;
use cmf_wp2_app::{Event, LV, stock};
/// What an app needs of LVGL besides the components: the batch, its handles, placing on a [`layer`].
pub use cmf_wp2_app::lv::{Align, Batch, Lv, LvError, Obj, ROOT};
/// The stock pagers and the phone's music page, as the SDK has them.
pub use cmf_wp2_app::stock::{HPager, Music, Pager, hpager, music, pager};
pub use glyph::Glyph;
pub use parts::*;
/// The system font (its own batch, first) and every label in it, white (first in the screen batch).
pub use cmf_wp2_app::stock::theme;

/// Font slot of the clock's smaller font.
pub const SMALL_FONT: u8 = 1;
/// Font slot of [`big_text`]'s font, the largest the firmware has.
pub const BIG_FONT: u8 = 2;
/// Font slot of a card's second line, notes and facts.
pub const NOTE_FONT: u8 = 3;

/// Opens the four fonts the components use: the system font, [`SMALL_FONT`], [`BIG_FONT`] and [`NOTE_FONT`]. They are
/// all an app gets at once. Submit it as a batch of its own, before the screen.
pub fn font(b: &mut Batch) -> Result<(), LvError> {
    stock::font(b)?;
    b.font(SMALL_FONT, StockFont::F28M)?;
    b.font(BIG_FONT, StockFont::F48M)?;
    b.font(NOTE_FONT, StockFont::F24M)
}

// The stock palette (RGB565). The emulator's frame shows each channel at about 96 %; these are the values that
// give the measured colors.
pub const BLACK: i32 = 0x0000;
pub const WHITE: i32 = 0xFFFF;
/// A list card, and one while pressed (docs/ui-style.md, "Rows").
pub const CARD: i32 = stock::ROW_BG;
pub const CARD_PRESSED: i32 = stock::ROW_PRESSED;
/// A secondary round or pill button, the empty state's circle: #313031.
pub const RAISED: i32 = 0x3186;
/// The icons on buttons, a switch that is on: #F7F3F7.
pub const ICON: i32 = 0xF79E;
/// A row's value under its name, notes.
pub const GREY: i32 = stock::GREY;
/// A switch that is off.
pub const TRACK: i32 = 0x4A49;
/// The icon of a button that does nothing now.
pub const DISABLED: i32 = 0x5AEB;
/// The stock accent (#FF4518): the confirm button, the picker's selected value. [`accent`] gives the user's.
pub const ACCENT: i32 = stock::ACCENT;

/// The accent the user set for the whole watch (the Accent app, or the phone: a color of theirs, or Follow face),
/// else [`ACCENT`] on a loader without the setting (`cmf_wp2_app::accent`). Following the face, a face color that
/// reads under 3:1 on black (the Watch 3 Pro's grey) gives [`ACCENT`] too; a color the user picked stays as picked,
/// and [`accent_text`] keeps text drawn in it readable. Call it on launch and on RESUME.
pub fn accent(api: &cmf_wp2_app::Api) -> i32 {
    use cmf_wp2_app::accent::{Accent, Source};
    match Accent::open(api).and_then(|a| a.get()) {
        Ok(s) if s.source == Source::Face && !readable(i32::from(s.rgb)) => ACCENT,
        Ok(s) => i32::from(s.rgb),
        Err(_) => ACCENT,
    }
}

/// The color for text drawn in the accent on black (the picker's digits, a running value): the accent when it reads
/// at 3:1 or more there, else white. Fills keep the accent itself.
pub fn accent_text(accent: i32) -> i32 {
    if readable(accent) { accent } else { WHITE }
}

/// Whether `c` reads at 3:1 or more on black (WCAG: relative luminance of 0.10 or more), the least for large text.
pub fn readable(c: i32) -> bool {
    // sRGB to linear for a 6-bit channel, times 65535 (a 5-bit channel v reads as (v << 1) | (v >> 4))
    const LIN: [u32; 64] = [
        0, 81, 161, 244, 345, 466, 609, 776, 965, 1180, 1420, 1687, 1980, 2301, 2651, 3030, 3439, 3879, 4349, 4851,
        5386, 5953, 6554, 7189, 7858, 8562, 9302, 10078, 10890, 11739, 12626, 13551, 14513, 15515, 16556, 17636, 18757,
        19918, 21120, 22363, 23648, 24974, 26344, 27756, 29211, 30710, 32253, 33840, 35471, 37148, 38870, 40638,
        42452, 44312, 46219, 48173, 50174, 52223, 54320, 56465, 58659, 60901, 63193, 65535,
    ];
    let five = |v: i32| u64::from(LIN[((v << 1 | v >> 4) & 63) as usize]);
    let six = |v: i32| u64::from(LIN[(v & 63) as usize]);
    // luminance times 65535 * 10000, against 0.10 times the same
    let l = 2126 * five((c >> 11) & 31) + 7152 * six((c >> 5) & 63) + 722 * five(c & 31);
    l >= 65_535 * 1000
}

/// An accent fill while pressed: each channel at 80 %, as the stock buttons darken.
pub fn pressed(c: i32) -> i32 {
    let k = |v: i32| (v * 4 + 2) / 5;
    k((c >> 11) & 31) << 11 | k((c >> 5) & 63) << 5 | k(c & 31)
}

/// Text and icons on an accent fill: white on the stock accent, as the stock buttons have it, else whichever of
/// black and white contrasts more with the user's color (`cmf_wp2_app::accent::on_accent`).
pub fn on_accent(c: i32) -> i32 {
    if c == ACCENT { WHITE } else { cmf_wp2_app::accent::on_accent(c as u16) }
}

// Geometry of the 466 x 466 screen.
pub const SCREEN: i32 = 466;
/// Top of the first card; the time sits above it.
pub const TOP: i32 = 96;
pub const CARD_W: i32 = 418;
pub const CARD_H: i32 = 112;
pub const CARD_GAP: i32 = 10;
/// A card's text starts this far in from its left edge.
pub const TEXT_X: i32 = 40;
/// The name and the value of a two-line card, from its middle.
pub const NAME_DY: i16 = -18;
pub const VALUE_DY: i16 = 22;
pub const SWITCH_W: i32 = 60;
pub const SWITCH_H: i32 = 30;
pub const KNOB: i32 = 26;
/// From a switch's right end to its card's.
pub const SWITCH_R: i32 = 28;
/// The round buttons of the timer and the confirm screen: their side, the top of the pair, the left one's and the
/// right one's offsets from the centre line.
pub const ROUND: i32 = 120;
pub const ROUND_TOP: i32 = 324;
pub const ROUND_LEFT: i16 = -81;
pub const ROUND_RIGHT: i16 = 79;
/// The picker's pill button at the bottom.
pub const PILL_W: i32 = 256;
pub const PILL_H: i32 = 86;
pub const PILL_TOP: i32 = 358;
/// The confirm screen's text: its width, the middle of the block, the line pitch.
pub const ASK_W: i32 = 372;
pub const ASK_MID: i32 = 204;
pub const ASK_PITCH: i32 = 47;
/// The empty state: its circle's top and the label's middle.
pub const EMPTY_TOP: i32 = 130;
pub const EMPTY_LABEL: i32 = 308;

/// Line heights of the system font and of [`NOTE_FONT`].
const LINE_H: i32 = 40;
const NOTE_H: i32 = 30;

/// Line spacing that gives [`ASK_PITCH`] with the system font ([`LINE_H`] in the emulator).
const ASK_SPACE: i32 = ASK_PITCH - LINE_H;

fn clear_pads(b: &mut Batch, o: Obj) -> Result<(), LvError> {
    for p in [Prop::PadTop, Prop::PadBottom, Prop::PadLeft, Prop::PadRight, Prop::BorderWidth] {
        b.style(o, p, 0, 0)?;
    }
    Ok(())
}

/// A full-screen black layer over `ROOT` that keeps the crown: the base of a single screen (a picker, the timer's
/// layout). Its children are placed with `align`. It sends no events; taps on it reach nothing.
pub fn layer(b: &mut Batch) -> Result<Obj, LvError> {
    let o = b.create(Class::Obj, ROOT)?;
    b.size(o, SCREEN, SCREEN)?;
    clear_pads(b, o)?;
    b.style(o, Prop::Radius, 0, 0)?;
    b.style(o, Prop::BgColor, 0, BLACK)?;
    b.style(o, Prop::BgOpa, 0, 255)?;
    b.flags(o, &[], &[Flag::Scrollable])?;
    Ok(o)
}

/// The stock list: a full-screen column of cards from [`TOP`], [`CARD_GAP`] apart, that the crown and a drag scroll,
/// with the round scroll bar. The last card can scroll up to the top. Returns (list, bar).
pub fn list(b: &mut Batch) -> Result<(Obj, Obj), LvError> {
    let page = b.create(Class::Obj, ROOT)?;
    b.size(page, SCREEN, SCREEN)?;
    clear_pads(b, page)?;
    // see-through, as the stock list, so the loader's time shows above the first card
    b.style(page, Prop::Radius, 0, 0)?;
    b.style(page, Prop::BgOpa, 0, 0)?;
    b.style(page, Prop::PadTop, 0, TOP)?;
    // the cards' left edge: flex's cross-axis centring leaves them at x 0 on the Watch 3 Pro
    b.style(page, Prop::PadLeft, 0, (SCREEN - CARD_W) / 2)?;
    b.style(page, Prop::PadBottom, 0, SCREEN - TOP - CARD_H)?;
    b.style(page, Prop::PadRow, 0, CARD_GAP)?;
    b.flex(page, Flow::Column, FlexAlign::Start, FlexAlign::Start, FlexAlign::Start)?;
    let bar = b.scroll_bar(page)?;
    b.knob(page)?;
    Ok((page, bar))
}

/// Subscribes `o` to what [`Taps`] reads.
pub fn tappable(b: &mut Batch, o: Obj) -> Result<(), LvError> {
    b.events(o, &[Ev::Pressed, Ev::Clicked])
}

/// A stock card: [`CARD_W`] x [`CARD_H`], fully rounded, [`CARD_PRESSED`] while pressed, tappable.
pub fn card(b: &mut Batch, parent: Obj) -> Result<Obj, LvError> {
    let c = b.create(Class::Obj, parent)?;
    b.size(c, CARD_W, CARD_H)?;
    clear_pads(b, c)?;
    b.style(c, Prop::Radius, 0, CARD_H / 2)?;
    b.style(c, Prop::BgColor, 0, CARD)?;
    b.style(c, Prop::BgOpa, 0, 255)?;
    b.style(c, Prop::BgColor, stock::PRESSED, CARD_PRESSED)?;
    b.flags(c, &[], &[Flag::Scrollable])?;
    tappable(b, c)?;
    Ok(c)
}

fn label(b: &mut Batch, parent: Obj, text: &str, color: i32) -> Result<Obj, LvError> {
    let l = b.create(Class::Label, parent)?;
    b.text(l, text)?;
    if color != WHITE {
        b.style(l, Prop::TextColor, 0, color)?;
    }
    Ok(l)
}

/// A line of a card, `w` px wide from `x`, its middle `dy` from the card's; what doesn't fit ends in dots.
fn line(b: &mut Batch, card: Obj, text: &str, color: i32, (x, dy, w): (i32, i16, i32)) -> Result<Obj, LvError> {
    let l = label(b, card, text, color)?;
    b.size(l, w, LINE_H)?;
    b.long_mode(l, LongMode::Dot)?;
    b.align(l, Align::LeftMid, x as i16, dy)?;
    Ok(l)
}

/// The two lines of a card from `x`: `name` in `ink`, `value` under it in [`GREY`] and [`NOTE_FONT`].
fn two_lines(b: &mut Batch, card: Obj, x: i32, name: &str, value: &str, ink: i32) -> Result<(Obj, Obj), LvError> {
    let w = CARD_W - x - TEXT_X;
    let n = line(b, card, name, ink, (x, NAME_DY, w))?;
    let v = line(b, card, value, GREY, (x, VALUE_DY + (LINE_H - NOTE_H) as i16 / 2, w))?;
    b.style(v, Prop::TextFont, 0, NOTE_FONT as i32)?;
    Ok((n, v))
}

/// A one-line card: its name. Returns (card, name).
pub fn row(b: &mut Batch, parent: Obj, name: &str) -> Result<(Obj, Obj), LvError> {
    let c = card(b, parent)?;
    let n = line(b, c, name, WHITE, (TEXT_X, 0, CARD_W - 2 * TEXT_X))?;
    Ok((c, n))
}

/// A two-line card as the stock Display settings: the name in white, its value in grey under it. Returns
/// (card, name, value); change the value with `b.text(value, ..)`.
pub fn value_row(b: &mut Batch, parent: Obj, name: &str, value: &str) -> Result<(Obj, Obj, Obj), LvError> {
    let c = card(b, parent)?;
    let (n, v) = two_lines(b, c, TEXT_X, name, value, WHITE)?;
    Ok((c, n, v))
}

/// A card that is the screen's main action, filled with the accent (the stock confirm button's color on a list
/// card): its name centred. Returns (card, name).
pub fn action_row(b: &mut Batch, parent: Obj, name: &str, accent: i32) -> Result<(Obj, Obj), LvError> {
    let c = card(b, parent)?;
    b.style(c, Prop::BgColor, 0, accent)?;
    b.style(c, Prop::BgColor, stock::PRESSED, pressed(accent))?;
    let n = label(b, c, name, on_accent(accent))?;
    b.align(n, Align::Center, 0, 0)?;
    Ok((c, n))
}

/// Turns an [`action_row`] into a plain card (`accent` None) or back.
pub fn set_action(b: &mut Batch, card: Obj, name: Obj, accent: Option<i32>) -> Result<(), LvError> {
    let (fill, ink) = accent.map_or((CARD, WHITE), |a| (a, on_accent(a)));
    b.style(card, Prop::BgColor, 0, fill)?;
    b.style(card, Prop::BgColor, stock::PRESSED, accent.map_or(CARD_PRESSED, pressed))?;
    b.style(name, Prop::TextColor, 0, ink)
}

/// The stock switch: a 60 x 30 track, a black 26 px knob, [`ICON`] and the knob on the right when on.
#[derive(Clone, Copy, Debug)]
pub struct Switch {
    pub track: Obj,
    pub knob: Obj,
}

pub fn switch(b: &mut Batch, parent: Obj, on: bool) -> Result<Switch, LvError> {
    let track = b.create(Class::Obj, parent)?;
    b.size(track, SWITCH_W, SWITCH_H)?;
    clear_pads(b, track)?;
    b.style(track, Prop::Radius, 0, stock::CIRCLE)?;
    b.style(track, Prop::BgOpa, 0, 255)?;
    b.flags(track, &[], &[Flag::Clickable, Flag::Scrollable])?;
    b.align(track, Align::RightMid, -SWITCH_R as i16, 0)?;
    let knob = b.create(Class::Obj, track)?;
    b.size(knob, KNOB, KNOB)?;
    clear_pads(b, knob)?;
    b.style(knob, Prop::Radius, 0, stock::CIRCLE)?;
    b.style(knob, Prop::BgColor, 0, BLACK)?;
    b.style(knob, Prop::BgOpa, 0, 255)?;
    b.flags(knob, &[], &[Flag::Clickable, Flag::Scrollable])?;
    let s = Switch { track, knob };
    set_switch(b, s, on)?;
    Ok(s)
}

pub fn set_switch(b: &mut Batch, s: Switch, on: bool) -> Result<(), LvError> {
    b.style(s.track, Prop::BgColor, 0, if on { ICON } else { TRACK })?;
    let inset = ((SWITCH_H - KNOB) / 2) as i16;
    if on { b.align(s.knob, Align::RightMid, -inset, 0) } else { b.align(s.knob, Align::LeftMid, inset, 0) }
}

/// A one-line card with a switch on the right. Returns (card, name, switch); the card is what is tapped.
pub fn switch_row(b: &mut Batch, parent: Obj, name: &str, on: bool) -> Result<(Obj, Obj, Switch), LvError> {
    let c = card(b, parent)?;
    let n = line(b, c, name, WHITE, (TEXT_X, 0, CARD_W - TEXT_X - SWITCH_W - 2 * SWITCH_R))?;
    let s = switch(b, c, on)?;
    Ok((c, n, s))
}

/// A glyph image in `ink` on `fill`, centred in `parent` (whose fill is `fill`). An error once the app holds
/// different glyph images than its [`glyph_slots!`].
pub fn icon(b: &mut Batch, parent: Obj, g: Glyph, fill: i32, ink: i32) -> Result<Obj, LvError> {
    let img = b.image(parent)?;
    set_icon(b, img, g, fill, ink)?;
    b.align(img, Align::Center, 0, 0)?;
    Ok(img)
}

fn set_icon(b: &mut Batch, img: Obj, g: Glyph, fill: i32, ink: i32) -> Result<(), LvError> {
    let px = glyph::pixels(g, fill as u16, ink as u16).ok_or(LvError::Code(-22))?;
    b.set_image(img, px, glyph::SIZE as u16, glyph::SIZE as u16)
}

/// Kinds of button: the accent fill (the screen's main action) or the grey one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    Accent(i32),
    Grey,
}

impl Fill {
    fn colors(self) -> (i32, i32) {
        match self {
            Fill::Accent(a) => (a, on_accent(a)),
            Fill::Grey => (RAISED, ICON),
        }
    }
}

/// A button with its glyph.
#[derive(Clone, Copy, Debug)]
pub struct Button {
    pub obj: Obj,
    pub icon: Obj,
    fill: Fill,
    glyph: Glyph,
}

/// While pressed a button dims to 80 %, glyph and all: over the black screen that is the stock pressed accent.
const PRESSED_OPA: i32 = 204;

fn button(b: &mut Batch, parent: Obj, w: i32, h: i32, f: Fill, g: Glyph) -> Result<Button, LvError> {
    let o = b.create(Class::Btn, parent)?;
    b.size(o, w, h)?;
    clear_pads(b, o)?;
    let (fill, ink) = f.colors();
    b.style(o, Prop::Radius, 0, stock::CIRCLE)?;
    b.style(o, Prop::BgColor, 0, fill)?;
    b.style(o, Prop::BgOpa, 0, 255)?;
    b.style(o, Prop::Opa, stock::PRESSED, PRESSED_OPA)?;
    tappable(b, o)?;
    let icon = icon(b, o, g, fill, ink)?;
    Ok(Button { obj: o, icon, fill: f, glyph: g })
}

/// A round button of the stock pair at the bottom (timer, stopwatch, confirm): `x` is [`ROUND_LEFT`] or
/// [`ROUND_RIGHT`].
pub fn round(b: &mut Batch, parent: Obj, x: i16, f: Fill, g: Glyph) -> Result<Button, LvError> {
    let btn = button(b, parent, ROUND, ROUND, f, g)?;
    b.align(btn.obj, Align::TopMid, x, ROUND_TOP as i16)?;
    Ok(btn)
}

/// The picker's wide pill at the bottom.
pub fn pill(b: &mut Batch, parent: Obj, f: Fill, g: Glyph) -> Result<Button, LvError> {
    let btn = button(b, parent, PILL_W, PILL_H, f, g)?;
    b.align(btn.obj, Align::TopMid, -2, PILL_TOP as i16)?;
    Ok(btn)
}

/// Puts another glyph on a button, in its own colors: one button that does two things, never at once.
pub fn set_glyph(b: &mut Batch, btn: &mut Button, g: Glyph) -> Result<(), LvError> {
    let (fill, ink) = btn.fill.colors();
    set_icon(b, btn.icon, g, fill, ink)?;
    btn.glyph = g;
    Ok(())
}

/// Greys a button's glyph out (it stays tappable: the app ignores it) or brings it back.
pub fn set_enabled(b: &mut Batch, btn: Button, on: bool) -> Result<(), LvError> {
    let (fill, ink) = btn.fill.colors();
    set_icon(b, btn.icon, btn.glyph, fill, if on { ink } else { DISABLED })
}

/// A grey line of text centred under the time, for what a screen is about when the stock one would have no words
/// (a picker of one value). Composed: no stock screen has it.
pub fn caption(b: &mut Batch, parent: Obj, text: &str) -> Result<Obj, LvError> {
    let l = label(b, parent, text, GREY)?;
    b.align(l, Align::TopMid, 0, 56)?;
    Ok(l)
}

/// The stock confirm screen: the question in white, centred, and a pair of round buttons, the grey cancel (X) on
/// the left and the accent confirm (check) on the right. It covers what is under it until `del(root)`.
#[derive(Clone, Copy, Debug)]
pub struct Confirm {
    pub root: Obj,
    pub text: Obj,
    pub no: Button,
    pub yes: Button,
}

pub fn confirm(b: &mut Batch, question: &str, accent: i32) -> Result<Confirm, LvError> {
    let root = layer(b)?;
    // takes the taps that miss both buttons, so nothing under it gets them
    b.flags(root, &[Flag::Clickable], &[])?;
    let text = label(b, root, question, WHITE)?;
    b.size(text, ASK_W, CONTENT)?;
    b.style(text, Prop::TextAlign, 0, 2)?;
    b.style(text, Prop::TextLineSpace, 0, ASK_SPACE)?;
    b.align(text, Align::Center, 0, (ASK_MID - SCREEN / 2) as i16)?;
    let no = round(b, root, ROUND_LEFT, Fill::Grey, Glyph::Cancel)?;
    let yes = round(b, root, ROUND_RIGHT, Fill::Accent(accent), Glyph::Confirm)?;
    Ok(Confirm { root, text, no, yes })
}

/// The stock empty state (Alarm with no alarms): a grey circle with a glyph, a line under it. An error state is
/// the same with [`Glyph::Alert`]. Returns (circle, label).
pub fn empty(b: &mut Batch, parent: Obj, g: Glyph, text: &str) -> Result<(Obj, Obj), LvError> {
    let c = b.create(Class::Obj, parent)?;
    b.size(c, ROUND, ROUND)?;
    clear_pads(b, c)?;
    b.style(c, Prop::Radius, 0, stock::CIRCLE)?;
    b.style(c, Prop::BgColor, 0, RAISED)?;
    b.style(c, Prop::BgOpa, 0, 255)?;
    b.flags(c, &[], &[Flag::Scrollable])?;
    b.align(c, Align::TopMid, -2, EMPTY_TOP as i16)?;
    icon(b, c, g, RAISED, ICON)?;
    let l = label(b, parent, text, WHITE)?;
    b.size(l, ASK_W, CONTENT)?;
    b.style(l, Prop::TextAlign, 0, 2)?;
    b.align(l, Align::TopMid, 0, (EMPTY_LABEL - 20) as i16)?;
    Ok((c, l))
}

/// A dot-digit readout: an image over the app's own pixels (`px`, `w` px per row, at least
/// `w * dots::height(pitch)` long), redrawn by [`Readout::show`]. Text and color change in place.
pub struct Readout {
    pub img: Obj,
    px: &'static mut [u16],
    w: i32,
}

impl Readout {
    /// `px` is [`dots::room`] for the pixels the readout shows (`w` times the height); the readout uses it from its
    /// first 64-byte boundary on ([`dots::aligned`]).
    pub fn new(b: &mut Batch, parent: Obj, px: &'static mut [u16], w: i32) -> Result<Readout, LvError> {
        let px = dots::aligned(px);
        let img = b.image(parent)?;
        Ok(Readout { img, px, w })
    }

    /// Draws `text` at `pitch` in `color` (`fade` as [`dots::render`]) and points the image at it; place it with
    /// `align` afterwards (its size is the text's).
    pub fn show(&mut self, b: &mut Batch, text: &str, pitch: i32, color: i32, fade: Option<bool>) -> Result<(), LvError> {
        self.show_by(b, text, pitch, |_| color, fade)
    }

    /// As [`Readout::show`], each char in `color(i)` (`i` its index in `text`); a char in [`BLACK`] is left out but
    /// keeps its place.
    pub fn show_by(
        &mut self,
        b: &mut Batch,
        text: &str,
        pitch: i32,
        color: impl Fn(usize) -> i32,
        fade: Option<bool>,
    ) -> Result<(), LvError> {
        let (w, h) = dots::render_by(self.px, self.w, text, pitch, |i| color(i) as u16, fade);
        // nothing to draw (an empty text, a row past the end of a range): LVGL takes no empty image, so hide it
        if w == 0 || h == 0 {
            return b.flags(self.img, &[Flag::Hidden], &[]);
        }
        b.flags(self.img, &[], &[Flag::Hidden])?;
        // the image shows the first `w` columns of each `self.w`-wide row: draw packed rows instead
        if w < self.w {
            for y in 1..h {
                let (from, to) = ((y * self.w) as usize, (y * w) as usize);
                self.px.copy_within(from..from + w as usize, to);
            }
        }
        // SAFETY: LVGL reads these pixels while the image shows them; this Readout is their only writer
        let shown: &'static [u16] = unsafe { core::slice::from_raw_parts(self.px.as_ptr(), (w * h) as usize) };
        b.set_image(self.img, shown, w as u16, h as u16)
    }
}

/// Where the picker's rows sit, as the stock alarm picker places them: the row above, the selected one, the row
/// below (tops of the dot images, `Align::TopMid`).
pub const PICK_ABOVE_Y: i16 = 100;
pub const PICK_Y: i16 = 185;
pub const PICK_BELOW_Y: i16 = 288;

/// Width of a picker's middle row at `pitch` for `chars` chars.
pub const fn pick_w(chars: i32, pitch: i32) -> i32 {
    chars * (5 * pitch + pitch + 1)
}

/// Buffer for a picker's middle row: `dots::Pixels<{ pick_px(chars, pitch) }>`, with [`pick_w`] as its width.
pub const fn pick_px(chars: i32, pitch: i32) -> usize {
    dots::room((pick_w(chars, pitch) * dots::height(pitch)) as usize)
}

/// Width of a neighbor row ([`Digits`]): one digit at `pitch`.
pub const fn neighbor_w(pitch: i32) -> i32 {
    5 * pitch
}

/// Buffer for a [`Digits`] neighbor row: `dots::Pixels<{ neighbor_px(small) }>`, with [`neighbor_w`] as its width.
pub const fn neighbor_px(pitch: i32) -> usize {
    dots::room((neighbor_w(pitch) * dots::height(pitch)) as usize)
}

/// The stock alarm picker with one column per digit: the value in big dots, the column the crown turns in the
/// accent and the others white, and the turning column's digit one less above it and one more below it, faded, as
/// the alarm shows them. The neighbors show for the turning column only: a row of neighbors for every digit of an
/// amount would cost the app about 25 KiB of pixels. The app keeps the value and which column is selected; a tap
/// picks a column with [`Digits::column`].
pub struct Digits {
    pub rows: [Readout; 3],
}

impl Digits {
    /// `px`: the middle row's pixels ([`pick_px`], `w[0]` = [`pick_w`]), then the row above's and below's
    /// ([`neighbor_px`], `w[1]`, `w[2]` = [`neighbor_w`]).
    pub fn new(
        b: &mut Batch,
        parent: Obj,
        px: [&'static mut [u16]; 3],
        w: [i32; 3],
    ) -> Result<Digits, LvError> {
        let [m, a, z] = px;
        Ok(Digits {
            rows: [Readout::new(b, parent, m, w[0])?, Readout::new(b, parent, a, w[1])?, Readout::new(b, parent, z, w[2])?],
        })
    }

    /// Shows `text` (digits and separators, at most 12 chars) with the digit at char index `sel` in `accent`. The
    /// middle row is at `pitch`, the others at `small`.
    pub fn show(
        &mut self,
        b: &mut Batch,
        text: &str,
        sel: usize,
        pitch: i32,
        small: i32,
        accent: i32,
    ) -> Result<(), LvError> {
        let ink = |i: usize| if i == sel { accent_text(accent) } else { WHITE };
        let [mid, above, below] = &mut self.rows;
        mid.show_by(b, text, pitch, ink, None)?;
        b.align(mid.img, Align::TopMid, 0, PICK_Y)?;
        // the turning column's centre, from the screen's centre
        let left = SCREEN / 2 - dots::width(text, pitch) / 2;
        let col = dots::spans(text, pitch).find(|(i, _, _)| *i == sel).map(|(_, l, w)| left + l + w / 2 - SCREEN / 2);
        let d = text.as_bytes().get(sel).copied().filter(u8::is_ascii_digit);
        for (r, step, y, top) in [(above, 9, PICK_ABOVE_Y, true), (below, 1, PICK_BELOW_Y, false)] {
            let mut t = [0u8; 1];
            let shown = match (d, col) {
                (Some(c), Some(_)) => {
                    t[0] = b'0' + (c - b'0' + step) % 10;
                    core::str::from_utf8(&t).unwrap_or("")
                }
                _ => "",
            };
            r.show(b, shown, small, accent_text(accent), Some(top))?;
            b.align(r.img, Align::TopMid, col.unwrap_or(0) as i16, y)?;
        }
        Ok(())
    }

    /// The digit (its char index in `text`) nearest a tap at screen `x`, with the middle row centred at `pitch`.
    pub fn column(text: &str, pitch: i32, x: i32) -> Option<usize> {
        let left = SCREEN / 2 - dots::width(text, pitch) / 2;
        let digit = |i: usize| text.as_bytes().get(i).is_some_and(u8::is_ascii_digit);
        dots::spans(text, pitch)
            .filter(|(i, _, _)| digit(*i))
            .min_by_key(|(_, l, w)| (left + l + w / 2 - x).abs())
            .map(|(i, _, _)| i)
    }
}

/// Text bigger than the system font, white and centred, in [`BIG_FONT`] (48 px), wrapping at `w` px: a message
/// meant to be read from across a counter. Returns the label; set its text with `b.text`.
pub fn big_text(b: &mut Batch, parent: Obj, text: &str, w: i32) -> Result<Obj, LvError> {
    let l = label(b, parent, text, WHITE)?;
    b.style(l, Prop::TextFont, 0, i32::from(BIG_FONT))?;
    b.style(l, Prop::TextAlign, 0, 2)?;
    b.size(l, w, cmf_wp2_app::lv::CONTENT)?;
    b.align(l, Align::Center, 0, 0)?;
    Ok(l)
}

/// A screen the crown counts on directly, for apps whose crown changes a value as it turns (strokes, a score, a
/// move) and never opens a picker: a black layer that takes the crown, with the stock caption above a big dot
/// readout. Add round buttons or a pill under it as the app needs. Turns arrive as `CROWN` events while it is shown
/// and has the knob (`b.knob(live.layer)`).
pub struct Live {
    pub layer: Obj,
    pub caption: Obj,
    pub value: Readout,
}

impl Live {
    pub fn new(b: &mut Batch, caption: &str, px: &'static mut [u16], w: i32) -> Result<Live, LvError> {
        let layer = layer(b)?;
        let cap = self::caption(b, layer, caption)?;
        let value = Readout::new(b, layer, px, w)?;
        Ok(Live { layer, caption: cap, value })
    }

    /// Shows `text` big and centred in the screen's upper half, in `color`.
    pub fn show(&mut self, b: &mut Batch, text: &str, color: i32) -> Result<(), LvError> {
        self.value.show(b, text, dots::PITCH, color, None)?;
        b.align(self.value.img, Align::TopMid, 0, PICK_Y)
    }
}

/// The time at the top of the screen, as the stock screens of the Watch 3 Pro show it ("04:08", white, its glyphs at
/// y 9..29): the loader draws no status bar there. The Watch Pro 2's loader draws its own over every app, so there
/// the clock stays empty. One label per screen that shows it, made before what scrolls over it (a list's cards cover
/// it, as stock ones do); a confirm has none.
pub struct Clock {
    labels: [Obj; 4],
    count: usize,
    on: bool,
    shown: Option<(u8, u8)>,
}

impl Clock {
    /// Whether this watch wants one: a Watch 3 Pro, as the accent service reports the model.
    pub fn new(api: &cmf_wp2_app::Api) -> Clock {
        let on = cmf_wp2_app::accent::Accent::open(api).and_then(|a| a.face()).is_ok_and(|f| f.model == 1);
        Clock { labels: [ROOT; 4], count: 0, on, shown: None }
    }

    /// A clock on `parent` (up to four).
    pub fn add(&mut self, b: &mut Batch, parent: Obj) -> Result<(), LvError> {
        if !self.on || self.count == self.labels.len() {
            return Ok(());
        }
        let l = label(b, parent, "", WHITE)?;
        b.style(l, Prop::TextFont, 0, i32::from(SMALL_FONT))?;
        b.align(l, Align::TopMid, 0, CLOCK_Y)?;
        self.labels[self.count] = l;
        self.count += 1;
        self.shown = None;
        Ok(())
    }

    /// Writes the time if the minute changed; `Ok(true)` when it did, so the batch needs a submit.
    pub fn tick(&mut self, b: &mut Batch, api: &cmf_wp2_app::Api) -> Result<bool, LvError> {
        let Some(t) = api.time().filter(|_| self.count > 0) else { return Ok(false) };
        if self.shown == Some((t.hour, t.minute)) {
            return Ok(false);
        }
        let text = clock_text(t.hour, t.minute);
        let text = core::str::from_utf8(&text).unwrap_or("");
        for l in &self.labels[..self.count] {
            b.text(*l, text)?;
        }
        self.shown = Some((t.hour, t.minute));
        Ok(true)
    }

    /// Milliseconds to the next minute, to wake for it; `None` without a clock.
    pub fn wait(&self, api: &cmf_wp2_app::Api) -> Option<u32> {
        let t = api.time().filter(|_| self.count > 0)?;
        Some((60 - u32::from(t.second.min(59))) * 1000)
    }
}

/// Top of the clock's line box, so its glyphs sit at y 9..29.
const CLOCK_Y: i16 = 7;

/// "04:08": two digits each, as the stock screens write it.
fn clock_text(hour: u8, minute: u8) -> [u8; 5] {
    [b'0' + hour / 10 % 10, b'0' + hour % 10, b':', b'0' + minute / 10 % 10, b'0' + minute % 10]
}

/// Taps on the controls here: a CLICKED counts only after a PRESSED on the same object since the last
/// [`Taps::cancel`]. A lift with no press of its own (the finger that opened the app, one left over from before a
/// pause or a screen change) does nothing, and neither does a drag, which LVGL ends without a CLICKED.
///
/// When a tap opens or closes a covering screen (a confirm, a picker, a popup, a sheet), call [`Taps::screen_changed`]: a
/// press within [`SETTLE_MS`] after does nothing. That is the second tap of a double tap, or a tap aimed at the screen
/// that just went away, landing on whatever is there now: a double tap on Remove must not hit the confirm's check
/// that the first tap opened. A screen that something else opens (a timer, a sensor, an alarm) calls
/// [`Taps::cancel`] instead, so the user's first tap on it counts.
#[derive(Clone, Copy, Debug, Default)]
pub struct Taps {
    down: Option<u16>,
    quiet_until: Option<u32>,
}

/// How long after a tap changes the screen a press is still taken as aimed at the old one: the new screen is on the
/// panel within 125 ms (measured in the emulator: the batch goes 20-23 ms after the CLICKED, the next frame shows
/// it), plus the 300 ms from one tap's lift to the next press that Android allows a double tap
/// (`ViewConfiguration.DOUBLE_TAP_TIMEOUT`).
pub const SETTLE_MS: u32 = 425;

const PRESSED: i16 = 1;
const CLICKED: i16 = 7;

impl Taps {
    pub fn new() -> Taps {
        Taps { down: None, quiet_until: None }
    }

    /// For every event, with `api.now()`: the object tapped, if this is a tap.
    pub fn event(&mut self, e: &Event, now: u32) -> Option<Obj> {
        if e.kind != LV {
            return None;
        }
        match e.y {
            PRESSED => {
                self.down = if self.settled(now) { Some(e.x as u16) } else { None };
                None
            }
            CLICKED => (self.down.take() == Some(e.x as u16)).then_some(Obj(e.x as u16)),
            _ => None,
        }
    }

    /// BUTTON, PAUSE, or a screen that something other than a tap built over the one that was pressed.
    pub fn cancel(&mut self) {
        self.down = None;
    }

    /// A tap opened or closed a covering screen at `now`: drops the press in progress and ignores presses for
    /// [`SETTLE_MS`].
    pub fn screen_changed(&mut self, now: u32) {
        self.down = None;
        self.quiet_until = Some(now.wrapping_add(SETTLE_MS));
    }

    /// Whether a press at `now` counts: no tap opened or closed a covering screen in the last [`SETTLE_MS`]. Canvas
    /// apps, which read touches themselves, ask this on TOUCH_DOWN.
    pub fn settled(&mut self, now: u32) -> bool {
        match self.quiet_until {
            Some(t) if (t.wrapping_sub(now) as i32) > 0 => false,
            _ => {
                self.quiet_until = None;
                true
            }
        }
    }
}

#[cfg(test)]
glyph_slots!(6);

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::boxed::Box;
    use wp2_core::lvcmd::{self, Table};

    fn batch() -> Batch {
        Batch::with_buf(Box::leak(Box::new([0; BUF])))
    }

    fn ev(y: i16, x: u16) -> Event {
        Event { kind: LV, x: x as i16, y, ..Event::default() }
    }

    #[test]
    fn a_tap_is_a_press_and_a_click_on_the_same_object() {
        let mut t = Taps::new();
        assert_eq!(t.event(&ev(PRESSED, 5), 0), None);
        assert_eq!(t.event(&ev(CLICKED, 5), 0), Some(Obj(5)));
        // a click with no press of its own: left over from before
        assert_eq!(t.event(&ev(CLICKED, 5), 0), None);
        t.event(&ev(PRESSED, 5), 0);
        t.cancel();
        assert_eq!(t.event(&ev(CLICKED, 5), 0), None);
        t.event(&ev(PRESSED, 4), 0);
        assert_eq!(t.event(&ev(CLICKED, 5), 0), None);
    }

    #[test]
    fn the_finger_that_opened_the_app_does_nothing() {
        // the app starts after the menu's CLICKED: at most a lift of that finger reaches it, never its press
        let mut t = Taps::new();
        assert_eq!(t.event(&ev(CLICKED, 5), 0), None);
        t.event(&ev(PRESSED, 5), 0);
        assert_eq!(t.event(&ev(CLICKED, 5), 0), Some(Obj(5)));
    }

    #[test]
    fn a_press_right_after_a_cover_closes_does_nothing() {
        let mut t = Taps::new();
        // the confirm's check: the second tap of a double tap, aimed at it, lands on what was under it
        t.event(&ev(PRESSED, 9), 1000);
        assert_eq!(t.event(&ev(CLICKED, 9), 1000), Some(Obj(9)));
        t.screen_changed(1000);
        t.event(&ev(PRESSED, 3), 1000 + SETTLE_MS - 1);
        assert_eq!(t.event(&ev(CLICKED, 3), 1000 + SETTLE_MS + 50), None);
        // once settled, a tap counts
        t.event(&ev(PRESSED, 3), 1000 + SETTLE_MS);
        assert_eq!(t.event(&ev(CLICKED, 3), 1000 + SETTLE_MS + 50), Some(Obj(3)));
        // a press that began while the cover was up is dropped when it closes
        t.event(&ev(PRESSED, 4), 5000);
        t.screen_changed(5010);
        assert_eq!(t.event(&ev(CLICKED, 4), 5020), None);
        // across the clock's wrap
        t.screen_changed(u32::MAX - 10);
        assert!(!t.settled(5));
        assert!(t.settled(SETTLE_MS));
    }

    #[test]
    fn the_clock_writes_two_digits_each() {
        assert_eq!(&clock_text(4, 8), b"04:08");
        assert_eq!(&clock_text(23, 59), b"23:59");
    }

    #[test]
    fn readable_on_black_at_three_to_one() {
        // the stock accent, 5.65:1; the Watch 3 Pro's grey face color as the emulator shows it, 2.8:1
        assert!(readable(ACCENT));
        assert!(!readable(0x52AA));
        assert!(readable(WHITE));
        assert!(!readable(CARD));
        for (_, c) in cmf_wp2_app::accent::COLORS {
            assert!(readable(i32::from(c)));
        }
        assert_eq!(accent_text(ACCENT), ACCENT);
        assert_eq!(accent_text(0x52AA), WHITE);
    }

    #[test]
    fn darker_when_pressed() {
        // measured: the stock accent pressed reads #C5360F, 0xC9C2
        assert_eq!(pressed(ACCENT), 0xC9C2);
        assert_eq!(pressed(0), 0);
    }

    #[test]
    fn white_on_the_stock_accent() {
        assert_eq!(on_accent(ACCENT), WHITE);
        assert_eq!(on_accent(0xFFE0), BLACK); // yellow
        assert_eq!(on_accent(0x001F), WHITE); // blue
    }

    #[test]
    fn every_part_validates() {
        let mut f = batch();
        font(&mut f).unwrap();
        assert_eq!(lvcmd::validate(f.bytes(), &Table::new(), 0), Ok(()));
        let mut b = batch();
        stock::theme(&mut b).unwrap();
        let (page, _) = list(&mut b).unwrap();
        row(&mut b, page, "Automatic").unwrap();
        value_row(&mut b, page, "Brightness", "5").unwrap();
        switch_row(&mut b, page, "Always on", true).unwrap();
        action_row(&mut b, page, "Set done", ACCENT).unwrap();
        let n = b.bytes().len();
        std::println!("list batch: {n} B");
        assert_eq!(lvcmd::validate(b.bytes(), &Table::new(), 0b1111), Ok(()));
        let mut b = batch();
        let c = confirm(&mut b, "Clear this round?", ACCENT).unwrap();
        assert_eq!(lvcmd::validate(b.bytes(), &Table::new(), 0b1111), Ok(()));
        assert_ne!(c.no.obj, c.yes.obj);
        let mut b = batch();
        let l = layer(&mut b).unwrap();
        empty(&mut b, l, Glyph::Plus, "No sets yet").unwrap();
        pill(&mut b, l, Fill::Grey, Glyph::Confirm).unwrap();
        caption(&mut b, l, "Weight").unwrap();
        assert_eq!(lvcmd::validate(b.bytes(), &Table::new(), 0b1111), Ok(()));
    }

    #[test]
    fn the_digit_picker_validates_and_lines_up() {
        let mid: &'static mut dots::Pixels<{ pick_px(6, dots::PITCH) }> = Box::leak(Box::new(dots::Pixels::new()));
        let up: &'static mut dots::Pixels<{ neighbor_px(dots::SMALL) }> = Box::leak(Box::new(dots::Pixels::new()));
        let dn: &'static mut dots::Pixels<{ neighbor_px(dots::SMALL) }> = Box::leak(Box::new(dots::Pixels::new()));
        let (wm, ws) = (pick_w(6, dots::PITCH), neighbor_w(dots::SMALL));
        let mut b = batch();
        let l = layer(&mut b).unwrap();
        let mut d = Digits::new(&mut b, l, [&mut mid.0, &mut up.0, &mut dn.0], [wm, ws, ws]).unwrap();
        d.show(&mut b, "99.99", 1, dots::PITCH, dots::SMALL, ACCENT).unwrap();
        d.show(&mut b, "0", 0, dots::PITCH, dots::SMALL, ACCENT).unwrap();
        assert_eq!(lvcmd::validate(b.bytes(), &Table::new(), 0b1111), Ok(()));
        // "12.49": the tap at the screen's centre is on the point, the nearest digit is either side of it
        let w = dots::width("12.49", dots::PITCH);
        let left = SCREEN / 2 - w / 2;
        assert_eq!(Digits::column("12.49", dots::PITCH, left), Some(0));
        assert_eq!(Digits::column("12.49", dots::PITCH, left + w), Some(4));
        assert_eq!(Digits::column("12.49", dots::PITCH, left + 43 + 17), Some(1));
        assert_ne!(Digits::column("12.49", dots::PITCH, SCREEN / 2), Some(2));
    }

    #[test]
    fn big_text_and_live_validate() {
        let px: &'static mut dots::Pixels<{ dots::room(300 * 49) }> = Box::leak(Box::new(dots::Pixels::new()));
        let mut b = batch();
        let l = layer(&mut b).unwrap();
        big_text(&mut b, l, "Can I have water please", 400).unwrap();
        assert_eq!(lvcmd::validate(b.bytes(), &Table::new(), 0b1111), Ok(()));
        let mut b = batch();
        let mut live = Live::new(&mut b, "Hole 4", &mut px.0, 300).unwrap();
        live.show(&mut b, "5", WHITE).unwrap();
        b.knob(live.layer).unwrap();
        assert_eq!(lvcmd::validate(b.bytes(), &Table::new(), 0b1111), Ok(()));
    }

    #[test]
    fn an_empty_readout_hides_instead_of_failing() {
        let px: &'static mut dots::Pixels<{ dots::room(200 * 49) }> = Box::leak(Box::new(dots::Pixels::new()));
        let mut b = batch();
        let l = layer(&mut b).unwrap();
        let mut r = Readout::new(&mut b, l, &mut px.0, 200).unwrap();
        r.show(&mut b, "", dots::PITCH, WHITE, None).unwrap();
        r.show(&mut b, "45", dots::PITCH, WHITE, None).unwrap();
        assert_eq!(lvcmd::validate(b.bytes(), &Table::new(), 0b1111), Ok(()));
    }
}
