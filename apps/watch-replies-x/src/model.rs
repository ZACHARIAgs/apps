//! App state and the phone frames, without the screen: tested on the computer.

use crate::proto::{self, Frame};

pub const QUICK_N: usize = 6;
pub const HIST_MAX: usize = 6;
pub const TEXT_MAX: usize = 640;
pub const APP_MAX: usize = 24;
pub const SENDER_MAX: usize = 48;
/// Longest quick reply kept (the phone cuts them at 44 UTF-8 bytes).
pub const QUICK_TEXT_MAX: usize = 44;
/// Quick replies shown until the phone sends its own.
pub const QUICK_DEFAULT: [&str; QUICK_N] = ["OK", "Coming", "Call you", "Yes", "No", "Thanks"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Home,
    Message,
    History,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    /// A complete message arrived; `fresh` is true for a new one (not the first since the app opened, not a re-send).
    NewMessage(bool),
    Quick,
    Sent(bool),
    Vib,
    None,
}

/// One message: app name, sender and text in the characters the watch's stock font has.
#[derive(Clone, Copy)]
pub struct Msg {
    text: [u8; TEXT_MAX],
    tlen: u16,
    app: [u8; APP_MAX],
    alen: u8,
    sender: [u8; SENDER_MAX],
    slen: u8,
    pub id: u8,
}

impl Msg {
    pub const EMPTY: Msg = Msg {
        text: [0; TEXT_MAX],
        tlen: 0,
        app: [0; APP_MAX],
        alen: 0,
        sender: [0; SENDER_MAX],
        slen: 0,
        id: 0,
    };

    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.text[..self.tlen as usize]).unwrap_or("")
    }

    pub fn app(&self) -> &str {
        core::str::from_utf8(&self.app[..self.alen as usize]).unwrap_or("")
    }

    pub fn sender(&self) -> &str {
        core::str::from_utf8(&self.sender[..self.slen as usize]).unwrap_or("")
    }
}

/// True when `s` has a letter or digit the watch's font shows (ASCII or Cyrillic), not only `?` and punctuation.
pub fn has_word(s: &str) -> bool {
    s.bytes().any(|b| b.is_ascii_alphanumeric() || b >= 0x80)
}

/// Copies `src` into `dst` keeping only what the watch's stock font can show: printable ASCII and Cyrillic letters.
/// Spaces, newlines and tabs become one space, a run of other characters (Persian, Chinese, emoji and so on) becomes
/// one `?`. Returns the number of bytes written.
pub fn clean(src: &[u8], dst: &mut [u8]) -> usize {
    let mut i = 0usize;
    let mut n = 0usize;
    let mut space = true;
    let mut question = false;
    while i < src.len() {
        let c = src[i];
        if c == b' ' || c == b'\n' || c == b'\r' || c == b'\t' {
            if !space && n < dst.len() {
                dst[n] = b' ';
                n += 1;
            }
            space = true;
            question = false;
            i += 1;
            continue;
        }
        if (0x21..=0x7E).contains(&c) {
            if n >= dst.len() {
                break;
            }
            dst[n] = c;
            n += 1;
            space = false;
            question = c == b'?';
            i += 1;
            continue;
        }
        // Cyrillic letters are two UTF-8 bytes starting D0 or D1
        if (c == 0xD0 || c == 0xD1) && i + 1 < src.len() && (0x80..=0xBF).contains(&src[i + 1]) {
            if n + 2 > dst.len() {
                break;
            }
            dst[n] = c;
            dst[n + 1] = src[i + 1];
            n += 2;
            space = false;
            question = false;
            i += 2;
            continue;
        }
        // a character the font lacks: skip its UTF-8 bytes and mark it once
        let len = if c < 0x80 {
            1
        } else if c < 0xE0 {
            2
        } else if c < 0xF0 {
            3
        } else {
            4
        };
        i = (i + len).min(src.len());
        if !question && n < dst.len() {
            dst[n] = b'?';
            n += 1;
            space = false;
            question = true;
        }
    }
    while n > 0 && dst[n - 1] == b' ' {
        n -= 1;
    }
    n
}

pub struct Model {
    pub cur: Msg,
    pub has_msg: bool,
    /// Quick replies of the phone, one slot per index (len 0 = the built-in English one).
    pub quick: [[u8; QUICK_TEXT_MAX]; QUICK_N],
    pub qlen: [u8; QUICK_N],
    pub vib: bool,
    pub hist: [Msg; HIST_MAX],
    pub hist_n: u8,
    pub hist_next: u8,
    /// 0 nothing sent for this message, 1 sent, 2 not sent, 3 sending.
    pub last_reply: u8,
    pub connected: bool,
    pub screen: Screen,
    rx: [u8; TEXT_MAX],
    rx_len: u16,
    rx_id: u8,
    rx_total: u8,
    rx_have: u8,
    rx_app: [u8; APP_MAX],
    rx_alen: u8,
    rx_sender: [u8; SENDER_MAX],
    rx_slen: u8,
}

