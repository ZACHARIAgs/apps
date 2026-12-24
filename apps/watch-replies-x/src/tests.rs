//! Host tests (pure logic only): shaping, fonts, layouts, protocol frames, config blob.

use super::proto::{self, Cfg, Frame};
use super::text::{BIG, BODY, Font, SMALL, Scratch, TOK_EMOJI};
use super::{EMOJI_TEXT, FA_KEYS, LATIN_ROWS, QUICK_EN, QUICK_FA};

fn token_adv(f: &'static Font, t: u16) -> i32 {
    if t >= TOK_EMOJI {
        super::emoji_fa::EMOJI_ADV
    } else if t == f.newline {
        0
    } else {
        f.glyphs[t as usize].adv as i32
    }
}

#[test]
fn shapes_persian_joined_forms_and_lam_alef() {
    let mut sc = Scratch::new();
    let lay = sc.layout("سلام", 1000, &BODY);
    assert_eq!(lay.lines, 1);
    assert!(lay.rtl);
    let t = sc.tokens().to_vec();
    // س initial, ل+ا ligature in final form, م isolated (logical order).
    let letter = |c: char| BODY.letters.iter().find(|l| l.base == c).unwrap();
    assert_eq!(t[0], letter('س').init);
    assert_eq!(t[1], BODY.lam_alef[1]);
    assert_eq!(t[2], letter('م').isol);
}

#[test]
fn zwnj_breaks_joining_and_stays_invisible() {
    let mut sc = Scratch::new();
    sc.layout("می‌روم", 1000, &BODY);
    let with = sc.tokens().to_vec();
    let mut sc2 = Scratch::new();
    sc2.layout("میروم", 1000, &BODY);
    let without = sc2.tokens().to_vec();
    assert_eq!(with.len(), 5, "ZWNJ draws nothing: م ی ر و م");
    assert_eq!(without.len(), 5, "م ی ر و م");
    let letter = |c: char| BODY.letters.iter().find(|l| l.base == c).unwrap();
    assert_eq!(with[1], letter('ی').fina, "ی after ZWNJ takes its final form");
    assert_eq!(without[1], letter('ی').medi, "ی joined to the next letter is medial");
}

#[test]
fn persian_digits_and_latin_runs_keep_their_order() {
    let mut sc = Scratch::new();
    let lay = sc.layout("۱۲۳ 456", 1000, &BODY);
    assert!(!lay.rtl);
    let t = sc.tokens().to_vec();
    assert_eq!(t.len(), 7);
    let digit = |c: char| BODY.extra.iter().find(|e| e.0 == c).unwrap().1;
    assert_eq!(t[0], digit('۱'));
    assert_eq!(t[2], digit('۳'));
    assert_eq!(t[4], (b'4' - 32) as u16);
    assert_eq!(t[6], (b'6' - 32) as u16);
}

#[test]
fn emoji_in_message_text_is_kept_inline() {
    let mut sc = Scratch::new();
    let lay = sc.layout("سلام 😊 خوبی؟", 1000, &BODY);
    assert_eq!(lay.lines, 1);
    let t = sc.tokens().to_vec();
    let pos = t.iter().position(|&x| x == TOK_EMOJI + 4).expect("😊 is token 4 in EMOJIS");
    assert!(pos > 0 && pos + 1 < t.len(), "emoji sits between the words");
    assert_eq!(t.len(), 11);
}

#[test]
fn emoji_between_words_stays_in_place() {
    let mut sc = Scratch::new();
    sc.layout("خوبی 😊 مرسی", 1000, &BODY);
    let t = sc.tokens().to_vec();
    let pos = t.iter().position(|&x| x >= TOK_EMOJI).unwrap();
    assert_eq!(t[pos], TOK_EMOJI + 4);
    assert!(t[..pos].iter().any(|&x| x == BODY.space), "a space before the emoji");
    assert_eq!(t[pos + 1], BODY.space, "a space after the emoji");
}

