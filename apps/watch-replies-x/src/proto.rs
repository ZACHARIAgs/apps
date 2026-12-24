//! Phone frames: `M|id|idx|total|app|sender|chunk` (a message in 1..=6 chunks), `Q|<tag>|i|<text>`
//! (quick reply i = 0..5), `SENT|id|1|0`, `SET|<theme>|<vibrate>`, `LANG|<id>` and `PONG`.
//! Watch -> phone: `PING`, `CMD:SYNC` and `CMD:REPLY:<id>:<idx>:<total>:<chunk>`.
//! Phone-rendered image and label frames (`IB|`, `LB|`) of the older phone app are not used: the stock
//! components show text with the watch's own font, and the phone transliterates other scripts.

/// Bytes of reply text per frame: `CMD:REPLY:<id>:<idx>:<total>:` is at most 20 bytes.
pub const REPLY_CHUNK: usize = 104;
/// Six quick replies, numbered 0..5 on both sides.
pub const QUICK_SLOTS: usize = 6;
/// A message is at most six `M|` chunks.
pub const MSG_CHUNKS_MAX: u8 = 6;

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
    /// A quick reply of the chosen language: `Q|<tag>|i|<text>` (i = 0..5).
    Quick {
        idx: u8,
        text: &'a [u8],
    },
    /// Watch options from the phone: `SET|<theme>|<vibrate>`. The stock look takes the watch's own accent,
    /// so only the vibration switch is used.
    Set {
        vib: bool,
    },
    /// The language chosen on the phone: `LANG|fa`, `LANG|en` or `LANG|<0..15>`.
    Lang {
        id: u8,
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
    if v > 255 {
        None
    } else {
        Some(v as u8)
    }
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
            b"fa" => Some(0),
            b"en" => Some(1),
            _ => parse_u8(rest),
        };
        return match id {
            Some(id) if id <= 15 => Frame::Lang { id },
            _ => Frame::Unknown,
        };
    }
    if let Some(rest) = msg.strip_prefix(b"SET|") {
        let mut pos = 0usize;
        let theme = parse_u8(next_field(rest, &mut pos));
        let vib = next_field(rest, &mut pos);
        return match (theme, vib) {
            (Some(t), b"0") if t <= 5 => Frame::Set { vib: false },
            (Some(t), b"1") if t <= 5 => Frame::Set { vib: true },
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
            Some(i) if (i as usize) < QUICK_SLOTS => Frame::Quick { idx: i, text },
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

/// Number of frames a reply needs (a UTF-8 character is never split between frames).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_phone_frames() {
        assert_eq!(parse(b"PONG"), Frame::Pong);
        assert_eq!(parse(b"LANG|fa"), Frame::Lang { id: 0 });
        assert_eq!(parse(b"LANG|7"), Frame::Lang { id: 7 });
        assert_eq!(parse(b"LANG|99"), Frame::Unknown);
        assert_eq!(parse(b"SET|2|0"), Frame::Set { vib: false });
        assert_eq!(parse(b"SET|9|1"), Frame::Unknown);
        assert_eq!(parse(b"Q|en|3|Yes"), Frame::Quick { idx: 3, text: b"Yes" });
        assert_eq!(parse(b"Q|en|6|No"), Frame::Unknown);
        assert_eq!(parse(b"SENT|4|1"), Frame::Sent { id: 4, ok: true });
        assert_eq!(parse(b"SENT|4|0"), Frame::Sent { id: 4, ok: false });
        assert_eq!(
            parse(b"M|9|0|2|WhatsApp|Ali|hello "),
            Frame::Msg { id: 9, idx: 0, total: 2, app: b"WhatsApp", sender: b"Ali", chunk: b"hello " }
        );
        assert_eq!(
            parse(b"M|9|1|2|world"),
            Frame::Msg { id: 9, idx: 1, total: 2, app: b"", sender: b"", chunk: b"world" }
        );
        assert_eq!(parse(b"IB|0|1|1|0|1|x"), Frame::Unknown);
        assert_eq!(parse(b"LB|1|20|20|0|1|x"), Frame::Unknown);
    }

    #[test]
    fn reply_frames_are_chunked_and_reassemble_cleanly() {
        let text = "Привет, это длинный ответ, который не помещается в один кадр и режется на части.";
        let mut frames: Vec<Vec<u8>> = Vec::new();
        assert!(for_each_reply_frame(text, 7, |f| {
            frames.push(f.to_vec());
            true
        }));
        assert_eq!(frames.len(), reply_chunks(text));
        assert!(frames.len() > 1);
        let mut out = Vec::new();
        for (i, f) in frames.iter().enumerate() {
            let s = std::str::from_utf8(f).unwrap();
            let head = format!("CMD:REPLY:7:{i}:{}:", frames.len());
            assert!(s.starts_with(&head), "{s}");
            out.extend_from_slice(&f[head.len()..]);
        }
        assert_eq!(out, text.as_bytes());
        assert!(!for_each_reply_frame(text, 7, |_| false));
    }
}
