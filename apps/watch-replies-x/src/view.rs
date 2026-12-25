//! The screens, built from `cmf-look`'s stock components: a titled list with value, action and plain rows, a
//! switch, notes, a delete row and the confirm sheet. No canvas and no font of the app's own.

use crate::model::{Model, Msg, Screen, HIST_MAX, QUICK_N};
use cmf_look::{self as look, Batch, LvError, Obj, ROOT};
use cmf_wp2_app::lv::BUF;

/// Bytes kept free in a batch for the next component (a row takes 200 to 500 bytes).
const ROOM: usize = 560;
/// Most bytes of a message in one note row (a label takes at most 128).
const NOTE_BYTES: usize = 116;
/// Targets on a screen (the longest is the main screen: message, six quick replies, History, Settings).
const TARGETS: usize = 12;
/// What a message that has no letters the watch can show reads as.
const NO_TEXT: &str = "(text in another language)";

/// What a tap on a screen object does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Quick(usize),
    Latest,
    History,
    Settings,
    Hist(usize),
    Vibrate,
    Clear,
    Back,
}

/// The screen on the panel and what its tappable objects do.
pub struct View {
    pub root: Obj,
    pub list: Obj,
    targets: [(Obj, Hit); TARGETS],
    n: usize,
}

impl View {
    fn new(root: Obj) -> View {
        View { root, list: root, targets: [(ROOT, Hit::Back); TARGETS], n: 0 }
    }

    fn add(&mut self, o: Obj, h: Hit) {
        if self.n < TARGETS {
            self.targets[self.n] = (o, h);
            self.n += 1;
        }
    }

    pub fn hit(&self, o: Obj) -> Option<Hit> {
        self.targets[..self.n].iter().find(|(obj, _)| *obj == o).map(|(_, h)| *h)
    }
}

/// A short string on the stack (no heap in the watch app).
struct Line<const N: usize> {
    b: [u8; N],
    n: usize,
}

impl<const N: usize> Line<N> {
    fn new() -> Line<N> {
        Line { b: [0; N], n: 0 }
    }

    fn push(&mut self, s: &str) {
        for ch in s.chars() {
            let mut tmp = [0u8; 4];
            let t = ch.encode_utf8(&mut tmp).as_bytes();
            if self.n + t.len() > N {
                break;
            }
            self.b[self.n..self.n + t.len()].copy_from_slice(t);
            self.n += t.len();
        }
    }

    /// Pushes at most `max` bytes of `s`, ending in "..." when it was cut.
    fn push_short(&mut self, s: &str, max: usize) {
        let mut used = 0usize;
        let mut cut = false;
        for ch in s.chars() {
            let len = ch.len_utf8();
            if used + len > max {
                cut = true;
                break;
            }
            let mut tmp = [0u8; 4];
            let t = ch.encode_utf8(&mut tmp).as_bytes();
            if self.n + t.len() > N {
                cut = true;
                break;
            }
            self.b[self.n..self.n + t.len()].copy_from_slice(t);
            self.n += t.len();
            used += len;
        }
        if cut {
            self.push("...");
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.b[..self.n]).unwrap_or("")
    }
}

/// Submits the batch first when the next component would not fit.
fn ensure(b: &mut Batch, flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>) -> Result<(), LvError> {
    if b.bytes().len() + ROOM > BUF {
        flush(b)?;
    }
    Ok(())
}

fn body(text: &str) -> &str {
    if crate::model::has_word(text) { text } else { NO_TEXT }
}

fn from_of(m: &Msg, out: &mut Line<80>) {
    let app = if m.app().is_empty() { "sms" } else { m.app() };
    let sender = if m.sender().is_empty() { "?" } else { m.sender() };
    out.push_short(app, 23);
    out.push(" - ");
    out.push_short(sender, 40);
}

fn preview(text: &str, out: &mut Line<56>) {
    out.push_short(body(text), 40);
}

