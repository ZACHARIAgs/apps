//! Wire protocol with the phone (text frames, 1..=128 UTF-8 bytes each way).
//!
//! Phone -> watch: `M|id|idx|total|app|sender|chunk` / `M|id|idx|total|chunk` (a message, 1..=6 chunks),
//! `IB|kind|slot|lines|idx|total|chunk` (a phone-rendered 1-bit image block, in order: kind 0 = message body,
//! 320x120 px, slot = message id; kind 1 = quick-reply chip label, 104x28 px, slot = 0..5; `lines` = text lines
//! the bitmap holds), `LB|id|w|h|idx|total|chunk` (a phone-rendered UI label for a language the watch fonts
//! cannot draw, 1 bit per pixel, `(w+7)/8` bytes per row, at most 640 bytes), `SENT|id|1|0`,
//! `Q|<lang>|i|text` (quick reply i = 0..5 of the chosen language), `LANG|<id>` (0 Persian, 1 English, 2..15
//! other languages; `LANG|fa` and `LANG|en` are also accepted), `SET|<theme 0..5>|<vibrate 0|1>` and `PONG`.
//! Watch -> phone: `PING`, `CMD:SYNC`, `CMD:BITMAP:<id>` (send this message's image again),
//! `CMD:LBL:<id>` (send UI label id again) and `CMD:REPLY:<id>:<idx>:<total>:<chunk>`.

/// Bytes of reply text per frame: `CMD:REPLY:<id>:<idx>:<total>:` is at most 20 bytes.
pub const REPLY_CHUNK: usize = 104;

/// Phone-rendered image blocks: fixed sizes both sides agree on (1 bit per pixel, MSB first, row-major).
pub const BMP_ROW: usize = 40; // 320 px wide
pub const BMP_H: usize = 120;
pub const BMP_LEN: usize = BMP_ROW * BMP_H; // four 30 px lines
pub const BMP_LINES: usize = 4;
pub const CHIP_BMP_ROW: usize = 13; // 104 px wide
pub const CHIP_BMP_H: usize = 28;
pub const CHIP_BMP_LEN: usize = CHIP_BMP_ROW * CHIP_BMP_H;
/// Quick-reply slot count: 0..6, the six replies of the language chosen on the phone.
pub const CHIP_SLOTS: usize = 6;
pub const IMG_CHUNK: usize = 110;
pub const IMG_MAX_CHUNKS: u8 = 64;

/// Phone-rendered UI labels (for languages the watch fonts cannot draw): variable size, at most 640 bytes
/// (1 bit per pixel, `(w+7)/8` bytes per row), sent in chunks of at most 96 bytes.
pub const LBL_MAX: usize = 640;
pub const LBL_CHUNK: usize = 96;
pub const LBL_SLOTS: usize = 8;
pub const LBL_MAX_CHUNKS: u8 = 8;

/// Language ids: 0 Persian (built-in watch font), 1 English (built-in), 2..=15 languages whose UI labels and
/// quick replies come from the phone (labels as bitmaps, quick replies as text or chip bitmaps).
pub const LANG_FA: u8 = 0;
pub const LANG_EN: u8 = 1;
pub const LANG_MAX: u8 = 15;

/// UI label ids (both sides agree; the phone has the text of each id in every language).
pub const LB_TYPE_REPLY: u8 = 0;
pub const LB_SHOW_MSG: u8 = 1;
pub const LB_LOADING: u8 = 2;
pub const LB_NO_MSGS: u8 = 3;
pub const LB_WAIT_PHONE: u8 = 4;
pub const LB_OTHER_LANG: u8 = 5;
pub const LB_SENT: u8 = 6;
pub const LB_NOT_SENT: u8 = 7;
pub const LB_NOTHING_SEND: u8 = 8;
pub const LB_NO_MSG_REPLY: u8 = 9;
pub const LB_ALERT_SUB: u8 = 10;
pub const LB_TYPE_YOUR: u8 = 11;
pub const LB_REPLY_TO: u8 = 12;
pub const LB_DEL: u8 = 13;
pub const LB_SPACE: u8 = 14;
pub const LB_SEND: u8 = 15;
pub const LB_TAP_SEND: u8 = 16;
pub const LB_TAB_EMOJI: u8 = 17;
pub const LB_HISTORY: u8 = 18;
pub const LB_HIST_SUB: u8 = 19;
pub const LB_HIST_EMPTY: u8 = 20;
pub const LB_HIST_KEEP: u8 = 21;
pub const LB_SETTINGS: u8 = 22;
pub const LB_THEME: u8 = 23;
pub const LB_VIBRATION: u8 = 24;
pub const LB_ON: u8 = 25;
pub const LB_OFF: u8 = 26;
pub const LB_FOOT_PHONE: u8 = 27;
pub const LB_FOOT_CROWN: u8 = 28;
pub const LB_CONNECTED: u8 = 29;
pub const LB_OFFLINE: u8 = 30;
/// Number of UI label ids.
pub const LB_COUNT: u8 = 31;

/// Number of colour themes (kept in sync with the phone app's list).
pub const THEMES: u8 = 6;

