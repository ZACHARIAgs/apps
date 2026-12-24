//! The rest of the components `docs/components.md` lists: titles, rows with an icon, delete and back rows, facts and
//! notes, and the controls that carry a value (slider, progress, ring, roller), each in the look of
//! `docs/ui-style.md`.

use super::*;

/// Side of a row's icon, and where it sits; the row's text starts at [`ICON_TEXT_X`].
pub const ROW_ICON: i32 = 44;
pub const ICON_X: i32 = 34;
pub const ICON_TEXT_X: i32 = 98;
/// Height of a [`button_row`].
pub const BUTTON_H: i32 = 88;
/// Height of a [`slider_row`].
pub const SLIDER_H: i32 = 192;

/// A [`list`] with a title above its cards: pass the accent on the app's first screen, [`WHITE`] on a sub-page.
/// Returns (list, bar), as `list`.
pub fn titled_list(b: &mut Batch, text: &str, color: i32) -> Result<(Obj, Obj), LvError> {
    let (page, bar) = list(b)?;
    b.style(page, Prop::PadTop, 0, stock::TITLE_Y)?;
    let t = label(b, page, text, color)?;
    b.size(t, CARD_W, LINE_H)?;
    b.long_mode(t, LongMode::Dot)?;
    b.style(t, Prop::TextAlign, 0, 2)?;
    Ok((page, bar))
}

/// Hides a screen's `root` with its scroll `bar`, or shows it again and gives it the crown: the way to a sub-page
/// and back. Leaving a sub-page for good is `b.del(root)`, which takes the bar with it.
pub fn show(b: &mut Batch, (root, bar): (Obj, Obj), on: bool) -> Result<(), LvError> {
    for o in [root, bar] {
        if on { b.flags(o, &[], &[Flag::Hidden])? } else { b.flags(o, &[Flag::Hidden], &[])? }
    }
    if on { b.knob(root) } else { Ok(()) }
}

/// A two-line card with an icon on the left: `icon` is [`ROW_ICON`] square, drawn on [`CARD`]'s color (a
/// `bitmaps/name.png`, SDK `docs/bitmap-assets.md`). At most 8 images live at once, kit buttons' glyphs included.
/// Returns (card, name, value).
pub fn icon_row(
    b: &mut Batch,
    parent: Obj,
    icon: &'static [u16],
    name: &str,
    value: &str,
) -> Result<(Obj, Obj, Obj), LvError> {
    let c = card(b, parent)?;
    let img = b.image(c)?;
    b.set_image(img, icon, ROW_ICON as u16, ROW_ICON as u16)?;
    b.align(img, Align::LeftMid, ICON_X as i16, 0)?;
    let (n, v) = two_lines(b, c, ICON_TEXT_X, name, value, WHITE)?;
    Ok((c, n, v))
}

/// A card that deletes or resets something: its name in the accent, never a filled card; `value` says what goes.
/// Its tap opens a [`confirm`]. Returns the card.
pub fn delete_row(b: &mut Batch, parent: Obj, name: &str, value: &str, accent: i32) -> Result<Obj, LvError> {
    let c = card(b, parent)?;
    two_lines(b, c, TEXT_X, name, value, accent_text(accent))?;
    Ok(c)
}

/// A lower card with a centred name, for Back, Cancel or More at the end of a list. Returns (card, name).
pub fn button_row(b: &mut Batch, parent: Obj, name: &str) -> Result<(Obj, Obj), LvError> {
    let c = card(b, parent)?;
    b.size(c, CARD_W, BUTTON_H)?;
    b.style(c, Prop::Radius, 0, BUTTON_H / 2)?;
    let n = label(b, c, name, WHITE)?;
    b.align(n, Align::Center, 0, 0)?;
    Ok((c, n))
}

/// A transparent block of a list for what can't be tapped.
fn plain(b: &mut Batch, parent: Obj, h: i32) -> Result<Obj, LvError> {
    let o = b.create(Class::Obj, parent)?;
    b.size(o, CARD_W, h)?;
    clear_pads(b, o)?;
    b.style(o, Prop::BgOpa, 0, 0)?;
    b.flags(o, &[], &[Flag::Clickable, Flag::Scrollable])?;
    Ok(o)
}