#[test]
fn emoji_wraps_like_a_wide_glyph_and_ignores_unknown_ones() {
    let mut sc = Scratch::new();
    let lay = sc.layout("یک متن خیلی طولانی برای شکستن خط با ایموجی 😂 در آخر", 120, &BODY);
    assert!(lay.lines >= 3, "text wraps with an emoji in it");
    for &(a, b) in sc.line_ranges() {
        let w: i32 = sc.tokens()[a as usize..b as usize].iter().map(|&t| token_adv(&BODY, t)).sum();
        assert!(w <= 120, "wrapped line is {w} px wide");
    }
    let mut sc2 = Scratch::new();
    let clean = sc2.layout("یک متن خیلی طولانی برای شکستن خط با ایموجی در آخر", 120, &BODY);
    assert!(clean.lines >= 3);
    // An emoji the app does not know (a flag) is skipped without breaking the words.
    let mut sc3 = Scratch::new();
    let with_flag = sc3.layout("سلام 🇮🇷 خوبی", 1000, &BODY);
    assert_eq!(with_flag.lines, 1);
    assert!(sc3.tokens().iter().all(|&t| t < TOK_EMOJI));
}

#[test]
fn long_text_wraps_and_every_line_fits_in_all_three_fonts() {
    let text = "سلام خوبی؟ امروز جلسه خیلی طول کشید و تازه رسیدم خونه. فردا صبح باید ساعت هفت بیدار شم برم دفتر.";
    for (f, max_w) in [(&BIG, 250), (&BODY, 180), (&SMALL, 140)] {
        let mut sc = Scratch::new();
        let lay = sc.layout(text, max_w, f);
        assert!(lay.lines >= 3, "{} wraps into several lines", f.line_h);
        for &(a, b) in sc.line_ranges() {
            let w: i32 = sc.tokens()[a as usize..b as usize].iter().map(|&t| token_adv(f, t)).sum();
            assert!(w <= max_w, "line is {w} px wide (max {max_w})");
        }
    }
}

#[test]
fn quick_replies_fit_their_chips_in_both_languages() {
    let mut sc = Scratch::new();
    for q in QUICK_FA.iter().chain(QUICK_EN.iter()) {
        let w = sc.measure(q, &BODY);
        // the chip is 116 px wide with 6 px padding on each side
        assert!(w <= 104, "{q} is {w} px wide");
        assert!(q.len() <= 44, "{q} is longer than a custom quick reply");
    }
}

#[test]
fn english_text_shapes_left_to_right() {
    let mut sc = Scratch::new();
    let lay = sc.layout("Hello, world!", 1000, &BODY);
    assert!(!lay.rtl);
    let t = sc.tokens().to_vec();
    assert_eq!(t[0], (b'H' - 32) as u16);
    assert_eq!(t[1], (b'e' - 32) as u16);
    let mut sc2 = Scratch::new();
    sc2.layout("h", 1000, &BODY);
    assert_ne!(t[0], sc2.tokens()[0]);
}

#[test]
fn persian_keyboard_uses_the_standard_layout() {
    let flat: Vec<char> = FA_KEYS.iter().flat_map(|r| r.iter().copied()).collect();
    let want: Vec<char> = "ضصثقفغعهخحجچشسیبلاتنمکگظطزرذدپوژ".chars().collect();
    assert_eq!(flat, want);
    let mut uniq = flat.clone();
    uniq.sort_unstable();
    uniq.dedup();
    assert_eq!(uniq.len(), 32, "every letter exactly once");
    for c in "ابپتثجچحخدذرزژسشصضطظعغفقکگلمنوهی".chars() {
        assert!(flat.contains(&c), "{c} is missing");
    }
}

#[test]
fn english_keyboard_is_qwerty() {
    assert_eq!(LATIN_ROWS[0], "qwertyuiop");
    assert_eq!(LATIN_ROWS[1], "asdfghjkl");
    assert_eq!(LATIN_ROWS[2], "zxcvbnm");
    let order: String = LATIN_ROWS.concat();
    assert_eq!(order, "qwertyuiopasdfghjklzxcvbnm.,?!'", "QWERTY order, not alphabetical");
    for r in LATIN_ROWS {
        assert!(r.is_ascii());
    }
}

#[test]
fn digits_shape_left_to_right_and_fit_the_digit_keys() {
    let mut sc = Scratch::new();
    let lay = sc.layout("۱۲۳ 456", 1000, &BODY);
    assert!(!lay.rtl);
    for q in ["۱۲۳", "۴۵۶", "۷۸۹", "۰", "8"] {
        let w = sc.measure(q, &BODY);
        // the digit keys are 52 px wide
        assert!(w <= 46, "{q} is {w} px wide");
    }
}