/// Options the watch app keeps across restarts (stored with `Api::save`, at most 6 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cfg {
    pub theme: u8,
    pub vib: bool,
    pub lang: u8,
}

impl Cfg {
    pub const DEFAULT: Cfg = Cfg { theme: 0, vib: true, lang: LANG_FA };
}

/// Encodes the options into a small blob: `R X 1` + theme + vibrate (0/1) + language id (0..=15).
pub fn encode_cfg(c: Cfg) -> [u8; 6] {
    [b'R', b'X', 1, c.theme.min(THEMES - 1), c.vib as u8, c.lang.min(LANG_MAX)]
}

/// Decodes the blob written by [`encode_cfg`]; anything malformed gives the defaults.
/// Blobs from version 1/2 stored 0 or 1 as the language, which is still a valid language id.
pub fn decode_cfg(b: &[u8]) -> Cfg {
    if b.len() < 6 || b[0] != b'R' || b[1] != b'X' || b[2] != 1 || b[3] >= THEMES || b[4] > 1 || b[5] > LANG_MAX {
        return Cfg::DEFAULT;
    }
    Cfg { theme: b[3], vib: b[4] == 1, lang: b[5] }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Frame<'a> {
    Pong,
    Msg {
        id: u8,
        idx: u8,
        total: u8,
        app: &'a [u8],
        sender: &'a [u8],
        chunk: &'a [u8],
    },
    Sent {
        id: u8,
        ok: bool,
    },
    /// A quick reply of the chosen language: `Q|<tag>|3|<text>` (tag = language code, i = 0..5).
    Quick { idx: u8, text: &'a [u8] },
    /// The phone chose the language: `LANG|fa`, `LANG|en` or `LANG|<0..15>`.
    Lang { id: u8 },
    /// Watch appearance options from the phone: `SET|<theme>|<vibrate>`.
    Set { theme: u8, vib: bool },
    /// One chunk of a phone-rendered bitmap: `IB|kind|slot|lines|idx|total|chunk`.
    Img {
        kind: u8,
        slot: u8,
        lines: u8,
        idx: u8,
        total: u8,
        chunk: &'a [u8],
    },
    /// One chunk of a phone-rendered UI label: `LB|id|w|h|idx|total|chunk`.
    Label {
        id: u8,
        w: u8,
        h: u8,
        idx: u8,
        total: u8,
        chunk: &'a [u8],
    },
    Unknown,
}

pub fn parse_u8(b: &[u8]) -> Option<u8> {
    if b.is_empty() || b.len() > 3 {
        return None;
    }
    let mut v = 0u32;
    for &c in b {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as u32;
    }
    if v > 255 { None } else { Some(v as u8) }
}

fn next_field<'a>(buf: &'a [u8], pos: &mut usize) -> &'a [u8] {
    let start = (*pos).min(buf.len());
    let mut i = start;
    while i < buf.len() && buf[i] != b'|' {
        i += 1;
    }
    *pos = if i < buf.len() { i + 1 } else { i };
    &buf[start..i]
}