/// Something to read, not to tap: no card behind it. Returns the value's label.
pub fn fact(b: &mut Batch, parent: Obj, name: &str, value: &str) -> Result<Obj, LvError> {
    let o = plain(b, parent, CARD_H)?;
    Ok(two_lines(b, o, TEXT_X, name, value, WHITE)?.1)
}

/// An explanation in full sentences, grey, wrapped, as high as its text. At most 128 bytes.
pub fn note(b: &mut Batch, parent: Obj, text: &str) -> Result<Obj, LvError> {
    let o = plain(b, parent, CONTENT)?;
    let l = label(b, o, text, GREY)?;
    b.size(l, CARD_W - 2 * TEXT_X, CONTENT)?;
    b.style(l, Prop::TextFont, 0, NOTE_FONT as i32)?;
    b.align(l, Align::TopLeft, TEXT_X as i16, 0)?;
    Ok(l)
}

/// The new value when `e` says the user changed `o` (a slider's value, a roller's row).
pub fn changed(e: &Event, o: Obj) -> Option<i32> {
    (e.kind == LV && e.x as u16 == o.0 && e.y == VALUE_CHANGED).then_some(i32::from(e.delta))
}

const VALUE_CHANGED: i16 = 28;

/// The track of a slider, a progress bar and a ring.
fn track(b: &mut Batch, o: Obj, accent: i32) -> Result<(), LvError> {
    for (part, color) in [(0, TRACK), (stock::INDICATOR, accent)] {
        b.style(o, Prop::BgColor, part, color)?;
        b.style(o, Prop::BgOpa, part, 255)?;
        b.style(o, Prop::Radius, part, stock::CIRCLE)?;
    }
    Ok(())
}

/// A card with a slider for a value set by feel (volume, brightness), `min..=max`. Read it with [`changed`] and
/// write the number into the value's label. Returns (value, slider).
pub fn slider_row(
    b: &mut Batch,
    parent: Obj,
    name: &str,
    text: &str,
    (min, max, value): (i32, i32, i32),
    accent: i32,
) -> Result<(Obj, Obj), LvError> {
    let c = card(b, parent)?;
    b.size(c, CARD_W, SLIDER_H)?;
    // the card itself does nothing: only its slider is touched
    b.style(c, Prop::BgColor, stock::PRESSED, CARD)?;
    let (_, v) = two_lines(b, c, TEXT_X + 8, name, text, WHITE)?;
    let s = b.create(Class::Slider, c)?;
    b.size(s, CARD_W - 2 * (TEXT_X + 14), 16)?;
    b.align(s, Align::BottomMid, 0, -26)?;
    b.range(s, min, max)?;
    b.value(s, value, false)?;
    track(b, s, accent)?;
    b.style(s, Prop::BgColor, stock::KNOB, WHITE)?;
    b.style(s, Prop::BgOpa, stock::KNOB, 255)?;
    b.style(s, Prop::Radius, stock::KNOB, stock::CIRCLE)?;
    b.events(s, &[Ev::ValueChanged])?;
    Ok((v, s))
}

/// A progress bar, 0..=100, `w` px wide. Move it with `b.value(bar, percent, true)`.
pub fn progress(b: &mut Batch, parent: Obj, w: i32, percent: i32, accent: i32) -> Result<Obj, LvError> {
    let o = b.create(Class::Bar, parent)?;
    b.size(o, w, 12)?;
    track(b, o, accent)?;
    b.value(o, percent, false)?;
    Ok(o)
}

/// A ring from 12 o'clock, 0..=100, `side` px across and `width` px thick. Move it with `b.value(ring, percent,
/// false)`. It takes no touches.
pub fn ring(b: &mut Batch, parent: Obj, side: i32, width: i32, percent: i32, accent: i32) -> Result<Obj, LvError> {
    let o = b.create(Class::Arc, parent)?;
    b.size(o, side, side)?;
    b.angles(o, 0, 360, 270)?;
    stock::arc(b, o, width)?;
    b.style(o, Prop::ArcColor, 0, TRACK)?;
    b.style(o, Prop::ArcColor, stock::INDICATOR, accent)?;
    b.value(o, percent, false)?;
    b.flags(o, &[], &[Flag::Clickable])?;
    Ok(o)
}