#[test]
fn all_three_fonts_are_complete_and_packed_rows_read_back() {
    for f in [&BIG, &BODY, &SMALL] {
        assert_eq!(f.glyphs.len(), 262);
        assert_eq!(f.dirs.len(), 262);
        assert_eq!(f.letters.len(), 39);
        assert_eq!(f.lam_alef.len(), 8);
        assert!(f.baseline > 0 && f.line_h > f.baseline && f.vc > 0);
        // Spot-check one glyph of each row kind: every row index is inside its pool and the mask fits the width.
        let mut kinds = [0u32; 3];
        for g in f.glyphs {
            kinds[g.kind as usize] += 1;
            let pool = match g.kind {
                0 => f.rows8.len(),
                1 => f.rows16.len(),
                _ => f.rows32.len(),
            };
            assert!(g.off as usize + g.h as usize <= pool, "glyph rows inside the pool");
            assert!(g.w as usize <= [8, 16, 32][g.kind as usize], "row kind fits the width");
        }
        assert!(kinds.iter().all(|&k| k > 0), "all three row pools are used");
    }
    // Black is the display font: its digits are visibly wider than the body font's.
    let mut sc = Scratch::new();
    assert!(sc.measure("14:32", &BIG) > sc.measure("14:32", &BODY));
    assert!(sc.measure("14:32", &BODY) > sc.measure("14:32", &SMALL));
}

#[test]
fn clock_and_titles_fit_the_round_screen() {
    let mut sc = Scratch::new();
    for s in ["14:32", "23:59", "10:08"] {
        let w = sc.measure(s, &BIG);
        assert!(w <= 130, "clock {s} is {w} px wide (round top row has 262 px)");
    }
    for s in ["پیام‌ها", "تنظیمات", "تاریخچه"] {
        assert!(sc.measure(s, &BIG) <= 220, "{s} fits its heading");
    }
    for s in ["فارسی", "ABC", "۱۲۳", "ایموجی"] {
        assert!(sc.measure(s, &BODY) <= 80, "tab {s} fits its 88 px segment");
    }
}

#[test]
fn config_blob_round_trips_and_rejects_garbage() {
    for theme in 0..proto::THEMES {
        for vib in [false, true] {
            for lang in 0..=proto::LANG_MAX {
                let c = Cfg { theme, vib, lang };
                assert_eq!(proto::decode_cfg(&proto::encode_cfg(c)), c);
            }
        }
    }
    assert_eq!(proto::decode_cfg(b""), Cfg::DEFAULT);
    assert_eq!(proto::decode_cfg(b"RX1"), Cfg::DEFAULT);
    assert_eq!(proto::decode_cfg(&[b'R', b'X', 2, 0, 1, 0]), Cfg::DEFAULT);
    assert_eq!(proto::decode_cfg(&[b'R', b'X', 1, 9, 1, 0]), Cfg::DEFAULT, "theme out of range");
    assert_eq!(proto::decode_cfg(&[b'R', b'X', 1, 0, 2, 0]), Cfg::DEFAULT, "bad vibrate flag");
    assert_eq!(proto::decode_cfg(&[b'R', b'X', 1, 0, 1, 16]), Cfg::DEFAULT, "language id out of range");
    assert_eq!(proto::decode_cfg(&[b'R', b'X', 1, 5, 0, 1]), Cfg { theme: 5, vib: false, lang: 1 });
    // Version 1/2 blobs: last byte 0 or 1 is still a valid language id (Persian / English).
    assert_eq!(proto::decode_cfg(&[b'R', b'X', 1, 2, 1, 0]), Cfg { theme: 2, vib: true, lang: 0 });
    assert_eq!(proto::decode_cfg(&[b'R', b'X', 1, 2, 1, 9]), Cfg { theme: 2, vib: true, lang: 9 });
}