impl Model {
    pub const EMPTY: Model = Model {
        cur: Msg::EMPTY,
        has_msg: false,
        quick: [[0; QUICK_TEXT_MAX]; QUICK_N],
        qlen: [0; QUICK_N],
        vib: true,
        hist: [Msg::EMPTY; HIST_MAX],
        hist_n: 0,
        hist_next: 0,
        last_reply: 0,
        connected: false,
        screen: Screen::Home,
        rx: [0; TEXT_MAX],
        rx_len: 0,
        rx_id: 0,
        rx_total: 0,
        rx_have: 0,
        rx_app: [0; APP_MAX],
        rx_alen: 0,
        rx_sender: [0; SENDER_MAX],
        rx_slen: 0,
    };

    pub const fn new() -> Model {
        Model::EMPTY
    }

    /// The text of quick reply `i`: the phone's when the watch can show it, else the built-in English one.
    pub fn quick_text(&self, i: usize) -> &str {
        if i >= QUICK_N {
            return "";
        }
        if self.qlen[i] > 0 {
            if let Ok(s) = core::str::from_utf8(&self.quick[i][..self.qlen[i] as usize]) {
                if has_word(s) {
                    return s;
                }
            }
        }
        QUICK_DEFAULT[i]
    }

    /// Takes one phone frame; returns what changed.
    pub fn on_frame(&mut self, msg: &[u8]) -> Change {
        match proto::parse(msg) {
            Frame::Pong | Frame::Lang { .. } | Frame::Unknown => Change::None,
            Frame::Set { vib } => {
                if self.vib == vib {
                    Change::None
                } else {
                    self.vib = vib;
                    Change::Vib
                }
            }
            Frame::Sent { id, ok } => {
                if self.has_msg && id == self.cur.id {
                    self.last_reply = if ok { 1 } else { 2 };
                }
                Change::Sent(ok)
            }
            Frame::Quick { idx, text } => {
                let slot = idx as usize;
                if slot >= QUICK_N {
                    return Change::None;
                }
                let n = clean(text, &mut self.quick[slot]);
                let ok = core::str::from_utf8(&self.quick[slot][..n]).is_ok_and(has_word);
                self.qlen[slot] = if ok { n as u8 } else { 0 };
                Change::Quick
            }
            Frame::Msg { id, idx, total, app, sender, chunk } => self.chunk(id, idx, total, app, sender, chunk),
        }
    }

    /// Adds one `M|` chunk to the reassembly buffer; the message is ready when the last chunk is in.
    fn chunk(&mut self, id: u8, idx: u8, total: u8, app: &[u8], sender: &[u8], data: &[u8]) -> Change {
        if total == 0 || total > proto::MSG_CHUNKS_MAX || idx >= total {
            return Change::None;
        }
        if idx == 0 {
            self.rx_id = id;
            self.rx_total = total;
            self.rx_have = 0;
            self.rx_len = 0;
            self.rx_alen = clean(app, &mut self.rx_app) as u8;
            self.rx_slen = clean(sender, &mut self.rx_sender) as u8;
        } else if self.rx_have == 0 || id != self.rx_id || total != self.rx_total || idx != self.rx_have {
            return Change::None;
        }
        let room = TEXT_MAX - self.rx_len as usize;
        let take = data.len().min(room);
        let at = self.rx_len as usize;
        self.rx[at..at + take].copy_from_slice(&data[..take]);
        self.rx_len += take as u16;
        self.rx_have += 1;
        if self.rx_have < self.rx_total {
            return Change::None;
        }
        let mut m = Msg::EMPTY;
        m.id = id;
        m.alen = self.rx_alen;
        m.app = self.rx_app;
        m.slen = self.rx_slen;
        m.sender = self.rx_sender;
        m.tlen = clean(&self.rx[..self.rx_len as usize], &mut m.text) as u16;
        self.rx_have = 0;
        self.cur = m;
        self.has_msg = true;
        self.last_reply = 0;
        let had = self.hist_n > 0;
        let new = self.push_hist(m);
        Change::NewMessage(new && had)
    }

    /// Adds a message to the history (newest last); false for a re-send of the newest one.
    fn push_hist(&mut self, m: Msg) -> bool {
        if self.hist_n > 0 {
            let last = (self.hist_next as usize + HIST_MAX - 1) % HIST_MAX;
            let h = &self.hist[last];
            if h.id == m.id
                && h.tlen == m.tlen
                && h.alen == m.alen
                && h.slen == m.slen
                && h.text[..h.tlen as usize] == m.text[..m.tlen as usize]
                && h.app[..h.alen as usize] == m.app[..m.alen as usize]
                && h.sender[..h.slen as usize] == m.sender[..m.slen as usize]
            {
                return false;
            }
        }
        let slot = (self.hist_next as usize) % HIST_MAX;
        self.hist[slot] = m;
        self.hist_next = ((slot + 1) % HIST_MAX) as u8;
        if (self.hist_n as usize) < HIST_MAX {
            self.hist_n += 1;
        }
        true
    }

    /// The message `back` steps before the newest (0 = newest).
    pub fn hist_get(&self, back: usize) -> Option<&Msg> {
        if back >= self.hist_n as usize {
            return None;
        }
        let i = (self.hist_next as usize + HIST_MAX - 1 - back) % HIST_MAX;
        Some(&self.hist[i])
    }