/// A roller of `options` (one per line, 240 bytes at most), row `at` selected, for a [`layer`]: hours and minutes,
/// or a short list of words. Never infinite: those draw at 4-6 fps (SDK `docs/app-guide.md`). Read it with
/// [`changed`]. It takes the crown when made; of two, give it to one with `b.knob`.
pub fn roller(b: &mut Batch, parent: Obj, w: i32, options: &str, at: i32, accent: i32) -> Result<Obj, LvError> {
    let r = b.create(Class::Roller, parent)?;
    b.options(r, options, false)?;
    b.size(r, w, 250)?;
    b.value(r, at, false)?;
    for (p, v) in [
        (Prop::BgOpa, 0),
        (Prop::BorderWidth, 0),
        (Prop::TextColor, GREY),
        (Prop::TextLineSpace, 28),
        (Prop::TextAlign, 2),
    ] {
        b.style(r, p, 0, v)?;
    }
    b.style(r, Prop::BgOpa, stock::SELECTED, 0)?;
    b.style(r, Prop::TextColor, stock::SELECTED, accent_text(accent))?;
    b.style(r, Prop::TextFont, stock::SELECTED, BIG_FONT as i32)?;
    b.events(r, &[Ev::ValueChanged])?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::boxed::Box;
    use wp2_core::lvcmd::{self, Table};

    static ICON: [u16; (ROW_ICON * ROW_ICON) as usize] = [0; (ROW_ICON * ROW_ICON) as usize];

    /// Each component in a batch of its own on a list and on a layer, against the loader's checker, objects kept.
    #[test]
    fn every_component_passes_the_loaders_checker() {
        let mut b = Batch::with_buf(Box::leak(Box::new([0; BUF])));
        let mut t = Table::new();
        let mut submit = |b: &mut Batch, what: &str| {
            std::println!("{what}: {} B", b.bytes().len());
            assert_eq!(lvcmd::validate(b.bytes(), &t, 0b1111), Ok(()), "{what}");
            for r in lvcmd::records(b.bytes()) {
                lvcmd::apply(&mut t, &r.unwrap());
            }
            b.clear();
        };
        let page = titled_list(&mut b, "Title", ACCENT).unwrap();
        submit(&mut b, "titled_list");
        let l = page.0;
        icon_row(&mut b, l, &ICON, "Apps", "239 KiB").unwrap();
        submit(&mut b, "icon_row");
        delete_row(&mut b, l, "Delete", "The app and its data", ACCENT).unwrap();
        submit(&mut b, "delete_row");
        button_row(&mut b, l, "Back").unwrap();
        submit(&mut b, "button_row");
        fact(&mut b, l, "Version", "1.2.0").unwrap();
        submit(&mut b, "fact");
        note(&mut b, l, "Open FMC Companion on your phone to allow this.").unwrap();
        submit(&mut b, "note");
        let (_, s) = slider_row(&mut b, l, "Volume", "40", (0, 100, 40), ACCENT).unwrap();
        submit(&mut b, "slider_row");
        show(&mut b, page, false).unwrap();
        submit(&mut b, "hide");
        let layer = layer(&mut b).unwrap();
        progress(&mut b, layer, 300, 40, ACCENT).unwrap();
        ring(&mut b, layer, 300, 14, 40, ACCENT).unwrap();
        roller(&mut b, layer, 120, "00\n15\n30\n45", 2, ACCENT).unwrap();
        submit(&mut b, "layer, progress, ring, roller");
        show(&mut b, page, true).unwrap();
        submit(&mut b, "show");

        let e = Event { kind: LV, x: s.0 as i16, y: VALUE_CHANGED, delta: 55, ..Event::default() };
        assert_eq!(changed(&e, s), Some(55));
        assert_eq!(changed(&e, l), None);
    }
}