/// Builds the screen `m.screen` from `m`; `flush` submits a full batch (the device passes `Batch::submit`, the
/// tests pass the loader's checker).
pub fn build(
    b: &mut Batch,
    flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>,
    m: &Model,
    accent: i32,
) -> Result<View, LvError> {
    let (title, color) = match m.screen {
        Screen::Home => ("Watch Replies X", accent),
        Screen::Message => ("Message", look::WHITE),
        Screen::History => ("History", look::WHITE),
        Screen::Settings => ("Settings", look::WHITE),
    };
    let (page, _bar) = look::titled_list(b, title, color)?;
    let mut v = View::new(page);
    match m.screen {
        Screen::Home => home(b, flush, m, accent, &mut v)?,
        Screen::Message => message(b, flush, m, accent, &mut v)?,
        Screen::History => history(b, flush, m, &mut v)?,
        Screen::Settings => settings(b, flush, m, accent, &mut v)?,
    }
    flush(b)?;
    Ok(v)
}

fn quick_rows(
    b: &mut Batch,
    flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>,
    m: &Model,
    accent: i32,
    v: &mut View,
) -> Result<(), LvError> {
    for i in 0..QUICK_N {
        let text = m.quick_text(i);
        if text.is_empty() {
            continue;
        }
        ensure(b, flush)?;
        if i == 0 {
            let (c, _) = look::action_row(b, v.list, text, accent)?;
            v.add(c, Hit::Quick(0));
        } else {
            let (c, _) = look::row(b, v.list, text)?;
            v.add(c, Hit::Quick(i));
        }
    }
    Ok(())
}

fn home(
    b: &mut Batch,
    flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>,
    m: &Model,
    accent: i32,
    v: &mut View,
) -> Result<(), LvError> {
    ensure(b, flush)?;
    look::fact(b, v.list, "Phone", if m.connected { "Connected" } else { "Offline" })?;
    if m.has_msg {
        ensure(b, flush)?;
        let mut from = Line::<80>::new();
        from_of(&m.cur, &mut from);
        let mut pv = Line::<56>::new();
        preview(m.cur.text(), &mut pv);
        let (c, _, _) = look::value_row(b, v.list, from.as_str(), pv.as_str())?;
        v.add(c, Hit::Latest);
        quick_rows(b, flush, m, accent, v)?;
    } else {
        ensure(b, flush)?;
        look::note(b, v.list, "No messages yet. Start the Watch Replies X phone app to get notifications here.")?;
    }
    if m.has_msg || m.hist_n > 0 {
        ensure(b, flush)?;
        let (c, _) = look::row(b, v.list, "History")?;
        v.add(c, Hit::History);
    }
    ensure(b, flush)?;
    let (c, _) = look::row(b, v.list, "Settings")?;
    v.add(c, Hit::Settings);
    Ok(())
}

/// The message text in note rows of at most [`NOTE_BYTES`], cut at spaces where there is one.
fn notes(
    b: &mut Batch,
    flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>,
    list: Obj,
    text: &str,
) -> Result<(), LvError> {
    let mut rest = text;
    let mut any = false;
    while !rest.is_empty() {
        let mut end = rest.len().min(NOTE_BYTES);
        while end > 0 && !rest.is_char_boundary(end) {
            end -= 1;
        }
        if end == 0 {
            break;
        }
        if end < rest.len() {
            if let Some(sp) = rest[..end].rfind(' ') {
                if sp >= 32 {
                    end = sp;
                }
            }
        }
        let chunk = rest[..end].trim();
        let chunk = if chunk.is_empty() { &rest[..end] } else { chunk };
        ensure(b, flush)?;
        look::note(b, list, chunk)?;
        any = true;
        rest = rest[end..].trim_start();
    }
    if !any {
        ensure(b, flush)?;
        look::note(b, list, "-")?;
    }
    Ok(())
}

fn message(
    b: &mut Batch,
    flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>,
    m: &Model,
    accent: i32,
    v: &mut View,
) -> Result<(), LvError> {
    let mut from = Line::<80>::new();
    from_of(&m.cur, &mut from);
    ensure(b, flush)?;
    let (_, _, _) = look::value_row(b, v.list, "From", from.as_str())?;
    notes(b, flush, v.list, body(m.cur.text()))?;
    quick_rows(b, flush, m, accent, v)?;
    if m.last_reply != 0 {
        let status = match m.last_reply {
            1 => "Sent",
            2 => "Not sent",
            _ => "Sending...",
        };
        ensure(b, flush)?;
        look::fact(b, v.list, "Last reply", status)?;
    }
    ensure(b, flush)?;
    let (c, _) = look::button_row(b, v.list, "Back")?;
    v.add(c, Hit::Back);
    Ok(())
}