#[test]
fn parses_phone_frames() {
    assert_eq!(proto::parse(b"PONG"), Frame::Pong);
    match proto::parse("M|7|0|2|telegram|علی|سلام ".as_bytes()) {
        Frame::Msg { id, idx, total, app, sender, chunk } => {
            assert_eq!((id, idx, total), (7, 0, 2));
            assert_eq!(app, b"telegram");
            assert_eq!(core::str::from_utf8(sender).unwrap(), "علی");
            assert_eq!(core::str::from_utf8(chunk).unwrap(), "سلام ");
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    match proto::parse("M|7|1|2|دنیا".as_bytes()) {
        Frame::Msg { id, idx, total, app, sender, chunk } => {
            assert_eq!((id, idx, total), (7, 1, 2));
            assert!(app.is_empty() && sender.is_empty());
            assert_eq!(core::str::from_utf8(chunk).unwrap(), "دنیا");
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    assert_eq!(proto::parse(b"SENT|7|1"), Frame::Sent { id: 7, ok: true });
    assert_eq!(proto::parse(b"SENT|7|0"), Frame::Sent { id: 7, ok: false });
    assert_eq!(proto::parse(b"VOICE|1"), Frame::Unknown);
    assert_eq!(proto::parse(b"hello"), Frame::Unknown);
    assert_eq!(proto::parse(b"M|300|0|1|x"), Frame::Unknown);
    match proto::parse("Q|en|2|Call you".as_bytes()) {
        Frame::Quick { idx, text } => {
            assert_eq!(idx, 2);
            assert_eq!(core::str::from_utf8(text).unwrap(), "Call you");
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    match proto::parse("Q|fa|0|باشه".as_bytes()) {
        Frame::Quick { idx, text } => {
            assert_eq!(idx, 0);
            assert_eq!(core::str::from_utf8(text).unwrap(), "باشه");
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    // Any 1..=8 letter language tag is accepted; slots are 0..=5 (one set of six replies).
    match proto::parse("Q|zh|5|好的".as_bytes()) {
        Frame::Quick { idx, text } => {
            assert_eq!(idx, 5);
            assert_eq!(core::str::from_utf8(text).unwrap(), "好的");
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    assert_eq!(proto::parse(b"Q|en|6|x"), Frame::Unknown, "slot 6 is gone");
    assert_eq!(proto::parse(b"Q|en|9|x"), Frame::Unknown);
    assert_eq!(proto::parse(b"Q|e1|0|x"), Frame::Unknown, "tag must be letters");
    assert_eq!(proto::parse(b"Q||0|x"), Frame::Unknown);
    assert_eq!(proto::parse(b"LANG|en"), Frame::Lang { id: 1 });
    assert_eq!(proto::parse(b"LANG|fa"), Frame::Lang { id: 0 });
    assert_eq!(proto::parse(b"LANG|zh"), Frame::Unknown);
    assert_eq!(proto::parse(b"LANG|2"), Frame::Lang { id: 2 });
    assert_eq!(proto::parse(b"LANG|15"), Frame::Lang { id: 15 });
    assert_eq!(proto::parse(b"LANG|16"), Frame::Unknown);
    assert_eq!(proto::parse(b"LANG|-1"), Frame::Unknown);
    assert_eq!(proto::parse(b"SET|2|1"), Frame::Set { theme: 2, vib: true });
    assert_eq!(proto::parse(b"SET|5|0"), Frame::Set { theme: 5, vib: false });
    assert_eq!(proto::parse(b"SET|6|1"), Frame::Unknown, "theme out of range");
    assert_eq!(proto::parse(b"SET|1"), Frame::Unknown);
    assert_eq!(proto::parse(b"SET|1|2"), Frame::Unknown);
}

#[test]
fn parses_image_blocks_and_rejects_bad_ones() {
    match proto::parse(b"IB|0|7|4|0|44|\x01\x02") {
        Frame::Img { kind, slot, lines, idx, total, chunk } => {
            assert_eq!((kind, slot, lines, idx, total), (0, 7, 4, 0, 44));
            assert_eq!(chunk, &[1, 2]);
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    assert_eq!(
        proto::parse(b"IB|1|11|0|3|4|x"),
        Frame::Img { kind: 1, slot: 11, lines: 0, idx: 3, total: 4, chunk: b"x" }
    );
    assert_eq!(proto::parse(b"IB|2|0|0|0|1|x"), Frame::Unknown, "unknown image kind");
    assert_eq!(proto::parse(b"IB|0|0|0|65|65|x"), Frame::Unknown, "too many chunks");
    assert_eq!(proto::parse(b"IB|0|0|0|4|4|x"), Frame::Unknown, "chunk index must be below the total");
    assert_eq!(proto::parse(b"IB|0|0|0|0|0|x"), Frame::Unknown, "zero total");
    assert_eq!(proto::parse(b"IB|0|0|0|0|x"), Frame::Unknown, "missing fields");
    // Both bitmap sizes fit in 64 chunks of 110 bytes: 4800 = 43*110 + 70, 364 = 3*110 + 34.
    assert_eq!(proto::BMP_LEN, 40 * 120);
    assert_eq!(proto::CHIP_BMP_LEN, 13 * 28);
    assert_eq!(proto::BMP_LEN.div_ceil(proto::IMG_CHUNK), 44, "message bitmap: 44 frames");
    assert_eq!(proto::CHIP_BMP_LEN.div_ceil(proto::IMG_CHUNK), 4, "chip bitmap: 4 frames");
    // The longest header (3-digit id, 2-digit index/total) plus a chunk stays within the 128-byte BLE frame.
    let head = b"IB|0|255|4|43|44|";
    assert!(head.len() + proto::IMG_CHUNK <= 128);
}

#[test]
fn parses_ui_label_frames_and_rejects_bad_ones() {
    match proto::parse(b"LB|13|136|30|0|5|\x01\x02") {
        Frame::Label { id, w, h, idx, total, chunk } => {
            assert_eq!((id, w, h, idx, total), (13, 136, 30, 0, 5));
            assert_eq!(chunk, &[1, 2]);
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    assert_eq!(
        proto::parse(b"LB|30|72|23|7|8|x"),
        Frame::Label { id: 30, w: 72, h: 23, idx: 7, total: 8, chunk: b"x" }
    );
    assert_eq!(proto::parse(b"LB|31|72|23|0|1|x"), Frame::Unknown, "id out of range");
    assert_eq!(proto::parse(b"LB|0|0|23|0|1|x"), Frame::Unknown, "zero width");
    assert_eq!(proto::parse(b"LB|0|72|0|0|1|x"), Frame::Unknown, "zero height");
    assert_eq!(proto::parse(b"LB|0|72|49|0|1|x"), Frame::Unknown, "height over 48");
    assert_eq!(proto::parse(b"LB|0|72|23|0|9|x"), Frame::Unknown, "too many chunks");
    assert_eq!(proto::parse(b"LB|0|72|23|2|2|x"), Frame::Unknown, "index must be below total");
    assert_eq!(proto::parse(b"LB|0|72|23|0|x"), Frame::Unknown, "missing total");
    // The longest header (2-digit id, widest size, 1-digit index/total) plus a 96-byte chunk fits 128 bytes.
    let head = b"LB|30|136|36|6|7|";
    assert!(head.len() + proto::LBL_CHUNK <= 128);
    // Widest labels: 136x36, 168x30 and 216x23 px all fit 640 bytes in at most 8 chunks.
    for (w, h) in [(136usize, 36usize), (168, 30), (216, 23)] {
        let bytes = w.div_ceil(8) * h;
        assert!(bytes <= proto::LBL_MAX, "{w}x{h} = {bytes} bytes");
        assert!(bytes.div_ceil(proto::LBL_CHUNK) <= proto::LBL_MAX_CHUNKS as usize);
    }
    assert_eq!(proto::LB_COUNT, 31);
}

#[test]
fn reply_frames_are_chunked_and_reassemble_cleanly() {
    let text = "این یک پاسخ فارسی طولانی است که در چند بسته فرستاده می‌شود تا سقف ۱۲۸ بایت رعایت شود و هیچ حرفی نصف نشود.";
    let mut joined = String::new();
    let mut count = 0usize;
    let ok = proto::for_each_reply_frame(text, 42, |frame| {
        assert!(frame.len() <= 128, "frame of {} bytes", frame.len());
        let s = core::str::from_utf8(frame).unwrap();
        let parts: Vec<&str> = s.splitn(6, ':').collect();
        assert_eq!(parts[0], "CMD");
        assert_eq!(parts[1], "REPLY");
        assert_eq!(parts[2], "42");
        assert_eq!(parts[3], count.to_string());
        assert!(parts[4].parse::<usize>().unwrap() > 1);
        joined.push_str(parts[5]);
        count += 1;
        true
    });
    assert!(ok);
    assert!(count >= 2);
    assert_eq!(joined, text);
    // Every emoji reaction fits in one frame.
    for e in EMOJI_TEXT {
        assert_eq!(proto::reply_chunks(e), 1);
    }
}