    /// Opens a history message as the current one; true when there was one.
    pub fn open_hist(&mut self, back: usize) -> bool {
        let Some(m) = self.hist_get(back).copied() else {
            return false;
        };
        self.cur = m;
        self.has_msg = true;
        self.last_reply = 0;
        self.screen = Screen::Message;
        true
    }

    pub fn clear_history(&mut self) {
        self.hist_n = 0;
        self.hist_next = 0;
    }

    /// Saved bytes: `R X 4` and the vibration switch.
    pub fn save(&self) -> [u8; 4] {
        [b'R', b'X', b'4', self.vib as u8]
    }

    /// Reads saved bytes. Data from an older version (or junk) is ignored, so the defaults stay.
    pub fn load(&mut self, bytes: &[u8]) {
        if bytes.len() >= 4 && &bytes[..3] == b"RX4" {
            self.vib = bytes[3] != 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean_str(s: &str) -> String {
        let mut b = [0u8; 128];
        let n = clean(s.as_bytes(), &mut b);
        String::from_utf8(b[..n].to_vec()).unwrap()
    }

    #[test]
    fn clean_keeps_ascii_and_cyrillic_and_marks_the_rest() {
        assert_eq!(clean_str("Hello, world!"), "Hello, world!");
        assert_eq!(clean_str("Привет, мир"), "Привет, мир");
        assert_eq!(clean_str("سلام علی"), "? ?");
        assert_eq!(clean_str("你好世界"), "?");
        assert_eq!(clean_str("  a \n\t b  "), "a b");
        assert_eq!(clean_str("a👍b"), "a?b");
        assert_eq!(clean_str("?"), "?");
        assert!(!has_word("? ?"));
        assert!(has_word("OK"));
        assert!(has_word("Привет"));
    }

    #[test]
    fn builds_messages_quick_replies_and_history() {
        let mut m = Model::new();
        assert_eq!(m.quick_text(0), "OK");
        assert_eq!(m.on_frame("Q|en|0|On my way".as_bytes()), Change::Quick);
        assert_eq!(m.quick_text(0), "On my way");
        assert_eq!(m.on_frame("Q|fa|1|باشه".as_bytes()), Change::Quick);
        assert_eq!(m.quick_text(1), "Coming");

        assert_eq!(m.on_frame("M|7|0|2|Telegram|Ali|Hel".as_bytes()), Change::None);
        assert_eq!(m.on_frame("M|7|1|2|lo".as_bytes()), Change::NewMessage(false));
        assert!(m.has_msg);
        assert_eq!(m.cur.text(), "Hello");
        assert_eq!(m.cur.app(), "Telegram");
        assert_eq!(m.cur.sender(), "Ali");
        assert_eq!(m.hist_n, 1);

        // a re-send of the newest message is not added again and is not fresh
        assert_eq!(m.on_frame("M|7|0|1|Telegram|Ali|Hello".as_bytes()), Change::NewMessage(false));
        assert_eq!(m.hist_n, 1);

        // a second message is fresh
        assert_eq!(m.on_frame("M|8|0|1|SMS|Sara|Привет".as_bytes()), Change::NewMessage(true));
        assert_eq!(m.hist_n, 2);
        assert_eq!(m.cur.id, 8);

        assert_eq!(m.on_frame("SENT|8|1".as_bytes()), Change::Sent(true));
        assert_eq!(m.last_reply, 1);
        assert_eq!(m.on_frame("SENT|7|0".as_bytes()), Change::Sent(false));
        assert_eq!(m.last_reply, 1);
        assert_eq!(m.on_frame("SENT|8|0".as_bytes()), Change::Sent(false));
        assert_eq!(m.last_reply, 2);

        assert_eq!(m.hist_get(0).map(|h| h.id), Some(8));
        assert_eq!(m.hist_get(1).map(|h| h.text()), Some("Hello"));
        assert!(m.hist_get(2).is_none());
        assert!(m.open_hist(1));
        assert_eq!(m.cur.id, 7);
        assert_eq!(m.screen, Screen::Message);
        assert_eq!(m.last_reply, 0);
        assert!(!m.open_hist(9));

        m.clear_history();
        assert_eq!(m.hist_n, 0);
        assert!(m.hist_get(0).is_none());
    }

    #[test]
    fn options_round_trip_and_garbage_keeps_the_defaults() {
        let mut m = Model::new();
        assert_eq!(m.vib, true);
        assert_eq!(m.on_frame("SET|1|0".as_bytes()), Change::Vib);
        assert!(!m.vib);
        let saved = m.save();
        let mut n = Model::new();
        n.load(&saved);
        assert!(!n.vib);
        n.load(b"RX1\x02\x01\x00");
        assert!(!n.vib);
        n.load(b"RX4\x01");
        assert!(n.vib);
        assert_eq!(n.on_frame("LANG|2".as_bytes()), Change::None);
        assert_eq!(n.on_frame("IB|0|1|1|0|1|x".as_bytes()), Change::None);
    }
}