fn history(
    b: &mut Batch,
    flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>,
    m: &Model,
    v: &mut View,
) -> Result<(), LvError> {
    if m.hist_n == 0 {
        ensure(b, flush)?;
        look::note(b, v.list, "No messages yet.")?;
    }
    for back in 0..(m.hist_n as usize).min(HIST_MAX) {
        let Some(msg) = m.hist_get(back) else { break };
        let mut from = Line::<80>::new();
        from_of(msg, &mut from);
        let mut pv = Line::<56>::new();
        preview(msg.text(), &mut pv);
        ensure(b, flush)?;
        let (c, _, _) = look::value_row(b, v.list, from.as_str(), pv.as_str())?;
        v.add(c, Hit::Hist(back));
    }
    ensure(b, flush)?;
    let (c, _) = look::button_row(b, v.list, "Back")?;
    v.add(c, Hit::Back);
    Ok(())
}

fn settings(
    b: &mut Batch,
    flush: &mut dyn FnMut(&mut Batch) -> Result<(), LvError>,
    m: &Model,
    accent: i32,
    v: &mut View,
) -> Result<(), LvError> {
    ensure(b, flush)?;
    let (c, _, _) = look::switch_row(b, v.list, "Vibrate", m.vib)?;
    v.add(c, Hit::Vibrate);
    ensure(b, flush)?;
    look::fact(b, v.list, "Phone", if m.connected { "Connected" } else { "Offline" })?;
    ensure(b, flush)?;
    look::note(b, v.list, "Quick replies, language and watch app updates are set in the phone app.")?;
    ensure(b, flush)?;
    look::note(b, v.list, "Messages in Latin or Cyrillic letters show as written. The phone transliterates other languages.")?;
    if m.hist_n > 0 {
        ensure(b, flush)?;
        let c = look::delete_row(b, v.list, "Clear history", "The messages in this app", accent)?;
        v.add(c, Hit::Clear);
    }
    ensure(b, flush)?;
    let (c, _) = look::button_row(b, v.list, "Back")?;
    v.add(c, Hit::Back);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmf_wp2_app::lv::{Batch, BUF};
    use wp2_core::lvcmd::{self, Table};

    fn demo() -> Model {
        let mut m = Model::new();
        for f in [
            "Q|en|0|OK".as_bytes(),
            "Q|en|1|Call you".as_bytes(),
            "M|1|0|1|SMS|Ali|Hello from the watch test, a message long enough to wrap over more than one note row in the message screen.".as_bytes(),
            "M|2|0|1|Telegram|Sara|A second message, Привет.".as_bytes(),
        ] {
            m.on_frame(f);
        }
        m.connected = true;
        m
    }

    /// Every batch the screens send, against the loader's own checker (all four fonts of the kit open).
    #[test]
    fn every_batch_passes_the_loaders_checker() {
        let mut b = Batch::with_buf(Box::leak(Box::new([0u8; BUF])));
        let mut t = Table::new();
        let mut flush = |b: &mut Batch| -> Result<(), LvError> {
            if !b.bytes().is_empty() {
                assert_eq!(lvcmd::validate(b.bytes(), &t, 0b1111), Ok(()));
                for r in lvcmd::records(b.bytes()) {
                    lvcmd::apply(&mut t, &r.unwrap());
                }
            }
            b.clear();
            Ok(())
        };
        look::font(&mut b).unwrap();
        flush(&mut b).unwrap();
        let mut m = demo();
        for screen in [Screen::Home, Screen::Message, Screen::History, Screen::Settings] {
            m.screen = screen;
            let v = build(&mut b, &mut flush, &m, look::ACCENT).unwrap();
            flush(&mut b).unwrap();
            if screen == Screen::Home {
                assert_eq!(v.n, 1 + QUICK_N + 2);
            }
            if screen == Screen::History {
                assert_eq!(v.hit(v.targets[0].0), Some(Hit::Hist(0)));
            }
            b.del(v.root).unwrap();
            flush(&mut b).unwrap();
        }
        // the empty state and the confirm sheet
        let empty = Model::new();
        let v = build(&mut b, &mut flush, &empty, look::ACCENT).unwrap();
        flush(&mut b).unwrap();
        b.del(v.root).unwrap();
        flush(&mut b).unwrap();
        let c = look::confirm(&mut b, "Clear history?", look::ACCENT).unwrap();
        flush(&mut b).unwrap();
        b.del(c.root).unwrap();
        flush(&mut b).unwrap();
    }
}