pub fn parse(msg: &[u8]) -> Frame<'_> {
    if msg == b"PONG" {
        return Frame::Pong;
    }
    if let Some(rest) = msg.strip_prefix(b"LANG|") {
        let id = match rest {
            b"fa" => Some(LANG_FA),
            b"en" => Some(LANG_EN),
            _ => parse_u8(rest),
        };
        return match id {
            Some(id) if id <= LANG_MAX => Frame::Lang { id },
            _ => Frame::Unknown,
        };
    }
    if let Some(rest) = msg.strip_prefix(b"SET|") {
        let mut pos = 0usize;
        let theme = parse_u8(next_field(rest, &mut pos));
        let vib = next_field(rest, &mut pos);
        return match (theme, vib) {
            (Some(t), b"0") if t <= 5 => Frame::Set { theme: t, vib: false },
            (Some(t), b"1") if t <= 5 => Frame::Set { theme: t, vib: true },
            _ => Frame::Unknown,
        };
    }
    if let Some(rest) = msg.strip_prefix(b"Q|") {
        let mut pos = 0usize;
        let tag = next_field(rest, &mut pos);
        let idx = parse_u8(next_field(rest, &mut pos));
        let text = &rest[pos.min(rest.len())..];
        let tag_ok = !tag.is_empty() && tag.len() <= 8 && tag.iter().all(|c| c.is_ascii_alphabetic());
        if !tag_ok {
            return Frame::Unknown;
        }
        return match idx {
            Some(i) if (i as usize) < CHIP_SLOTS => Frame::Quick { idx: i, text },
            _ => Frame::Unknown,
        };
    }
    if let Some(rest) = msg.strip_prefix(b"SENT|") {
        let mut pos = 0usize;
        let id = parse_u8(next_field(rest, &mut pos));
        let ok = next_field(rest, &mut pos);
        return match (id, ok) {
            (Some(id), b"1") => Frame::Sent { id, ok: true },
            (Some(id), b"0") => Frame::Sent { id, ok: false },
            _ => Frame::Unknown,
        };
    }
    if let Some(rest) = msg.strip_prefix(b"IB|") {
        let mut pos = 0usize;
        let kind = parse_u8(next_field(rest, &mut pos));
        let slot = parse_u8(next_field(rest, &mut pos));
        let lines = parse_u8(next_field(rest, &mut pos));
        let idx = parse_u8(next_field(rest, &mut pos));
        let total = parse_u8(next_field(rest, &mut pos));
        let chunk = &rest[pos.min(rest.len())..];
        return match (kind, slot, lines, idx, total) {
            (Some(kind), Some(slot), Some(lines), Some(idx), Some(total))
                if kind <= 1 && idx < total && total >= 1 && total <= IMG_MAX_CHUNKS =>
            {
                Frame::Img { kind, slot, lines, idx, total, chunk }
            }
            _ => Frame::Unknown,
        };
    }
    if let Some(rest) = msg.strip_prefix(b"LB|") {
        let mut pos = 0usize;
        let id = parse_u8(next_field(rest, &mut pos));
        let w = parse_u8(next_field(rest, &mut pos));
        let h = parse_u8(next_field(rest, &mut pos));
        let idx = parse_u8(next_field(rest, &mut pos));
        let total = parse_u8(next_field(rest, &mut pos));
        let chunk = &rest[pos.min(rest.len())..];
        return match (id, w, h, idx, total) {
            (Some(id), Some(w), Some(h), Some(idx), Some(total))
                if id < LB_COUNT
                    && (1..=255).contains(&w)
                    && (1..=48).contains(&h)
                    && idx < total
                    && total >= 1
                    && total <= LBL_MAX_CHUNKS =>
            {
                Frame::Label { id, w, h, idx, total, chunk }
            }
            _ => Frame::Unknown,
        };
    }
    if let Some(rest) = msg.strip_prefix(b"M|") {
        let mut pos = 0usize;
        let id = parse_u8(next_field(rest, &mut pos));
        let idx = parse_u8(next_field(rest, &mut pos));
        let total = parse_u8(next_field(rest, &mut pos));
        let (Some(id), Some(idx), Some(total)) = (id, idx, total) else {
            return Frame::Unknown;
        };
        let (app, sender) = if idx == 0 {
            let app = next_field(rest, &mut pos);
            let sender = next_field(rest, &mut pos);
            (app, sender)
        } else {
            (&rest[0..0], &rest[0..0])
        };
        let chunk = &rest[pos.min(rest.len())..];
        return Frame::Msg { id, idx, total, app, sender, chunk };
    }
    Frame::Unknown
}

fn put_dec(buf: &mut [u8], pos: &mut usize, mut v: u16) {
    let mut tmp = [0u8; 5];
    let mut n = 0usize;
    loop {
        tmp[n] = b'0' + (v % 10) as u8;
        n += 1;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    while n > 0 {
        n -= 1;
        if *pos < buf.len() {
            buf[*pos] = tmp[n];
            *pos += 1;
        }
    }
}

/// Builds `CMD:REPLY:<id>:<idx>:<total>:<chunk>` into `buf`, returns its length.
pub fn reply_frame(buf: &mut [u8; 128], id: u8, idx: u8, total: u8, chunk: &[u8]) -> usize {
    let mut n = 0usize;
    for &b in b"CMD:REPLY:" {
        buf[n] = b;
        n += 1;
    }
    put_dec(buf, &mut n, id as u16);
    buf[n] = b':';
    n += 1;
    put_dec(buf, &mut n, idx as u16);
    buf[n] = b':';
    n += 1;
    put_dec(buf, &mut n, total as u16);
    buf[n] = b':';
    n += 1;
    let take = chunk.len().min(buf.len() - n);
    buf[n..n + take].copy_from_slice(&chunk[..take]);
    n + take
}

/// Number of frames a reply needs (UTF-8 characters are never split between frames).
pub fn reply_chunks(text: &str) -> usize {
    let len = text.len();
    let mut s = 0usize;
    let mut n = 0usize;
    while s < len {
        let mut e = (s + REPLY_CHUNK).min(len);
        while e > s && !text.is_char_boundary(e) {
            e -= 1;
        }
        s = e;
        n += 1;
    }
    n
}

/// Sends `text` as one or more `CMD:REPLY` frames; stops at the first failed send.
pub fn for_each_reply_frame(text: &str, id: u8, mut send: impl FnMut(&[u8]) -> bool) -> bool {
    let total = reply_chunks(text);
    if total == 0 || total > 99 {
        return false;
    }
    let len = text.len();
    let mut s = 0usize;
    let mut idx = 0usize;
    while s < len {
        let mut e = (s + REPLY_CHUNK).min(len);
        while e > s && !text.is_char_boundary(e) {
            e -= 1;
        }
        let mut buf = [0u8; 128];
        let n = reply_frame(&mut buf, id, idx as u8, total as u8, &text.as_bytes()[s..e]);
        if !send(&buf[..n]) {
            return false;
        }
        s = e;
        idx += 1;
    }
    true
}
